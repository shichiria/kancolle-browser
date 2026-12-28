import fs from 'node:fs';
import vm from 'node:vm';
import assert from 'node:assert/strict';

// Execute the production overlay script against a minimal DOM. No game calls.
class Element {
  constructor(){this.children=[];this.style={};this.className='';this.classList={toggle(){}};}
  appendChild(node){node.parent=this;this.children.push(node);}
  remove(){this.parent.children=this.parent.children.filter(node=>node!==this);}
  setAttribute(){}
  querySelector(selector){return this.querySelectorAll(selector)[0];}
  querySelectorAll(selector){
    const all=this.children.flatMap(node=>[node,...node.querySelectorAll('*')]);
    return all.filter(node=>selector==='*' || (selector==='.cond-badge:not(.candidate)'
      ? node.className.split(' ').includes('cond-badge') && !node.className.split(' ').includes('candidate')
      : selector.slice(1).split('.').every(name=>node.className.split(' ').includes(name))));
  }
}
const root=new Element(),window={},intervals=new Map();let now=1000,nextId=0;
const context={window,document:{getElementById:()=>root,createElement:()=>new Element()},Date:{now:()=>now},
  setInterval(fn){intervals.set(++nextId,fn);return nextId;},clearInterval(id){intervals.delete(id);}};
const html=fs.readFileSync('public/nozaki-timer.html','utf8');
vm.runInNewContext(html.match(/<script>([\s\S]*?)<\/script>/)[1],context);
const badges=()=>root.querySelectorAll('.cond-badge:not(.candidate)');
window.showFleetStatus([], [10,20,30,40,50,60], [], true);
assert.equal(badges().length,6);
window.clearVisualConditions();assert.equal(badges().length,0);
window.showFleetStatus([], [30,40,50,60,70], [], true);
assert.deepEqual(badges().map(b=>b.textContent),['Cond 30','Cond 40','Cond 50','Cond 60','Cond 70']);
// Measured on the original client: the banner of card (column, row) spans
// x 424+513c..664+513c, y 216+168r..276+168r. The 58x24 badge sits 2px inside
// its top-right corner. Index 4 is the lower-left card.
const px=value=>Number(value.replace('px',''));
badges().forEach((badge,index)=>{
  const column=index%2,row=Math.floor(index/2);
  assert.equal(px(badge.style.left)+58,664+513*column-2,'fleet badge right inset');
  assert.equal(px(badge.style.top),216+168*row+2,'fleet badge top inset');
});
assert.equal(px(badges()[4].style.left),604);assert.equal(px(badges()[4].style.top),554);
now+=801;for(const tick of intervals.values())tick();assert.equal(badges().length,0);
window.showFleetStatus([], [49], []);now+=1000;for(const tick of intervals.values())tick();
assert.equal(badges().length,1,'legacy non-visual fleet badges retain their existing behavior');
window.showFleetStatus([],[],[85,20,100,7,49,49,49,49,49,49]);
const candidates=root.querySelectorAll('.cond-badge.candidate');assert.equal(candidates.length,10);
// Ship list row r: paper from x 538, in-fleet marker from x 559, row centre
// y 243+43r. The badge box is 20x18 (the stylesheet below is checked too).
const sheet=html.match(/\.cond-badge\.candidate \{([^}]*)\}/)[1];
assert.match(sheet,/width: 20px;/);assert.match(sheet,/height: 18px;/);
candidates.forEach((badge,row)=>{
  const left=px(badge.style.left),top=px(badge.style.top);
  assert.ok(left>=538,'candidate badge stays on the list paper');
  assert.ok(left+20<559,'candidate badge leaves the in-fleet marker free');
  assert.equal(top+9,243+43*row,'candidate badge is centred on its row');
});
assert.ok(candidates[2].className.split(' ').includes('three-digit'));
assert.ok(!candidates[0].className.split(' ').includes('three-digit'));
assert.ok(!candidates[3].className.split(' ').includes('three-digit'));
window.clearVisualConditions();assert.equal(root.querySelectorAll('.cond-badge.candidate').length,0);
const stars=()=>root.querySelectorAll('.equipment-bonus-star');
window.showEquipmentBonusStars([{row:0,tier:'large',score:10,reference:'akashi-list'},{row:9,tier:'small',score:7},{row:-1},{row:10},{row:1.5}]);
assert.equal(stars().length,2);assert.equal(stars()[0].textContent,'★');
// Equipment list row r: icon frame x 543..597 with its centre at y 216+45r,
// row centre y 217.5+45r, widest icon art from x 546.6, paper from x 503.
[[stars()[0],0],[stars()[1],9]].forEach(([star,row])=>{
  const left=px(star.style.left),centre=px(star.style.top)+11;
  assert.match(star.style.cssText,/width:22px;height:22px/);
  assert.ok(left>=503,'star stays on the list paper');
  assert.ok(left+22<=546,'star never covers an equipment icon');
  assert.ok(centre>=216+45*row && centre<=217.5+45*row,'star is level with the icon');
});
assert.match(stars()[0].style.cssText,/pointer-events:none/);
assert.equal(stars()[0].style.fontSize,'23px');assert.equal(stars()[1].style.fontSize,'14px');
assert.match(stars()[0].title,/大★.*10.*akashi-list/);assert.match(stars()[1].title,/小★.*7/);
window.showEquipmentBonusStars([{row:3}]);assert.equal(stars().length,1);assert.equal(px(stars()[0].style.top)+11,217+45*3);
assert.equal(stars()[0].style.fontSize,'14px','legacy or unknown tiers must not claim a highest rating');
window.clearVisualConditions();assert.equal(stars().length,0);
window.showEquipmentBonusStars([{row:0}]);now+=801;for(const tick of intervals.values())tick();assert.equal(stars().length,0);
window.showEquipmentBonusStars(null);assert.equal(stars().length,0);
console.log('PASS: COND compatibility; bonus star position, input invalidation, replacement, expiry and click-through');
