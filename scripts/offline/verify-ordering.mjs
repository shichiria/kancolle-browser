import fs from 'node:fs';
import vm from 'node:vm';
import assert from 'node:assert/strict';
import { createRequire } from 'node:module';
const require = createRequire(import.meta.url);
const ts = require('typescript');
const compiled = ts.transpileModule(fs.readFileSync('src/utils/gameClientOrdering.ts','utf8'), {compilerOptions:{module:ts.ModuleKind.CommonJS}}).outputText;
const impl = {exports:{}};
vm.runInNewContext(compiled,{exports:impl.exports});
const context = vm.createContext(Object.create(null), {codeGeneration:{strings:false,wasm:false}});
vm.runInContext(fs.readFileSync('.offline-client/decoder-bootstrap.js','utf8'), context, {timeout:10000});
const originals = JSON.parse(fs.readFileSync('.offline-client/original-modules.json','utf8'));
const cache = {};
// Only these pure modules may run. Graphics, network, and application state are unavailable.
// Module ids change with every client build, so they are looked up by export name.
const symbols = JSON.parse(fs.readFileSync('.offline-client/module-symbols.json','utf8'));
const moduleId = name => { const ids = symbols[name]; if (ids?.length !== 1) throw new Error(`Client module ${name}: ${ids?.length ?? 0} matches`); return ids[0]; };
const allowed = new Set([...['ShipUtil','SlotUtil','EquipType','SlotitemMstModel','ObjUtil','SlotConst','SlotFilterUtil'].map(moduleId), ...symbols.$barrels]);
function load(id) {
  if (!allowed.has(id)) return {};
  if (cache[id]) return cache[id].exports;
  const m = cache[id] = {exports:{}};
  const f = vm.runInContext('(' + originals[id] + ')',context,{timeout:5000});
  f(m,m.exports,load); return m.exports;
}
const {ShipUtil} = load(moduleId('ShipUtil')), {SlotUtil} = load(moduleId('SlotUtil')), {SlotitemMstModel} = load(moduleId('SlotitemMstModel'));
const {SlotConst} = load(moduleId('SlotConst')), {SlotFilterUtil} = load(moduleId('SlotFilterUtil'));
const constants = {SlotConst:Object.fromEntries(Object.entries(SlotConst)),filterConversions:Array.from({length:160},(_,id)=>({id,type:SlotFilterUtil.convtype3FilterType(id),detail:SlotFilterUtil.convtype3FilterDetailType(id),level:SlotFilterUtil.convFilterTargetLevel(id)}))};
fs.writeFileSync('.offline-client/ui-constants.json',JSON.stringify(constants,null,2));
const data = JSON.parse(fs.readFileSync('.offline-client/data.json','utf8'));
const master = data.latest['api_start2/getData'].body.api_data;
const shipsById = new Map(master.api_mst_ship.map(s=>[s.api_id,s]));
const equipmentById = new Map(master.api_mst_slotitem.map(s=>[s.api_id,s]));
const ships = data.snapshot.port.api_ship.map(s=>({memID:s.api_id,level:s.api_lv,sortNo:shipsById.get(s.api_ship_id)?.api_sort_id || 0,hpNow:s.api_nowhp,hpMax:s.api_maxhp,repairTime:s.api_ndock_time || 0,tired:s.api_cond,getRepairTime(){return this.repairTime;}}));
const equipment = data.snapshot.require.api_slot_item.map(s=>({memID:s.api_id,mstID:s.api_slotitem_id,level:s.api_level || 0,...impl.exports.gameEquipmentTypes(s.api_slotitem_id,equipmentById.get(s.api_slotitem_id)?.api_type || [])}));
let comparisons = 0;
const ids = rows => Array.from(rows,r=>r.memID);
function check(shipRows, slotRows) {
  for (let mode=0;mode<=6;mode++) {
    const expected=[...shipRows]; ShipUtil.sort(expected,mode);
    assert.deepEqual(ids(impl.exports.sortGameShips(shipRows,mode)),ids(expected),`ship mode ${mode}`); comparisons++;
  }
  for(let mode=0;mode<=3;mode++) for(const special of [true,false]) {
    const expected=[...slotRows]; SlotUtil.sort(expected,mode,special);
    const actual=[...slotRows].sort((a,b)=>impl.exports.compareGameEquipment(a,b,mode,special));
    assert.deepEqual(ids(actual),ids(expected),`equipment mode ${mode}, special=${special}`); comparisons++;
  }
}
check(ships,equipment);
let seed=73921;
const random = n => (seed=(Math.imul(seed,1664525)+1013904223)>>>0)%n;
for(let round=0;round<200;round++) {
  const testShips=Array.from({length:80},(_,memID)=>({memID,level:random(5),sortNo:random(6),hpNow:random(30),hpMax:1+random(30),repairTime:random(5)*1000,tired:random(5),getRepairTime(){return this.repairTime;}}));
  const testSlots=Array.from({length:80},(_,memID)=>({memID,mstID:random(6),level:random(4),equipType:random(4),equipTypeSp:random(6),equipTypeForFilter:random(2)?85:10}));
  check(testShips,testSlots);
}
let categoryChecks=0;
for(const mst of master.api_mst_slotitem) {
  const original = new SlotitemMstModel(mst);
  const actual = impl.exports.gameEquipmentTypes(mst.api_id,mst.api_type);
  for(const key of ['equipType','equipTypeSp','equipTypeForFilter']) { assert.equal(actual[key],original[key],`${mst.api_id} ${key}`); categoryChecks++; }
}
const shipTypes=Array.from({length:30},(_,shipTypeID)=>({shipTypeID}));
let shipFilterChecks=0;
for(let mask=0;mask<256;mask++) {
  const groups=Array.from({length:8},(_,i)=>i).filter(i=>mask&(1<<i));
  const expected=Array.from(ShipUtil.filterByShipFilterType(shipTypes,groups),s=>s.shipTypeID);
  const actual=Array.from(impl.exports.filterGameShipsByType(shipTypes,groups),s=>s.shipTypeID);
  assert.deepEqual(actual,expected);shipFilterChecks++;
}
const report={clientHash:JSON.parse(fs.readFileSync('.offline-client/analysis.json')).sha256,ships:ships.length,equipment:equipment.length,orderComparisons:comparisons,categoryChecks,shipFilterChecks,result:'PASS'};
fs.writeFileSync('.offline-client/ordering-verification.json',JSON.stringify(report,null,2));
console.log(JSON.stringify(report,null,2));
