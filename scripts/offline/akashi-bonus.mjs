// Read only local, published reference HTML. No remote code is executed.
import fs from 'node:fs';
import path from 'node:path';
import crypto from 'node:crypto';
import { execFileSync } from 'node:child_process';

const stats = {火力:'firePower',雷装:'torpedo',爆装:'bomber',対空:'antiAir',対潜:'asw',索敵:'scout',命中:'accuracy',回避:'avoid',装甲:'armor',射程:'range'};
// One pass, so an entity produced by decoding is never decoded again.
const named = {amp:'&',nbsp:' ',lt:'<',gt:'>',quot:'"'};
const decode = s => s.replace(/&(?:#(x[\da-f]+|\d+)|(amp|nbsp|lt|gt|quot));/gi, (_,n,name)=>name?named[name.toLowerCase()]:String.fromCodePoint(n[0].toLowerCase()==='x'?parseInt(n.slice(1),16):Number(n)));
const norm = s => decode(s).normalize('NFKC').replace(/[\s\u200b]/g,'').replace(/木曽/g,'木曾');

// Preserve the source's explicit nesting (HTML table repair would reparent its
// nested tables). This is a data reader, not a browser or a general HTML parser.
export function tree(html) {
  const root={tag:'root',attrs:{},children:[]}, stack=[root];
  for(const m of html.matchAll(/<!--[\s\S]*?-->|<[^>]*>|[^<]+/g)) {
    const token=m[0]; if(token.startsWith('<!--'))continue;
    if(!token.startsWith('<')) {stack.at(-1).children.push({tag:'#text',text:decode(token),children:[]});continue;}
    const closing=token.match(/^<\/([\w-]+)/);
    if(closing){const i=stack.map(n=>n.tag).lastIndexOf(closing[1]);if(i>0)stack.length=i;continue;}
    const open=token.match(/^<([\w-]+)([\s\S]*?)\/?\s*>$/);if(!open)continue;
    const node={tag:open[1],attrs:{},children:[]};
    for(const a of open[2].matchAll(/([\w-]+)(?:\s*=\s*(?:"([^"]*)"|'([^']*)'|([^\s>]+)))?/g))node.attrs[a[1]]=decode(a[2]??a[3]??a[4]??'');
    stack.at(-1).children.push(node);
    if(!['br','img','input','hr','meta','link','source','wbr'].includes(node.tag)&&!token.endsWith('/>'))stack.push(node);
  }
  return root;
}
const has = (n,c)=>(n.attrs?.class||'').split(/\s+/).includes(c);
const all = (n,p)=>[...(p(n)?[n]:[]),...n.children.flatMap(c=>all(c,p))];
const text = n => n.tag==='#text'?n.text:n.tag==='br'?'・':n.children.map(text).join('');
const fail = message => {throw Error(message);};

function shipResolver(root, ships) {
  const aliases=new Map();
  for(const tip of all(root,n=>has(n,'tipbody'))) {
    let key;
    for(const row of all(tip,n=>n.tag==='tr')) {
      const th=all(row,n=>n.tag==='th');
      if(th.length){key=norm(th.map(text).join(''));continue;}
      if(key){const names=all(row,n=>n.tag==='span').map(n=>norm(text(n))).filter(Boolean);if(names.length)aliases.set(key,names);}
    }
  }
  const byName=new Map(ships.map(s=>[norm(s.api_name),s]));
  function one(label, seen=new Set()) {
    label=norm(label);
    if(seen.has(label))fail('cyclic ship label '+label);
    const next=new Set([...seen,label]);
    if(aliases.has(label))return aliases.get(label).flatMap(name=>one(name,next));
    // These are explicit game ship-type names, not nationality guesses.
    const types={'練習巡洋艦':[21],'軽空母':[7],'軽巡':[3],'潜水艦':[13,14]};
    const typeLabel=label.replace(/^その他/,'');
    if(types[typeLabel])return ships.filter(s=>types[typeLabel].includes(s.api_stype)).map(s=>s.api_id);
    // Class name -> master ctype; remodel suffixes remain exact. Prefer the
    // page's explicit expansion above (some historical labels span ctypes).
    const klass=label.match(/^(.+?)(型|級)(改.*)?$/);
    if(klass&&byName.has(klass[1])) {
      const ctype=byName.get(klass[1]).api_ctype;
      const ids=ships.filter(s=>s.api_ctype===ctype&&(!klass[3]||norm(s.api_name).endsWith(klass[3]))).map(s=>s.api_id);
      if(!ids.length)fail('unknown class remodel '+label);
      return ids;
    }
    const slash=label.split('/');
    if(slash.length>1){
      const base=slash[0], stem=base.split('改')[0];
      return slash.flatMap((part,i)=>one(i===0?part:part.startsWith('改')?stem+part:base+part,next));
    }
    const ship=byName.get(label);if(!ship)fail('unknown ship label '+label);
    // Names containing an explicit remodel state refer to that state only.
    // A base name in the reference includes its remodels; more specific rows
    // are resolved below instead of double-counting the generic row.
    const result=[ship.api_id];
    if(!/改|drei|zwei|due|andra|Mk\.|Mod\./i.test(label)) {
      let current=ship; const visited=new Set(result);
      while(current.api_aftershipid){const id=Number(current.api_aftershipid);if(!id||visited.has(id))break;current=ships.find(s=>s.api_id===id);if(!current)break;visited.add(id);if(norm(current.api_name).startsWith(label))result.push(id);}
    }
    return result;
  }
  return label=>[...new Set(label.split(/[・\n]/).map(norm).filter(Boolean).flatMap(s=>one(s)))];
}

function values(node,level) {
  if(has(node,'rbonus')) {
    const levels=node.children.filter(n=>n.tag==='r');
    if(levels.length!==10)fail('remodel table must contain ten values');
    return level===0?'':levels[level-1].children.map(n=>values(n,level)).join('');
  }
  if(has(node,'star-none'))return level===0?text(node):'';
  if(node.tag==='#text')return node.text;
  if(node.tag==='i') {
    if(has(node,'radar-aa'))return '|AR|';
    if(has(node,'radar-surface'))return '|SR|';
    fail('unsupported requirement icon '+JSON.stringify(node.attrs));
  }
  if(node.tag==='img'||node.tag==='a')fail('equipment combination');
  if(node.tag==='r')fail('unscoped remodel value');
  return node.children.map(n=>values(n,level)).join('');
}
function parseStats(s) {
  s=norm(s).replace(/なし/g,'');const result={};
  s=s.replace(/(火力|雷装|爆装|対空|対潜|索敵|命中|回避|装甲|射程)((?:[+-]\d+)+)/g,(_,stat,value)=>{result[stats[stat]]=(result[stats[stat]]||0)+[...value.matchAll(/[+-]\d+/g)].reduce((a,m)=>a+Number(m[0]),0);return '';});
  if(s)fail('unsupported bonus value '+s);
  return result;
}

export function compilePage(html, id, ships, observeCell=()=>{}) {
  const root=tree(html), blocks=all(root,n=>has(n,'bonus-contents'));
  if(!blocks.length)return null; // Absence is not proof of zero bonus.
  if(blocks.length!==1)fail('multiple bonus tables');
  const block=blocks[0], header=all(block,n=>n.tag==='th'&&has(n,'title'))[0];
  const heading=norm(text(header)).replace('装備ボーナス','').replace('対象艦を表示','');
  const duplicate=heading==='(重複可)'?0:heading==='(重複不可)'?1:null;
  const synergy=/^\(重複可、シナジー重複不可:対空電探\)$/.test(heading);
  if(duplicate===null&&!synergy)fail('unsupported stacking header '+heading);
  const resolve=shipResolver(root,ships), cells=all(block,n=>n.tag==='td'&&has(n,'fit'));
  if(!cells.length)fail('missing bonus cells');
  const compiled=cells.map(cell=>{
    const spans=cell.children.filter(n=>n.tag==='span');
    if(spans.length<2)fail('unknown cell structure');
    if(cell.children.some(n=>n.tag!=='span'&&norm(text(n))))fail('extra cell content');
    const label=text(spans.at(-1)), shipIds=resolve(label);
    const series=Array.from({length:11},(_,level)=>{
      const raw=spans.slice(0,-1).map(n=>values(n,level)).join('');
      const parts=raw.split('|AR|');
      if(parts.length>2||(!synergy&&parts.length!==1))fail('unexpected synergy');
      return {bonus:parseStats(parts[0].replace(/\+\s*$/,'')),extra:parts.length===2?parseStats(parts[1]):null};
    });
    return {label,ships:shipIds,series};
  });
  // Source rows are alternatives, not additive ship predicates. Reject an
  // overlap unless one row's target set is strictly more specific.
  const targets=compiled.map(cell=>cell.ships);
  compiled.forEach((cell,index)=>{cell.ships=targets[index].filter(ship=>!targets.some((other,j)=>j!==index&&other.includes(ship)&&other.length<targets[index].length&&other.every(id=>targets[index].includes(id))));});
  const seen=new Set(), rules=[];
  for(const cell of compiled){
    for(const ship of cell.ships){if(seen.has(ship))fail('overlapping ship rows');seen.add(ship);}
    if(!cell.ships.length)continue;
    let previous={},previousExtra={};
    const delta=(current,before)=>Object.fromEntries([...new Set([...Object.keys(current),...Object.keys(before)])].map(key=>[key,(current[key]||0)-(before[key]||0)]).filter(([,v])=>v!==0));
    for(let level=0;level<=10;level++){
      const {bonus,extra}=cell.series[level];
      const common={ships:cell.ships,ids:[id],remodel:level};
      const change=delta(bonus,previous), extraChange=delta(extra||{},previousExtra);
      if((duplicate===1&&level>0&&Object.values(change).some(v=>v<0))||Object.values(extraChange).some(v=>v<0))fail('nonmonotone nonstacking bonus');
      if(Object.keys(change).length)rules.push({...common,bonus:change,num:duplicate??0});
      if(Object.keys(extraChange).length)rules.push({...common,bonus:extraChange,num:1,requiresAR:1});
      previous=bonus;previousExtra=extra||{};
    }
  }
  for(const cell of compiled)if(cell.ships.length)observeCell(cell,duplicate??0);
  return rules;
}

export function compileAkashi(ships, equipment, repo='REF/akashi-list') {
  const commit=execFileSync('git',['-C',repo,'rev-parse','HEAD'],{encoding:'utf8'}).trim();
  const changed=execFileSync('git',['-C',repo,'status','--porcelain'],{encoding:'utf8'}).trim();
  if(changed)fail('akashi-list working tree must be clean');
  const hash=crypto.createHash('sha256'), rules=[], covered=[], unsupported=[], absent=[],oracle=[];
  for(const item of equipment){
    const filename=path.join(repo,'detail',`w${String(item.id).padStart(3,'0')}.html`);
    if(!fs.existsSync(filename)){absent.push(item.id);continue;}
    const html=fs.readFileSync(filename,'utf8');hash.update(String(item.id)).update(html);
    try{const result=compilePage(html,item.id,ships,(cell,once)=>{
      // Expected totals are read from the absolute HTML table values, NOT from
      // the delta rules being tested by Rust. Mixed levels test nonstacking.
      for(const ship of cell.ships.slice(0,2))for(let level=0;level<=10;level++)for(const levels of [[level],[0,level],[level,level]]) {
        const expected={};const selected=once?[Math.max(...levels)]:levels;
        for(const l of selected)for(const [key,value] of Object.entries(cell.series[l].bonus))expected[key]=(expected[key]||0)+value;
        oracle.push({equipment:item.id,ship,items:levels.map(l=>[item.id,l]),expected});
        const extra=cell.series[level].extra;
        if(extra){const radar=equipment.find(e=>e.id!==item.id&&e.icon===11&&e.aa>=2);if(!radar)fail('missing oracle radar');
          const withRadar={...expected};for(const [key,value] of Object.entries(extra))withRadar[key]=(withRadar[key]||0)+value;
          oracle.push({equipment:item.id,ship,items:[...levels.map(l=>[item.id,l]),[radar.id,0]],expected:withRadar});
        }
      }
    });if(result===null)absent.push(item.id);else{covered.push(item.id);rules.push(...result);}}
    catch(error){unsupported.push({id:item.id,name:item.name,reason:error.message});}
  }
  return {rules,covered,unsupported,absent,oracle:oracle.filter(c=>covered.includes(c.equipment)),source:{url:'https://github.com/yukikuri/akashi-list',commit,sha256:hash.digest('hex')}};
}
