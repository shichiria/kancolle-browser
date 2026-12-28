import fs from 'node:fs';
import path from 'node:path';
import crypto from 'node:crypto';
import vm from 'node:vm';
import { createRequire } from 'node:module';

const require = createRequire(import.meta.url);
const { parse } = require('@babel/parser');
const generate = require('@babel/generator').default;
const cache = process.argv[2] || path.join(process.env.LOCALAPPDATA, 'com.eo.kancolle-browser/local/cache');
const out = process.argv[3] || '.offline-client';
fs.mkdirSync(out, { recursive: true });
const source = fs.readFileSync(path.join(cache, 'kcs2/js/main.js'), 'utf8');
const ast = parse(source);
const functions = ast.program.body.filter(n => n.type === 'FunctionDeclaration');
const first = ast.program.body.find(n => n.type === 'ExpressionStatement').expression;
const rotation = first.type === 'SequenceExpression' ? first.expressions[0] : first;
// Evaluate only the standalone string table, decoder and table rotation, never the game bundle.
if (functions.some(n => !/^_0x[\da-f]+$/.test(n.id.name)) || functions.length !== 2) {
  throw new Error('Unknown bundle wrapper: inspect before decoding');
}
const context = vm.createContext(Object.create(null), { codeGeneration: { strings: false, wasm: false } });
vm.runInContext(functions.map(n => source.slice(n.start, n.end)).join('\n') + '\n(' + source.slice(rotation.start, rotation.end) + ')', context, { timeout: 10000 });
const decoder = functions.find(n => n.params.length > 0).id.name;
const aliases = new Set([decoder]);
function walk(node, visit) {
  if (!node || typeof node !== 'object') return;
  if (Array.isArray(node)) { node.forEach(n => walk(n, visit)); return; }
  visit(node);
  for (const [key, value] of Object.entries(node)) {
    if (!['loc', 'extra', 'comments', 'tokens'].includes(key) && value && typeof value === 'object') walk(value, visit);
  }
}
let changed = true;
while (changed) {
  changed = false;
  walk(ast, n => {
    if (n.type === 'VariableDeclarator' && n.id.type === 'Identifier' && n.init?.type === 'Identifier' && aliases.has(n.init.name) && !aliases.has(n.id.name)) {
      aliases.add(n.id.name); changed = true;
    }
  });
}
let decodedCalls = 0;
const strings = new Set();
walk(ast, n => {
  if (n.type === 'CallExpression' && n.callee.type === 'Identifier' && aliases.has(n.callee.name) && n.arguments[0]?.type === 'NumericLiteral') {
    const value = vm.runInContext(`${decoder}(${n.arguments[0].value})`, context, { timeout: 100 });
    if (typeof value !== 'string') throw new Error('Unexpected decoder result');
    for (const key of Object.keys(n)) delete n[key];
    Object.assign(n, { type: 'StringLiteral', value });
    strings.add(value); decodedCalls++;
  } else if (n.type === 'StringLiteral') strings.add(n.value);
});
const endpoints = [...strings].filter(s => /^\/?(?:kcsapi\/)?api_[a-z\d_]+\/[a-z\d_]+$/i.test(s)).sort();
const urls = [...strings].filter(s => /^https?:\/\//.test(s)).sort();
fs.writeFileSync(path.join(out, 'main.decoded.js'), generate(ast, { comments: false }).code);
const result = { sha256: crypto.createHash('sha256').update(source).digest('hex'), bytes: Buffer.byteLength(source), decodedCalls, aliases: aliases.size, endpoints, urls };
fs.writeFileSync(path.join(out, 'analysis.json'), JSON.stringify(result, null, 2));
console.log(JSON.stringify(result, null, 2));
