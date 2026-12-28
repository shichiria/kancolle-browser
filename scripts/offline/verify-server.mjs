import { spawn } from 'node:child_process';
import assert from 'node:assert/strict';
import { once } from 'node:events';
const origin = 'http://127.0.0.1:19481';
const child = spawn(process.execPath,['scripts/offline/server.mjs'], {env:{...process.env,KANCOLLE_OFFLINE_PORT:'19481'},stdio:['ignore','pipe','pipe'],windowsHide:true});
let stderr=''; child.stderr.on('data',c=>stderr+=c);
try {
  await Promise.race([
    new Promise(resolve=>child.stdout.on('data',c=>{if(String(c).includes('Offline UI inspector:'))resolve();})),
    once(child,'exit').then(([code])=>{throw new Error(`Server exited (${code}): ${stderr}`);}),
    new Promise((_,reject)=>{const timer=setTimeout(()=>reject(new Error('Server startup timed out')),20000);timer.unref();}),
  ]);
  const html = await fetch(origin+'/kcs2/index.php');
  assert.match(html.headers.get('content-security-policy'), /connect-src 'self'/);
  assert.match(html.headers.get('content-security-policy'), /sandbox allow-scripts allow-same-origin/);
  assert.doesNotMatch(await html.text(), /https:\/\/cdnjs/);
  assert.equal((await fetch(origin+'/__offline/events',{headers:{Origin:'https://example.invalid'}})).status,403);
  assert.equal((await fetch(origin+'/vendor/%2e%2e%2fdata.json')).status,404);
  assert.equal((await fetch(origin+'/kcs2/%2e%2e%2fdata.json')).status,404);
  assert.equal((await fetch(origin+'/kcsapi/api_port/port')).status,405);
  for (const body of ['{', 'null', '{}']) assert.equal((await fetch(origin+'/__offline/selector-templates',{method:'POST',body})).status,400);
  assert.equal((await fetch(origin+'/__offline/selector-preview')).status,200);
  assert.equal((await fetch(origin+'/__offline/cond-overlay')).status,200);
  async function api(e) { const r=await fetch(origin+'/kcsapi/'+e,{method:'POST',body:'api_token=offline-test&api_verno=1'});return JSON.parse((await r.text()).replace(/^svdata=/,'')); }
  const before=await api('api_port/port'); assert.equal(before.api_result,1);
  for(const endpoint of ['api_req_map/start','api_req_practice/battle','api_dmm_payment/paycheck','api_req_kousyou/destroyship','api_req_hensei/change','api_unknown/test'])assert.equal((await api(endpoint)).api_result,0,endpoint);
  assert.deepEqual(await api('api_port/port'),before,'unsupported operations cannot mutate the snapshot');
  assert.equal((await api('api_req_kaisou/can_preset_slot_select')).api_result,1);
  console.log('PASS: local CSP, origin rejection, traversal rejection, method validation, unsupported mutations/combat/payment, unchanged snapshot');
} finally {
  child.kill();
}
