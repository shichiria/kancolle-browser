import fs from 'node:fs';
import vm from 'node:vm';
import assert from 'node:assert/strict';

class Element {
  constructor() { this.children=[]; this.style={}; this.className=''; this.classList={toggle(){}}; }
  appendChild(node) { node.parent=this; this.children.push(node); }
  remove() { this.parent.children=this.parent.children.filter(node=>node!==this); }
  setAttribute() {}
  querySelector(selector) { return this.querySelectorAll(selector)[0]; }
  querySelectorAll(selector) {
    const all=this.children.flatMap(node=>[node,...node.querySelectorAll('*')]);
    return all.filter(node=>selector==='*' || (selector==='.cond-badge:not(.candidate)'
      ? node.className.split(' ').includes('cond-badge') && !node.className.split(' ').includes('candidate')
      : selector.slice(1).split('.').every(name=>node.className.split(' ').includes(name))));
  }
}
function layer() {
  const root=new Element(), window={}, intervals=new Map(); let now=1000, id=0;
  const context={window,document:{getElementById:()=>root,createElement:()=>new Element()},Date:{now:()=>now},
    setInterval(fn){intervals.set(++id,fn);return id;},clearInterval(key){intervals.delete(key);}};
  vm.runInNewContext(fs.readFileSync('public/nozaki-timer.html','utf8').match(/<script>([\s\S]*?)<\/script>/)[1],context);
  return {root,window,intervals,tick(ms){now+=ms;for(const fn of [...intervals.values()]) fn();}};
}
const timer=layer(), labels=layer();
const data=[{kind:'supply',deadline_ms:61000,ship_name:'野埼',effect:'回復',target_count:5}];
timer.window.showFleetStatus(data,[],[],false);
labels.window.showFleetStatus([],[54,54],[],true);
const card=timer.root.querySelector('.timer');
const intervalCount=timer.intervals.size;
assert.equal(card.querySelector('.value').textContent,'01:00');
for(let i=0;i<10;i++) {
  timer.tick(180); labels.tick(180);
  timer.window.showFleetStatus(data,[],[],false);
  labels.window.clearVisualConditions();
  labels.window.showFleetStatus([],[54,54],[],true);
  assert.equal(timer.root.querySelector('.timer'),card,'recognition refresh/input must not rebuild the timer');
}
assert.equal(card.querySelector('.value').textContent,'00:59');
assert.equal(labels.root.querySelectorAll('.cond-badge').length,2,'same values return after invalidation');
labels.tick(801);
assert.equal(labels.root.querySelectorAll('.cond-badge').length,0,'unconfirmed labels still expire');
labels.window.showFleetStatus([],[54,54],[],true);
assert.equal(labels.root.querySelectorAll('.cond-badge').length,2,'expiry must not poison the render cache');
timer.tick(60000);
assert.equal(timer.root.querySelector('.timer'),card);
assert.equal(card.querySelector('.value').textContent,'母港更新待ち');
assert.equal(timer.intervals.size,intervalCount,'recognition refresh must not accumulate interval timers');
timer.window.showFleetStatus([],[],[],false);
assert.equal(timer.root.querySelectorAll('.timer').length,0,'navigation may intentionally clear the timer');
console.log('PASS: independent timer lifetime, stable DOM, countdown, label expiry/recovery and interval ownership');
