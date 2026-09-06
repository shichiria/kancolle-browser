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
assert.equal(badges()[4].style.left,'607px');assert.equal(badges()[4].style.top,'554px');
now+=801;for(const tick of intervals.values())tick();assert.equal(badges().length,0);
window.showFleetStatus([], [49], []);now+=1000;for(const tick of intervals.values())tick();
assert.equal(badges().length,1,'legacy non-visual fleet badges retain their existing behavior');
window.showFleetStatus([],[],[85,20]);assert.equal(root.querySelectorAll('.cond-badge.candidate').length,2);
window.clearVisualConditions();assert.equal(root.querySelectorAll('.cond-badge.candidate').length,0);
console.log('PASS: six-to-five badge replacement, seventh ship position, input invalidation, expiry, legacy and candidate compatibility');
