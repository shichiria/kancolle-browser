import fs from 'node:fs';
import path from 'node:path';
import { createRequire } from 'node:module';
const require = createRequire(import.meta.url);
const { parse } = require('@babel/parser');
const root = path.resolve(process.argv[2] || '.offline-client');
const source = fs.readFileSync(path.join(root, 'main.decoded.js'), 'utf8');
const ast = parse(source);
function walk(n, visit) {
  if (!n || typeof n !== 'object') return;
  if (Array.isArray(n)) { n.forEach(v => walk(v, visit)); return; }
  visit(n);
  for (const [k,v] of Object.entries(n)) if (!['loc','extra'].includes(k) && v && typeof v === 'object') walk(v, visit);
}
let modules, loader, moduleName, cacheName;
walk(ast, n => {
  if (n.type === 'ObjectExpression' && n.properties.length > 500 && (!modules || n.properties.length > modules.properties.length)) modules = n;
});
walk(ast, n => {
  if (n.type === 'VariableDeclarator' && n.init === modules) moduleName = n.id.name;
});
walk(ast, n => {
  if (n.type === 'FunctionDeclaration' && moduleName && source.slice(n.start, n.end).includes(`${moduleName}[`)) loader = n;
});
if (loader) {
  walk(ast, n => {
    if (n.type === 'VariableDeclarator' && n.init?.type === 'ObjectExpression' && n.init.properties.length === 0 && n.start < loader.start && n.start > modules.end) cacheName = n.id.name;
  });
}
if (!modules || !loader || !cacheName) {
  const functions = ast.program.body.filter(n => n.type === 'FunctionDeclaration').map(n => n.id?.name);
  throw new Error(`Unknown client layout; functions=${JSON.stringify(functions)} largestModuleCount=${modules?.properties.length ?? 0} moduleName=${moduleName} loader=${loader?.id?.name} cache=${cacheName}`);
}
fs.mkdirSync(path.join(root, 'modules'), { recursive: true });
const index = [];
for (const item of modules.properties) {
  const body = item.value || item;
  const exports = new Set(), events = new Set(), endpoints = new Set(), layout = [], methods = [];
  const exportArg = body.params?.[1]?.name;
  walk(body, n => {
    if (n.type === 'AssignmentExpression' && n.left.type === 'MemberExpression') {
      const key = n.left.property.value;
      if (n.left.object.name === exportArg && typeof key === 'string' && !['__esModule', 'default'].includes(key)) exports.add(key);
      if (n.right.type === 'FunctionExpression' && typeof key === 'string') methods.push({ name: key, line: n.loc.start.line });
      if (['x','y','width','height','hitArea','interactive','interactiveChildren','visible','renderable','mask','buttonMode'].includes(key)) layout.push({ property: key, line: n.loc.start.line, expression: source.slice(n.start, n.end) });
    }
    if (n.type === 'CallExpression' && n.callee.type === 'MemberExpression' && n.callee.property.value === 'set' && n.callee.object.type === 'MemberExpression' && ['position','scale','anchor','pivot'].includes(n.callee.object.property.value)) layout.push({ property: n.callee.object.property.value, line: n.loc.start.line, expression: source.slice(n.start, n.end) });
    if (n.type === 'StringLiteral') {
      if (/^api_\w+\/\w+$/.test(n.value)) endpoints.add(n.value);
      if (/(?:click|mouse|touch|pointer|event)/i.test(n.value) && n.value.length < 90) events.add(n.value);
    }
  });
  fs.writeFileSync(path.join(root, 'modules', `${item.key.value}.js`), source.slice(body.start, body.end));
  index.push({ id: item.key.value, line: item.loc.start.line, endLine: item.loc.end.line, exports: [...exports], endpoints: [...endpoints], events: [...events], methods, layout });
}
fs.writeFileSync(path.join(root, 'module-index.json'), JSON.stringify(index, null, 2));
// Instrument only a local derivative. The original game cache remains untouched.
// Runtime and differential checks use the ORIGINAL module bodies, so a decoding
// mistake cannot make the independent implementation and its oracle agree falsely.
const cacheRoot = process.argv[3] || path.join(process.env.LOCALAPPDATA, 'com.eo.kancolle-browser/local/cache');
const original = fs.readFileSync(path.join(cacheRoot, 'kcs2/js/main.js'), 'utf8');
const originalAst = parse(original);
let originalLoader, originalModules, originalModuleName, originalCacheName;
walk(originalAst, n => {
  if (n.type === 'ObjectExpression' && n.properties.length === modules.properties.length) originalModules = n;
});
walk(originalAst, n => {
  if (n.type === 'VariableDeclarator' && n.init === originalModules) originalModuleName = n.id.name;
});
walk(originalAst, n => {
  if (n.type === 'FunctionDeclaration' && originalModuleName && original.slice(n.start, n.end).includes(`${originalModuleName}[`)) originalLoader = n;
});
if (originalLoader) {
  walk(originalAst, n => {
    if (n.type === 'VariableDeclarator' && n.init?.type === 'ObjectExpression' && n.init.properties.length === 0 && n.start < originalLoader.start && n.start > originalModules.end) originalCacheName = n.id.name;
  });
}
if (!originalLoader || !originalModules || !originalCacheName) throw new Error('Original and decoded module structures disagree');
const probe = `\nwindow.__offlineClient = { require: ${originalLoader.id.name}, cache: ${originalCacheName} };\n`;
const functions = originalAst.program.body.filter(n => n.type === 'FunctionDeclaration');
const first = originalAst.program.body.find(n => n.type === 'ExpressionStatement').expression;
const rotation = first.type === 'SequenceExpression' ? first.expressions[0] : first;
fs.writeFileSync(path.join(root, 'decoder-bootstrap.js'), functions.map(n=>original.slice(n.start,n.end)).join('\n')+'\n('+original.slice(rotation.start,rotation.end)+')');
fs.writeFileSync(path.join(root, 'original-modules.json'), JSON.stringify(Object.fromEntries(originalModules.properties.map(n=>[n.key.value,original.slice((n.value || n).start,(n.value || n).end)]))));
fs.writeFileSync(path.join(root, 'main.instrumented.js'), original.slice(0, originalLoader.end) + probe + original.slice(originalLoader.end));
console.log(JSON.stringify({ modules: index.length, uiModules: index.filter(m => m.layout.length).length, layoutExpressions: index.reduce((n,m) => n + m.layout.length,0), exportedSymbols: index.reduce((n,m) => n + m.exports.length,0) }));
