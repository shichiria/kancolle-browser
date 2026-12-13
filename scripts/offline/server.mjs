import http from 'node:http';
import fs from 'node:fs';
import path from 'node:path';
import crypto from 'node:crypto';
import { fileURLToPath } from 'node:url';

const work = path.resolve('.offline-client');
const scripts = path.dirname(fileURLToPath(import.meta.url));
const data = JSON.parse(fs.readFileSync(path.join(work, 'data.json'), 'utf8'));
// Backward-compatible metadata lookup for already prepared local fixtures.
if (!data.snapshotAt) {
  const source = JSON.parse(fs.readFileSync(path.join(work,'coverage.json'),'utf8')).snapshotSource;
  data.snapshotAt = JSON.parse(fs.readFileSync(path.resolve(data.cacheDir,'../../sync/raw_api',source),'utf8')).timestamp;
}
const snapshotEpoch = Date.parse(data.snapshotAt);
if (!Number.isFinite(snapshotEpoch)) throw new Error('Invalid snapshot timestamp');
const port = Number(process.env.KANCOLLE_OFFLINE_PORT || 19480);
const origin = `http://127.0.0.1:${port}`;
const events = [];
const csp = "default-src 'self' data: blob:; script-src 'self' 'unsafe-inline' 'unsafe-eval'; connect-src 'self'; img-src 'self' data: blob:; media-src 'self' data: blob:; font-src 'self' data:; style-src 'self' 'unsafe-inline'; object-src 'none'; frame-src 'self'; worker-src 'none'; form-action 'none'; base-uri 'none'";
const report = (type, resource) => { events.push({ time: new Date().toISOString(), type, resource }); if (events.length > 5000) events.shift(); console.log(type, resource); };
const mime = { '.js': 'text/javascript', '.html': 'text/html; charset=utf-8', '.php': 'text/html; charset=utf-8', '.json': 'application/json', '.png':'image/png', '.jpg':'image/jpeg', '.css':'text/css', '.woff':'font/woff', '.woff2':'font/woff2', '.ttf':'font/ttf', '.mp3':'audio/mpeg', '.ogg':'audio/ogg' };
const safeFile = (base, rel) => {
  const canonicalBase = fs.realpathSync(base);
  const target = path.resolve(base, rel);
  if (!target.startsWith(path.resolve(base) + path.sep)) return null;
  if (!fs.existsSync(target) || !fs.statSync(target).isFile()) return null;
  return fs.realpathSync(target).startsWith(canonicalBase + path.sep) ? target : null;
};
const json = (res, value, status = 200) => { res.writeHead(status, { 'Content-Type':'application/json' }); res.end(JSON.stringify(value)); };
const success = api_data => ({ api_result: 1, api_result_msg: 'OK', api_data });
function api(endpoint, params) {
  if (/^api_req_(map|sortie|combined_battle|battle_midnight)\//.test(endpoint) || /^api_req_practice\/(battle|midnight_battle|battle_result)$/.test(endpoint) || endpoint.startsWith('api_dmm_payment/')) return null;
  if (endpoint === 'api_port/port') return success(data.snapshot.port);
  if (endpoint === 'api_get_member/require_info') return success(data.snapshot.require);
  if (endpoint === 'api_get_member/ship3') return success({ api_ship_data: data.snapshot.port.api_ship, api_deck_data: data.snapshot.port.api_deck_port });
  if (endpoint === 'api_get_member/ship_deck') return success({ api_ship_data: data.snapshot.port.api_ship, api_deck_data: data.snapshot.port.api_deck_port });
  if (endpoint === 'api_get_member/slot_item') return success(data.snapshot.require.api_slot_item);
  if (endpoint === 'api_get_member/deck') return success(data.snapshot.port.api_deck_port);
  if (endpoint === 'api_get_member/basic') return success(data.snapshot.port.api_basic);
  if (endpoint === 'api_get_member/ndock') return success(data.snapshot.port.api_ndock);
  if (endpoint === 'api_get_member/material') return success(data.snapshot.port.api_material);
  if (endpoint === 'api_get_member/unsetslot') return success(data.snapshot.require.api_unsetslot);
  const readable = endpoint.startsWith('api_get_member/') || endpoint.startsWith('api_start2/') || ['api_req_member/get_incentive','api_req_kaisou/can_preset_slot_select','api_req_member/get_practice_enemyinfo','api_req_kousyou/remodel_slotlist','api_req_kousyou/remodel_slotlist_detail','api_req_furniture/music_list'].includes(endpoint);
  if (!readable) return null;
  const variants = Object.values(data.variants[endpoint] || {});
  const exact = variants.find(v => Object.entries(v.params).every(([k,value]) => ['api_verno','api_port'].includes(k) || params.get(k) === value));
  if (exact) return exact.body;
  if (variants.length > 1 && [...params.keys()].some(k => !['api_verno','api_token','api_port'].includes(k))) {
    report('unmatched-read-parameters', endpoint);
    return null;
  }
  return data.latest[endpoint]?.body || null;
}
const server = http.createServer(async (req, res) => {
  res.setHeader('Content-Security-Policy', csp);
  res.setHeader('Cache-Control', 'no-store');
  res.setHeader('X-Content-Type-Options', 'nosniff');
  if (req.headers.host !== `127.0.0.1:${port}` || (req.headers.origin && req.headers.origin !== origin)) return json(res, { error:'Local origin only' }, 403);
  let url;
  try { url = new URL(req.url, origin); } catch { return json(res, { error:'Bad URL' }, 400); }
  if (url.origin !== origin) return json(res, { error:'No forwarding' }, 403);
  if (url.pathname === '/__offline/events') return json(res, events);
  if (url.pathname === '/__offline/equipment-bonus-templates' && req.method === 'POST') {
    // Decode once: a multi-byte ship or equipment name may span two chunks.
    const chunks=[];let size=0;for await(const chunk of req){size+=chunk.length;if(size>80e6)return json(res,{error:'Too large'},413);chunks.push(chunk);}
    try {
      const pack=JSON.parse(Buffer.concat(chunks).toString('utf8'));
      if(pack.schema!==2 || !pack.selector || !Array.isArray(pack.pages) || !Array.isArray(pack.templates) || !Array.isArray(pack.rules))throw Error('Invalid pack');
      const hash=crypto.createHash('md5').update(fs.readFileSync(path.join(data.cacheDir,'kcs2/js/main.js'))).digest('hex');
      if(pack.client_md5!==hash)throw Error('Client mismatch');
      fs.writeFileSync(path.join(work,'equipment-bonus-templates.json'),JSON.stringify(pack));
      fs.writeFileSync(path.resolve(data.cacheDir,'../equipment-bonus-templates.json'),JSON.stringify(pack));
      return json(res,{templates:pack.templates.length,rules:pack.rules.length});
    }catch(e){return json(res,{error:e.message},400);}
  }
  if (url.pathname === '/__offline/selector-templates' && req.method==='POST') {
    let body='';for await(const chunk of req){body+=chunk;if(body.length>8e6)return json(res,{error:'Too large'},413);}
    let pack;
    try { pack=JSON.parse(body); } catch { return json(res,{error:'Invalid JSON'},400); }
    if (!pack || pack.schema!==1 || !Array.isArray(pack.templates) || !Array.isArray(pack.pages) || !pack.templates.length || !pack.pages.length) return json(res,{error:'Invalid template pack'},400);
    try {
    pack.client_md5=crypto.createHash('md5').update(fs.readFileSync(path.join(data.cacheDir,'kcs2/js/main.js'))).digest('hex');
    fs.writeFileSync(path.join(work,'selector-templates.json'),JSON.stringify(pack));
    const destination=path.resolve(data.cacheDir,'../selector-templates.json');
    fs.writeFileSync(destination,JSON.stringify(pack));
    return json(res,{saved:destination,templates:pack.templates.length,pages:pack.pages.length});
    } catch (error) { console.error('Template save failed:',error.message); return json(res,{error:'Template save failed'},500); }
  }
  if (url.pathname === '/__offline/capture' && req.method === 'POST') {
    let body = ''; for await (const chunk of req) { body += chunk; if (body.length > 4e6) { res.writeHead(413); res.end(); return; } }
    try { const capture = JSON.parse(body); const name = `ui-${Date.now()}.json`; fs.writeFileSync(path.join(work, name), JSON.stringify(capture, null, 2)); return json(res, { saved:name }); } catch { return json(res, { error:'Invalid capture' },400); }
  }
  if (url.pathname.startsWith('/kcsapi/')) {
    if (req.method !== 'POST') return json(res, { error:'POST required' },405);
    let body = ''; for await (const chunk of req) { body += chunk; if (body.length > 1e6) { res.writeHead(413); res.end(); return; } }
    const endpoint = url.pathname.slice('/kcsapi/'.length);
    const result = api(endpoint, new URLSearchParams(body));
    report(result ? 'snapshot-api' : 'unsupported-api', endpoint);
    res.writeHead(200, { 'Content-Type':'text/plain; charset=utf-8' });
    return res.end('svdata=' + JSON.stringify(result || { api_result: 0, api_result_msg:'OFFLINE_UNSUPPORTED: ' + endpoint }));
  }
  if (req.method !== 'GET') return json(res, { error:'Method not allowed' },405);
  if (url.pathname === '/') {
    res.writeHead(200, { 'Content-Type':'text/html; charset=utf-8' });
    return res.end(fs.readFileSync(path.join(scripts,'harness.html')));
  }
  if (url.pathname === '/kcs2/index.php') {
    let html = fs.readFileSync(path.join(data.cacheDir, 'kcs2/index.php'), 'utf8');
    html = html.replace(/https:\/\/cdnjs\.cloudflare\.com\/ajax\/libs\/[^"']+\/([^/"']+\.js)/g, '/vendor/$1');
    html = html.replace('<script>KCS.init()</script>', `<style>html,body{overflow:hidden}canvas{display:block}</style><script>window.__offlineSnapshotEpoch=${snapshotEpoch}</script><script src="/__offline/module-symbols.js"></script><script src="/__offline/inspector.js"></script><script>KCS.init()</script>`);
    res.setHeader('Content-Security-Policy', csp + '; sandbox allow-scripts allow-same-origin');
    res.writeHead(200, { 'Content-Type':'text/html; charset=utf-8' }); return res.end(html);
  }
  if (url.pathname === '/__offline/module-symbols.js') {
    // Module ids differ between client builds, so scripts name the export they
    // need, plus a constant the module references when several export that name.
    const symbols = fs.readFileSync(path.join(work, 'module-symbols.json'), 'utf8');
    res.writeHead(200, { 'Content-Type':'text/javascript' });
    return res.end(`(()=>{const symbols=${symbols};
window.__offlineModule=(name,uses)=>{let found=symbols[name]||[];if(uses)found=found.filter(id=>(symbols.$uses[id]||[]).includes(uses));
if(found.length!==1)throw Error('Client module '+name+(uses?' using '+uses:'')+': '+found.length+' matches');return window.__offlineClient.require(found[0]);};
window.__offlineApp=()=>window.__offlineModule('$app').default;})();`);
  }
  let file;
  if (url.pathname === '/__offline/atlas') file = path.join(work, 'atlas.html');
  else if (url.pathname === '/__offline/selector-preview') file = path.join(scripts, 'selector-preview.html');
  else if (url.pathname === '/__offline/selector-replay.json') file = path.join(work, 'selector-replay.json');
  else if (url.pathname === '/__offline/equipment-bonus-preview') file = path.join(scripts, 'equipment-bonus-preview.html');
  else if (url.pathname === '/__offline/equipment-bonus-replay.json') file = path.join(work, 'equipment-bonus-replay.json');
  else if (url.pathname === '/__offline/cond-overlay') file = path.resolve('public/nozaki-timer.html');
  else if (url.pathname === '/__offline/inspector.js') file = path.join(scripts, 'inspector.js');
  else if (url.pathname === '/__offline/selector-templates.js') file = path.join(scripts, 'selector-templates.js');
  else if (url.pathname === '/__offline/equipment-bonus-templates.js') file = path.join(scripts, 'equipment-bonus-templates.js');
  else if (url.pathname === '/__offline/equipment-bonus-data.json') file = path.join(work, 'equipment-bonus-data.json');
  else if (url.pathname === '/__offline/equipment-bonus-templates.json') file = path.join(work, 'equipment-bonus-templates.json');
  else if (url.pathname === '/kcs2/js/main.js') file = path.join(work, 'main.instrumented.js');
  else if (url.pathname.startsWith('/vendor/')) file = safeFile(path.join(work,'vendor'), url.pathname.slice(8));
  else if (url.pathname.startsWith('/kcs2/')) {
    let relative;
    try { relative = decodeURIComponent(url.pathname.slice(1)); } catch { return json(res,{error:'Bad path'},400); }
    file = safeFile(data.cacheDir, relative);
    if (!file && /^kcs2\/resources\/world\/127_000_000_001_[tsl]\.png$/.test(relative)) {
      const suffix = relative.slice(-6);
      const world = path.join(data.cacheDir, 'kcs2/resources/world');
      const match = fs.readdirSync(world).find(f => f.endsWith(suffix));
      if (match) { file = path.join(world,match); report('world-label-substitution',relative); }
    }
  }
  if (!file || !fs.existsSync(file)) { report('missing-resource',url.pathname); return json(res,{error:'Not cached',path:url.pathname},404); }
  res.writeHead(200, { 'Content-Type':mime[path.extname(file)] || 'application/octet-stream' });
  fs.createReadStream(file).pipe(res);
});
server.listen(port, '127.0.0.1', () => console.log(`Offline UI inspector: ${origin}`));
