// Compile locally available reference data; never redistribute its generated pack.
import fs from 'node:fs';
import path from 'node:path';
import vm from 'node:vm';
import crypto from 'node:crypto';
import { createRequire } from 'node:module';
import { compileAkashi } from './akashi-bonus.mjs';
const require = createRequire(import.meta.url);
const ts = require('typescript');
const root = path.resolve('REF/kc-web/src/classes');
const source = fs.readFileSync(path.join(root,'item/ItemBonus.ts'),'utf8');
const countries = fs.readFileSync(path.join(root,'constants/ships.ts'),'utf8');
const constants = {};
for (const key of new Set([...source.matchAll(/Const\.(\w+)/g)].map(m=>m[1]))) {
  const match = countries.match(new RegExp('export const '+key+' = (\\[[0-9,\\s]+\\]);'));
  if (!match) throw Error('Unsupported country constant: '+key);
  constants[key] = JSON.parse(match[1]);
}
const exports = {};
vm.runInNewContext(ts.transpileModule(source,{compilerOptions:{module:ts.ModuleKind.CommonJS}}).outputText,
  {exports,require(name){if(name!=='../const')throw Error('Unexpected import');return {__esModule:true,default:constants};}}, {timeout:10000});
const fixture = JSON.parse(fs.readFileSync('.offline-client/data.json','utf8'));
const mst = fixture.latest['api_start2/getData'].body.api_data;
const ships = mst.api_mst_ship.filter(s=>s.api_sort_id>0);
const reaches = (base,id) => {
  const visited=new Set();let current=base;
  while(current && !visited.has(current)) {if(current===id)return true;visited.add(current);current=Number(ships.find(s=>s.api_id===current)?.api_aftershipid);}
  return false;
};
const allowed = new Set(['bonus','shipBase','shipClass','shipCountry','shipType','shipId','requiresType','requiresSR','requiresAR','requiresAccR','requiresId','requiresIdNum','requiresIdLevel','requiresId2','requiresIdLevel2','remodel','num']);
const rules=[];
for(const group of exports.default.bonusData) for(const bonus of group.bonuses) {
  for(const key of Object.keys(bonus))if(!allowed.has(key))throw Error('Unknown rule field: '+key);
  const shipIds=ships.filter(s=>(!bonus.shipBase||bonus.shipBase.some(b=>reaches(b,s.api_id)))
    &&(!bonus.shipClass||bonus.shipClass.includes(s.api_ctype))
    &&(!bonus.shipCountry||bonus.shipCountry.includes(s.api_ctype))
    &&(!bonus.shipType||bonus.shipType.includes(s.api_stype))
    &&(!bonus.shipId||bonus.shipId.includes(s.api_id))).map(s=>s.api_id);
  const {shipBase,shipClass,shipCountry,shipType,shipId,...conditions}=bonus;
  rules.push({ships:shipIds,types:group.types||[],ids:group.ids||[],...conditions});
}
const pack={schema:1,source_sha256:crypto.createHash('sha256').update(source).digest('hex'),
  generated_at:new Date().toISOString(),client_md5:crypto.createHash('md5').update(fs.readFileSync(path.join(fixture.cacheDir,'kcs2/js/main.js'))).digest('hex'),
  rules,ships:ships.map(s=>({id:s.api_id,name:s.api_name})),
  equipment:mst.api_mst_slotitem.map(s=>({id:s.api_id,name:s.api_name,kind:s.api_type[2],icon:s.api_type[3],aa:s.api_tyku,los:s.api_saku,accuracy:s.api_houm}))};
// Keep the old oracle isolated: it tests the evaluator against its own source,
// not the newer tables that deliberately replace some of its values.
fs.writeFileSync('.offline-client/equipment-bonus-legacy-rules.json',JSON.stringify(rules));
const akashi=compileAkashi(ships,pack.equipment);
const covered=new Set(akashi.covered);
const fallback=rules.flatMap(rule=>{
  const ids=pack.equipment.filter(e=>(rule.types.length?rule.types.includes(e.kind):rule.ids.includes(e.id))&&!covered.has(e.id)).map(e=>e.id);
  return ids.length?[{...rule,types:[],ids}]:[];
});
pack.rules=[...fallback,...akashi.rules];
pack.bonus_sources={akashi:akashi.source,akashi_covered:akashi.covered,
  fallback:'REF/kc-web/src/classes/item/ItemBonus.ts',fallback_sha256:pack.source_sha256};
