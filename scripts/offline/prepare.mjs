import fs from 'node:fs';
import path from 'node:path';
import crypto from 'node:crypto';
import { createRequire } from 'node:module';
const require = createRequire(import.meta.url);
const { parse } = require('@babel/parser');
const root = path.resolve('.offline-client');
const appData = process.argv[2] || path.join(process.env.LOCALAPPDATA, 'com.eo.kancolle-browser');
const logDir = path.join(appData, 'sync/raw_api');
const cacheDir = path.join(appData, 'local/cache');
fs.mkdirSync(path.join(root, 'vendor'), { recursive: true });
const vendors = [
  ['axios.min.js', 'https://cdnjs.cloudflare.com/ajax/libs/axios/0.19.2/axios.min.js'],
  ['tweenjs.min.js', 'https://cdnjs.cloudflare.com/ajax/libs/tweenjs/0.6.2/tweenjs.min.js'],
  ['pixi.min.js', 'https://cdnjs.cloudflare.com/ajax/libs/pixi.js/4.8.8/pixi.min.js'],
  ['howler.core.min.js', 'https://cdnjs.cloudflare.com/ajax/libs/howler/2.2.0/howler.core.min.js'],
];
const vendorManifest = [];
for (const [name, url] of vendors) {
  const target = path.join(root, 'vendor', name);
  if (!fs.existsSync(target)) {
    const res = await fetch(url, {signal:AbortSignal.timeout(30000)});
    if (!res.ok) throw new Error(`${name}: HTTP ${res.status}`);
    fs.writeFileSync(target, Buffer.from(await res.arrayBuffer()));
  }
  vendorManifest.push({ name, url, sha256: crypto.createHash('sha256').update(fs.readFileSync(target)).digest('hex') });
}
fs.writeFileSync(path.join(root, 'vendor/manifest.json'), JSON.stringify(vendorManifest, null, 2));
const stats = new Map(), latest = {}, variants = {};
const requestParams = text => Object.fromEntries([...new URLSearchParams(typeof text === 'string' ? text : '')].filter(([k]) => !/(token|secret|password|cookie|session)/i.test(k)));
const paramKey = params => JSON.stringify(Object.entries(params).filter(([k]) => !['api_verno', 'api_port'].includes(k)).sort(([a], [b]) => a.localeCompare(b)));
const files = fs.readdirSync(logDir).filter(f => f.endsWith('.json')).sort();
let errors = 0;
for (const [index, filename] of files.entries()) {
  let record;
  try { record = JSON.parse(fs.readFileSync(path.join(logDir, filename), 'utf8')); } catch { errors++; continue; }
  const endpoint = record.endpoint?.replace(/^.*\/kcsapi\//, '');
  if (!endpoint?.startsWith('api_')) continue;
  let body = record.response_body;
  if (typeof body === 'string') { try { body = JSON.parse(body.replace(/^svdata=/, '')); } catch { continue; } }
  const params = requestParams(record.request_body);
  const stat = stats.get(endpoint) || { count: 0, success: 0, params: new Set(), fields: new Set(), first: filename, last: filename };
  stat.count++; stat.last = filename;
  for (const k of Object.keys(params)) stat.params.add(k);
  for (const k of Object.keys(body?.api_data || {})) if (!/^\d+$/.test(k)) stat.fields.add(k);
  if (body?.api_result === 1) {
    stat.success++;
    latest[endpoint] = { endpoint, params, body, source: filename };
    // Retain parameter-specific read responses so e.g. album categories and quest pages are not conflated.
    if (/^api_get_member\//.test(endpoint)) (variants[endpoint] ||= {})[paramKey(params)] = { params, body, source: filename };
  }
  stats.set(endpoint, stat);
  if ((index + 1) % 5000 === 0) console.log(`Inspected ${index + 1}/${files.length} logs`);
}
// Use the latest complete startup series for the mutable mock state.
const requireFile = latest['api_get_member/require_info']?.source;
const portFile = files.find(f => f > requireFile && f.endsWith('_api_port_port.json'));
if (!portFile) throw new Error('No port response following the latest require_info; capture startup');
const portRecord = JSON.parse(fs.readFileSync(path.join(logDir, portFile), 'utf8'));
const snapshot = { port: portRecord.response_body.api_data, require: latest['api_get_member/require_info'].body.api_data };
fs.writeFileSync(path.join(root, 'data.json'), JSON.stringify({ cacheDir, latest, variants, snapshot, snapshotAt:portRecord.timestamp }));

const decoded = fs.readFileSync(path.join(root, 'main.decoded.js'), 'utf8');
const ast = parse(decoded);
function walk(n, visit) {
  if (!n || typeof n !== 'object') return;
  if (Array.isArray(n)) { n.forEach(v => walk(v, visit)); return; }
  visit(n);
  for (const [k, v] of Object.entries(n)) if (!['loc', 'extra'].includes(k) && v && typeof v === 'object') walk(v, visit);
}
let modules;
walk(ast, n => { if (n.type === 'ObjectExpression' && n.properties.length > 500 && (!modules || n.properties.length > modules.properties.length)) modules = n; });
const moduleInfo = [];
for (const item of modules?.properties || []) {
  const endpoints = new Set(), symbols = new Set(), fields = new Set();
  walk(item.value, n => {
    if (n.type !== 'StringLiteral') return;
    if (/^api_\w+\/\w+$/.test(n.value)) endpoints.add(n.value);
    if (/^[A-Z][A-Za-z\d_]*(?:API|Scene|Task|Model)$/.test(n.value)) symbols.add(n.value);
    if (/^api_\w+$/.test(n.value)) fields.add(n.value);
  });
  if (endpoints.size || [...symbols].some(s => s.endsWith('Scene'))) moduleInfo.push({ module: item.key.value, line: item.loc.start.line, endLine: item.loc.end.line, endpoints: [...endpoints], symbols: [...symbols], fields: [...fields].sort() });
}
const analysis = JSON.parse(fs.readFileSync(path.join(root, 'analysis.json')));
const excluded = e => /^api_req_(map|sortie|battle_midnight|combined_battle)\//.test(e) || /^api_req_practice\/(battle|midnight_battle|battle_result)$/.test(e);
const coverage = analysis.endpoints.filter(e => !excluded(e)).map(endpoint => ({ endpoint, ...Object.fromEntries(Object.entries(stats.get(endpoint) || {}).map(([k,v]) => [k, v instanceof Set ? [...v].sort() : v])), modules: moduleInfo.filter(m => m.endpoints.includes(endpoint)).map(m => ({ module: m.module, line: m.line, fields: m.fields, symbols: m.symbols })) }));
fs.writeFileSync(path.join(root, 'coverage.json'), JSON.stringify({ scannedLogs: files.length, parseErrors: errors, snapshotSource: portFile, moduleCount: modules?.properties.length, coverage, moduleInfo }, null, 2));
console.log(JSON.stringify({ scannedLogs: files.length, parseErrors: errors, clientEndpoints: analysis.endpoints.length, nonCombatEndpoints: coverage.length, withLogs: coverage.filter(c => c.success).length, missing: coverage.filter(c => !c.success).map(c => c.endpoint), modules: modules?.properties.length, snapshotSource: portFile }, null, 2));
