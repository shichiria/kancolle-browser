/* Offline-only reference generation. Never loaded in the live game. */
window.buildSelectorTemplates = async function () {
  const require = window.__offlineClient.require;
  const app = window.__offlineApp();
  const renderer = app.settings.renderer;
  const View = window.__offlineModule('ShipChoiceView').ShipChoiceView;
  const Sort = window.__offlineModule('ShipSortButton','ORGANIZE_FILTER').ShipSortButton;
  const Text = window.__offlineModule('TextBox').TextBox;
  // Generation needs only locally cached UI atlases, not a completed port
  // transition (which can wait on an uncached voice/BGM in offline fixtures).
  if (!PIXI.utils.TextureCache.organize_filter_6) {
    await new Promise((resolve,reject)=>{
      const loader=new PIXI.loaders.Loader();
      loader.onError.add(error=>reject(error));
      for(const name of ['organize_filter','organize_main','organize_ship'])
        loader.add('/kcs2/img/organize/'+name+'.json');
      loader.load(()=>resolve());
    });
  }
  const root = new PIXI.Container();
  const view = new View(Array(8).fill(true), true, 1, () => {});
  view.position.set(528,138); root.addChild(view);
  const sort = new Sort(); sort.position.set(592,41); view.addChild(sort);
  const target = PIXI.RenderTexture.create(1200,720);
  const templates = [];
  function pixels() { renderer.render(root,target,true); return renderer.plugins.extract.pixels(target); }
  function sample(group,value,x,y,w,h) {
    const data=pixels(), samples=[];
    for(let dy=2;dy<h-2;dy+=2)for(let dx=2;dx<w-2;dx+=2) {
      const p=((y+dy)*1200+x+dx)*4;
      if(x+dx<1200 && y+dy<720 && data[p+3]>=250)samples.push([x+dx,y+dy,...data.slice(p,p+3)]);
    }
    if(samples.length<15)throw Error('Insufficient opaque samples: '+group);
    templates.push({group,value,samples});
  }
  // Japanese labels and icon labels are presentation variants, not filters.
  for(const japanese of [true,false]) {
    view._japanese=japanese; view.setFilterText();
    for(let i=0;i<8;i++)for(const enabled of [false,true]) {
      const button=view.filterBtns[i];
      button._isFilter=enabled; button.texture=enabled?button.texture_on:button.texture_off;
      sample('filter'+i,Number(enabled),528+button.x,138+button.y,button.width,24);
    }
  }
  for(let mode=1;mode<=6;mode++){sort.update(mode);sample('sort',mode,1120,179,sort.width,sort.height);}
  view._eventFilter.visible=false;
  sample('tag',1,1139,142,61,40);
  view._eventFilter.visible=true;
  for(let tag=1;tag<=3;tag++) {
    view._eventFilter._update(tag);view._eventFilter._deactivateTween();
    // "All ships" pulses from alpha 0 -> 1 -> 0 every 1200 ms. Each phase
    // represents the SAME filter state; do not relax the recognition threshold.
    for(let phase=0;phase<=(tag===1?16:0);phase++) {
      view._eventFilter._img_light.alpha=phase/16;
      sample('tag',tag,1139,142,61,40);
    }
  }
  // Validate intermediate phases not used as references, plus both other
  // filter states. Abort before installation on an ambiguous classification.
  let tagAnimationChecks=0;
  for(let tag=1;tag<=3;tag++) {
    view._eventFilter._update(tag);view._eventFilter._deactivateTween();
    for(let phase=0;phase<=(tag===1?64:0);phase++) {
      view._eventFilter._img_light.alpha=phase/64;
      const data=pixels(), scores=new Map();
      for(const template of templates.filter(t=>t.group==='tag')) {
        let sum=0;
        for(const [x,y,r,g,b] of template.samples) {
          const p=(y*1200+x)*4;
          sum+=Math.abs(data[p]-r)+Math.abs(data[p+1]-g)+Math.abs(data[p+2]-b);
        }
        const error=sum/(template.samples.length*3);
        scores.set(template.value,Math.min(scores.get(template.value)??Infinity,error));
      }
      const ranked=[...scores].sort((a,b)=>a[1]-b[1]);
      if(ranked[0][0]!==tag || ranked[0][1]>8 || ranked[1][1]-ranked[0][1]<2)
        throw Error('Unrecognized tag animation: '+JSON.stringify({tag,phase,ranked}));
      tagAnimationChecks++;
    }
  }
  // Two fixed header fragments reject other screens and moving/dimmed dialogs.
  sample('guard',1,589,184,135,22);
  root.removeChild(view);
  const text=new Text(30,0x1dbdc0);root.addChild(text);
  const pages=[];
  for(let page=1;page<=150;page++) {
    text.text=String(page);text.position.set(24-Math.floor(text.width/2),20-Math.floor(text.height/2));
    const data=pixels(),mask=[];
    for(let y=0;y<40;y++)for(let x=0;x<48;x++) {
      const p=(y*1200+x)*4;
      if(data[p+3]>100 && data[p+1]-data[p]>45 && data[p+2]-data[p]>45)mask.push(y*48+x);
    }
    pages.push({page,mask});
  }
  text.destroy();
  const DeckSelector=window.__offlineModule('DeckSelector').DeckSelector;
  const Emblem=window.__offlineModule('DeckIndexEmblem').DeckIndexEmblem;
  const deckSelector=new DeckSelector();deckSelector.position.set(177,165);
  deckSelector.initialize(true,true,true,true);root.addChild(deckSelector);
  for(let fleet=1;fleet<=4;fleet++) {
    deckSelector.update(fleet);
    sample('fleet-selected',fleet,177,165,180,32);
  }
  const emblems=[];
  for(let slot=0;slot<6;slot++) {
    const emblem=new Emblem();emblem.position.set(165+513*(slot%2),198+168*Math.floor(slot/2));
    root.addChild(emblem);emblems.push(emblem);
    for(let number=1;number<=7;number++) {
      emblem.update(number-1);
      sample('fleet-slot'+slot,number,emblem.x,emblem.y,emblem.width,emblem.height);
    }
  }
  // Original UI components rendered at their original ShipSlotLayer positions.
  // These are synthetic seven-ship fixtures, never a mutation of the live deck.
  const fleetFrames=[];
  for(const [fleet,origin] of [[1,0],[2,0],[3,0],[3,2],[4,0]]) {
    deckSelector.update(fleet);
    const count=fleet===3 && origin===2 ? 5 : 6;
    emblems.forEach((emblem,slot)=>{emblem.visible=slot<count;emblem.update(origin+slot);});
    renderer.render(root,target,true);
    fleetFrames.push({fleet,origin,slotNumbers:Array.from({length:count},(_,slot)=>origin+slot+1),png:renderer.plugins.extract.canvas(target).toDataURL('image/png')});
  }
  target.destroy(true);view.dispose();deckSelector.dispose();emblems.forEach(e=>e.dispose());
  const response=await fetch('/__offline/selector-templates',{method:'POST',body:JSON.stringify({schema:1,templates,pages,fleetFrames,validation:{tagAnimationChecks}})});
  if(!response.ok)throw Error(await response.text());
  return response.json();
};