fs.writeFileSync('.offline-client/equipment-bonus-akashi-report.json',JSON.stringify({...akashi,rules:undefined,oracle:undefined},null,2));
fs.writeFileSync('.offline-client/equipment-bonus-akashi-oracle.json',JSON.stringify(akashi.oracle));
fs.writeFileSync('.offline-client/equipment-bonus-data.json',JSON.stringify(pack));
// Execute the reference implementation itself as a test oracle. Generated
// examples remain private, just like the source rules and captured game data.
const shipSource=fs.readFileSync(path.join(root,'fleet/ship.ts'),'utf8');
const tree=ts.createSourceFile('ship.ts',shipSource,ts.ScriptTarget.Latest,true);
const klass=tree.statements.find(n=>ts.isClassDeclaration(n)&&n.name?.text==='Ship');
const method=klass.members.find(n=>n.name?.getText(tree)==='getItemBonus');
const oracle={};
vm.runInNewContext(ts.transpileModule('class Oracle {'+method.getText(tree)+'}; exports.evaluate=Oracle.getItemBonus;',
  {compilerOptions:{target:ts.ScriptTarget.ES2020}}).outputText,{exports:oracle,ItemBonus:exports.default},{timeout:10000});
const bases=[...new Set(exports.default.bonusData.flatMap(g=>g.bonuses.flatMap(b=>b.shipBase||[])))];
const cases=[];
for(const rule of rules) {
  if(rule.requiresId2&&!rule.requiresId)throw Error('Unsupported orphan secondary requirement');
  const ship=ships.find(s=>s.api_id===rule.ships[0]);if(!ship)continue;
  const original=bases.filter(b=>reaches(b,ship.api_id));
  if(original.length>1)throw Error('Ambiguous ship base '+ship.api_id);
  const id=pack.equipment.find(e=>rule.types.length?rule.types.includes(e.kind):rule.ids.includes(e.id))?.id;
  if(!id)continue;
  const items=Array.from({length:Math.max(1,rule.num||0)},()=>[id,rule.remodel||0]);
  for(let n=0;n<Math.max(1,rule.requiresIdNum||0)&&rule.requiresId?.length;n++)items.push([rule.requiresId[0],rule.requiresIdLevel||0]);
  if(rule.requiresId2?.length)items.push([rule.requiresId2[0],rule.requiresIdLevel2||0]);
  const support=pack.equipment.find(e=>(!rule.requiresType||rule.requiresType.includes(e.kind))
    &&(!rule.requiresSR||(e.icon===11&&e.los>=5))&&(!rule.requiresAR||(e.icon===11&&e.aa>=2))&&(!rule.requiresAccR||(e.icon===11&&e.accuracy>=8)));
  if(support&&(rule.requiresType||rule.requiresSR||rule.requiresAR||rule.requiresAccR))items.push([support.id,10]);
  for(const example of [items,items.slice(0,1),items.map(([id])=>[id,0])]) {
    if(example.some(([id])=>!pack.equipment.some(e=>e.id===id)))continue;
    const expected={};
    const result=oracle.evaluate({id:ship.api_id,type:ship.api_stype,type2:ship.api_ctype,originalId:original[0]||0},example.map(([id,remodel])=>{
      const e=pack.equipment.find(e=>e.id===id);return {remodel,data:{id,apiTypeId:e.kind,iconTypeId:e.icon,antiAir:e.aa,scout:e.los,accuracy:e.accuracy}};
    }));
    for(const bonus of result)for(const [key,value] of Object.entries(bonus))if(key!=='fromTypeId')expected[key]=(expected[key]||0)+value;
    cases.push({ship:ship.api_id,items:example,expected});
  }
}
fs.writeFileSync('.offline-client/equipment-bonus-oracle.json',JSON.stringify(cases));
// Updating only rules must not discard the private, version-matched UI images.
// Installation is explicit and checks both the client and master identities.
if(process.argv.includes('--install')) {
  const filename='.offline-client/equipment-bonus-templates.json';
  const current=JSON.parse(fs.readFileSync(filename,'utf8'));
  if(current.schema!==2||current.client_md5!==pack.client_md5||JSON.stringify(current.equipment)!==JSON.stringify(pack.equipment))throw Error('UI references must be regenerated before installing new rules');
  const merged={...current,rules:pack.rules,bonus_sources:pack.bonus_sources,source_sha256:pack.source_sha256,generated_at:pack.generated_at};
  const targets=[filename,path.join(process.env.LOCALAPPDATA,'com.eo.kancolle-browser/local/equipment-bonus-templates.json')];
  for(const target of targets) {
    // Backup is non-destructive; replacing a pack never deletes its predecessor.
    if(fs.existsSync(target))fs.copyFileSync(target,target+'.before-akashi-'+Date.now());
    const temp=target+'.updating';fs.writeFileSync(temp,JSON.stringify(merged));fs.renameSync(temp,target);
  }
}
console.log(JSON.stringify({rules:pack.rules.length,ships:pack.ships.length,equipment:pack.equipment.length,
  akashi:akashi.source,akashi_covered:akashi.covered.length,akashi_unsupported:akashi.unsupported.length,
  fallback_rules:fallback.length,source_sha256:pack.source_sha256}));
