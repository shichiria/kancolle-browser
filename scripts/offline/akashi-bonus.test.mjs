import test from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import { compilePage } from './akashi-bonus.mjs';

const ships=[
  {api_id:1,api_name:'甲',api_ctype:1,api_stype:2,api_aftershipid:'2'},
  {api_id:2,api_name:'甲改',api_ctype:1,api_stype:2,api_aftershipid:'3'},
  {api_id:3,api_name:'甲改二',api_ctype:1,api_stype:2,api_aftershipid:'0'},
  {api_id:4,api_name:'乙',api_ctype:2,api_stype:2,api_aftershipid:'0'},
];
const cell=(bonus,label)=>`<td class=fit><span>${bonus}</span><span>${label}</span></td>`;
const page=(cells,heading='(重複可)',tail='')=>`<div class="detail-row bonus-contents"><table><tr><th class=title>装備ボーナス<span>${heading}</span></th></tr><tr>${cells}</tr></table></div>${tail}`;
function total(rules,ship,levels,radar=false) {
  const result={};
  for(const r of rules){const count=levels.filter(l=>l>=r.remodel).length;if(!r.ships.includes(ship)||!count||(r.requiresAR&&!radar))continue;
    for(const [stat,value] of Object.entries(r.bonus))result[stat]=(result[stat]||0)+value*(r.num?1:count);
  }
  return Object.fromEntries(Object.entries(result).filter(([,v])=>v!==0));
}
test('negative stats, exact remodel row and generic base are alternatives',()=>{
  const rules=compilePage(page(cell('火力+2装甲+1回避-2','甲・乙')+cell('火力+5','甲改二')),9,ships);
  assert.deepEqual(total(rules,2,[0]),{firePower:2,armor:1,avoid:-2});
  assert.deepEqual(total(rules,3,[0,0]),{firePower:10});
  assert.deepEqual(total(rules,4,[0]),{firePower:2,armor:1,avoid:-2});
});
test('improvement entries add to the base, and nonstacking uses highest level only',()=>{
  const improvement='<sn class=rbonus>'+Array.from({length:10},(_,i)=>`<r>${i>=3?'+2':''}</r>`).join('')+'</sn>';
  const rules=compilePage(page(cell('火力+3'+improvement,'甲'),'(重複不可)'),9,ships);
  assert.deepEqual(total(rules,2,[0,4,10]),{firePower:5});
  assert.deepEqual(total(rules,2,[3]),{firePower:3});
  assert.deepEqual(total(rules,2,[4]),{firePower:5});
});
test('replacement improvement table and independent anti-air radar synergy',()=>{
  const replacement='<sn class=star-none>なし</sn><sn class=rbonus>'+Array.from({length:10},(_,i)=>`<r>対空+${i+1}</r>`).join('')+'</sn>';
  const rules=compilePage(page(cell(replacement+'+<i class=radar-aa></i>回避+4','甲'),'(重複可、シナジー重複不可 : 対空電探)'),9,ships);
  assert.deepEqual(total(rules,1,[0]),{});
  assert.deepEqual(total(rules,1,[2,4],true),{antiAir:6,avoid:4});
});
test('page tooltips expand group names using explicit target names',()=>{
  const tail='<div class=tipbody><table><tr><th>対象群</th></tr><tr><td><span>甲改二</span><span>乙</span></td></tr></table></div>';
  const rules=compilePage(page(cell('火力+1','対象群'),'(重複可)',tail),9,ships);
  assert.deepEqual(total(rules,3,[0]),{firePower:1});assert.deepEqual(total(rules,1,[0]),{});
});
test('unknown stacking, requirements, values, targets and malformed tables are rejected',()=>{
  assert.equal(compilePage('<p>No published bonus table</p>',9,ships),null);
  for(const html of [page(cell('火力+1','甲'),''),page(cell('火力+1','未知艦')),page(cell('火力+1','甲型改三')),
    page(cell('火力+1+<a href=#w1>装備</a>雷装+3','甲')),page(cell('火力+1?','甲')),
    page(cell('火力+1<sn class=rbonus><r>+1</r></sn>','甲')),
    page(cell('火力+1','甲・乙')+cell('火力+2','甲・乙'))])assert.throws(()=>compilePage(html,9,ships));
});
const local=fs.existsSync('.offline-client/data.json')&&fs.existsSync('REF/akashi-list/detail/w298.html');
test('published local tables: Warspite signed bonus and improve thresholds', {skip:!local},()=>{
  const masters=JSON.parse(fs.readFileSync('.offline-client/data.json')).latest['api_start2/getData'].body.api_data.api_mst_ship.filter(s=>s.api_sort_id>0);
  const rules=compilePage(fs.readFileSync('REF/akashi-list/detail/w298.html','utf8'),298,masters);
  const warspite=masters.find(s=>s.api_name==='Warspite改').api_id;
  assert.deepEqual(total(rules,warspite,[0]),{firePower:2,armor:1,avoid:-2});
  assert.deepEqual(total(rules,warspite,[0,10]),{firePower:4,armor:2,avoid:-4});
  const hiryu=masters.find(s=>s.api_name==='飛龍改二').api_id;
  const bomber=compilePage(fs.readFileSync('REF/akashi-list/detail/w094.html','utf8'),94,masters);
  assert.deepEqual(total(bomber,hiryu,[0,10]),{firePower:7});
});