window.captureSelectorFrame = async function () {
  const app=window.__offlineApp();
  const View=window.__offlineModule('ShipChoiceView').ShipChoiceView;
  let choice=null,pager=null,sort=null;
  function find(node) {if(node instanceof View && node.visible)choice=node;for(const c of node.children||[])find(c);}
  find(app.view);
  if(choice) {pager=choice.children.find(c=>Array.isArray(c.textChanges));sort=choice.children.find(c=>c instanceof window.__offlineModule('ShipSortButton','ORGANIZE_FILTER').ShipSortButton);}
  const target=PIXI.RenderTexture.create(1200,720);
  app.settings.renderer.render(app.view,target,true);
  const png=app.settings.renderer.plugins.extract.canvas(target).toDataURL('image/png');target.destroy(true);
  const memory=window.__offlineModule('OrganizeSceneMemory').OrganizeSceneMemory;
  const truth=choice?{filters:choice.getFilterStatus(),sort:memory.shipSortKeyType,tag:choice.getEventFilterStatus(),page:pager?.focusIndex,ids:choice.listItems.filter(n=>n.visible).map(n=>n.memShipId)}:null;
  await fetch('/__offline/capture',{method:'POST',body:JSON.stringify({schemaVersion:3,scene:'SelectorTest',nodes:[],selectorFrame:{png,truth}})});
};
if(!window.selectorFrameListener) {
  window.selectorFrameListener=true;
  let timer; for(const event of ['click','wheel']) document.addEventListener(event,()=>{clearTimeout(timer);timer=setTimeout(()=>window.captureSelectorFrame().catch(console.error),500);},{passive:true});
}
