// Executed only by the isolated local component-test page, never the live iframe.
window.buildEquipmentBonusTemplates = async function(controlsOnly=false) {
  const require=window.__offlineClient.require, app=window.__offlineApp();
  if(!window.__bonusCapturePatched) {
    const inspect=window.offlineInspect;
    window.offlineInspect=function(){
      const result=inspect();
      if(result.equipmentFrame){
        const target=PIXI.RenderTexture.create(1200,720);app.settings.renderer.render(app.view,target,true);
        result.equipmentFrame.png=app.settings.renderer.plugins.extract.base64(target);target.destroy(true);
      }
      return result;
    };
    window.__bonusCapturePatched=true;
  }
  const data=await (await fetch(controlsOnly?'/__offline/equipment-bonus-templates.json':'/__offline/equipment-bonus-data.json')).json();
  const loader=new PIXI.loaders.Loader();
  for(const name of ['remodel/remodel_main','common/common_main','common/common_misc','common/common_sort']) {
    if(!PIXI.utils.TextureCache[name.split('/')[1]+'_0']) loader.add('/kcs2/img/'+name+'.json');
  }
  await new Promise((resolve,reject)=>{loader.onError.add(e=>reject(e));loader.load(resolve);});
  const root=new PIXI.Container(), renderer=app.settings.renderer;
  const list=new (window.__offlineModule('SlotItemList').SlotItemList)(()=>{},()=>{},()=>{});
  list.position.set(501,141);root.addChild(list);
  list._clear(); // Also hides the empty-list label which otherwise covers row 1.
  const row=list._listItems[0];row.visible=true;
  // Only original static components; no model mutation or game requests.
  const target=PIXI.RenderTexture.create(1200,720);
  const pixels=()=>{renderer.render(root,target,true);return renderer.plugins.extract.pixels(target);};
  const templates=[];
  function sample(group,value,rect) {
    const p=pixels(),samples=[];
    for(let y=rect[1];y<rect[1]+rect[3];y+=2)for(let x=rect[0];x<rect[0]+rect[2];x+=2){let i=(y*1200+x)*4;if(p[i+3]>=250)samples.push([x,y,p[i],p[i+1],p[i+2]]);}
    if(samples.length<15)throw Error('Insufficient samples '+group);
    templates.push({group,value,samples});
  }
  sample('guard',1,[540,107,280,25]);
  sample('list-guard',1,[795,238,100,2]);
  // The original unequippable-row shade also covers the translucent divider.
  // Both are normal list states; an open filter menu matches neither.
  row.overArea.visible=true;row.focus.visible=false;
  sample('list-guard',1,[795,238,100,2]);
  row.overArea.visible=false;
  row.visible=false;
  const SlotUtil=window.__offlineModule('SlotUtil').SlotUtil, FilterUtil=window.__offlineModule('SlotFilterUtil').SlotFilterUtil;
  const modes=window.__offlineModule('SlotListMode').SlotListMode, states=window.__offlineModule('SlotitemModelHolder').SlotSetState;
  const Task=window.__offlineModule('TaskChoiceSlotItem').TaskChoiceSlotItem;
  const masters=data.equipment.map(e=>app.model.slot.getMst(e.id));
  const selector={items:{},ships:{},filters:[],set_mode:modes.SET,unset_mode:modes.UNSET,set_types:app.model.slot.getEquipTypeAll().map(e=>e.id)};
  for(const e of masters) selector.items[e.mstID]={kind:e.equipType,sort:e.equipTypeSp,filter:e.equipTypeForFilter,equip:e.mstID===467?95:e.equipTypeSp};
  // The complete normal-slot exception table of the client this pack is built
  // for. It is re-read from SlotUtil.excludeEquipList whenever the client
  // changes; the check below fails for owned ships if the table is stale.
  function exclusions(id,slot) {
    if([553,554].includes(id)&&slot>=2)return [2,3];
    if([622,623,624].includes(id)&&slot===3)return [1,2,5,22];
    if([622,623,624].includes(id)&&slot===4)return selector.set_types.filter(t=>![12,21,43].includes(t));
    if([662,663,668].includes(id)&&slot===3)return [5];
    if([968,963].includes(id)&&slot===3)return [1,5,13];
    if(id===978&&slot===2)return [2];
    // Added by the 2026-12 client (SlotUtil.excludeEquipList).
    if([961,1035].includes(id)&&slot===3)return [1,5];
    if([743,744,745].includes(id)&&slot===3)return selector.set_types.filter(t=>![21,43].includes(t));
    if(id===1071&&[3,4].includes(slot))return [1,2,5,10,11,45];
    if([748,749].includes(id)&&[3,4].includes(slot))return selector.set_types.filter(t=>![11,18,19,21,43,46].includes(t));
    if(id===753&&[3,4].includes(slot))return [1,2,10,11,13,22,24,45,46];
    if([750,751,752].includes(id)&&slot===3)return [1,2,5,13,22,24,46];
    return [];
  }
  for(const ship of data.ships) {
    const equip=app.model.equip.get(ship.id);
    if(!equip)continue;
    selector.ships[ship.id]={types:equip.equip_types,items:masters.filter(e=>equip.isEquipmentValid(e.mstID,selector.items[e.mstID].equip)).map(e=>e.mstID),exclusions:Array.from({length:6},(_,slot)=>exclusions(ship.id,slot))};
  }
  for(const ship of app.model.ship.getAll())for(let slot=0;slot<ship.getSlotitems().length;slot++) {
    if(JSON.stringify(exclusions(ship.mstID,slot))!==JSON.stringify(SlotUtil.excludeEquipList(ship.memID,slot,false)))throw Error('Slot exclusion mismatch');
  }
  list._slotItemFilterView.initialize(0,0);
  list._listHeader.update(modes.UNSET);list._inUseMarker.visible=false;
  for(const [key,details] of Object.entries(list._slotItemFilterView._FILTER_MAP))for(const detail of [0,...details||[]]) {
    const filter=Number(key),level=filter===15&&[152,153].includes(detail)?FilterUtil.convFilterTargetLevel(detail):null;
    const items=level===null?SlotUtil.filter(masters,FilterUtil.convtype3FilterType(filter),FilterUtil.convtype3FilterDetailType(detail)).map(e=>e.mstID):[];
    selector.filters.push({filter,detail,level,items,sort:Task.prototype._getSortKey(filter,detail)});
    list._slotItemFilterView.update(filter,detail);
    await new Promise(resolve=>setTimeout(resolve,160));
    for(const mode of [modes.UNSET,modes.SET]) {
      list._listHeader.update(mode);
      sample('selection',filter*1000+detail,[747,151,170,36]);
    }
  }
  for(const mode of [modes.UNSET,modes.SET]) {
    list._listHeader.update(mode);list._changeListSwitch.update(mode);sample('mode',mode,[1070,153,125,30]);
  }
  if(controlsOnly) {
    const pack={...data,templates:[...data.templates.filter(t=>!['guard','list-guard','selection','mode'].includes(t.group)),...templates]};
    const response=await fetch('/__offline/equipment-bonus-templates',{method:'POST',body:JSON.stringify(pack)});
    root.destroy({children:true});target.destroy(true);
    if(!response.ok)throw Error(await response.text());return response.json();
  }
  const oracle=[];
  const owned=app.model.ship.getAll(), chosen=new Map();
  // Cover every owned ship type plus all exceptional normal-slot layouts.
  for(const s of owned)if(!chosen.has(s.shipTypeID))chosen.set(s.shipTypeID,s);
  const cases=[...chosen.values()].map(s=>[s,0]);
  for(const s of owned.filter(s=>[553,554,622,623,624,662,663,668,968,963,978].includes(s.mstID)))
    for(let slot=2;slot<s.getSlotitems().length;slot++)cases.push([s,slot]);
  for(const [ship,slot] of cases) {
    const task=Object.create(Task.prototype);
    Object.assign(task,{_mem_ship_id:ship.memID,_slot_index:slot,_isEditExtraSlot:false,_excludeList:SlotUtil.excludeEquipList(ship.memID,slot,false)});
    task._unsetList=task._initUnSetList(ship.memID,false,task._excludeList);
    task._unsetList_all=app.model.slot.createSlotList(states.UNSET).items;
    task._unset_land_plane=app.model.slot.createSlotList(states.UNSET,{target_equip_types:[47,48,49,53,91]}).items;
    task._setList=task._initSetList(ship.memID,false,task._excludeList);
    task._setList_all=app.model.slot.createSlotList(states.SET);
    task._setList_all.items=task._setList_all.items.filter(e=>task._setList_all.equipped_ship[e.memID]!==ship.memID);
    for(const mode of [modes.UNSET,modes.SET])for(const f of selector.filters) {
      const rows=task._genFilterAndSortSlotItems(mode,f.filter,f.detail);
      oracle.push({ship:ship.memID,slot,selection:{mode,filter:f.filter,detail:f.detail,page:0},ids:rows.map(r=>r.item.memID)});
    }
  }
  const Text=window.__offlineModule('TextBox').TextBox;
  list.visible=false;
  const digit=new Text(30,0x1dbdc0);root.addChild(digit);
  const pages=[];
  const digitTarget=PIXI.RenderTexture.create(48,40);
  for(let page=1;page<=999;page++) {
    digit.text=String(page);digit.position.set(24-Math.floor(digit.width/2),20-Math.floor(digit.height/2));
    renderer.render(root,digitTarget,true);const p=renderer.plugins.extract.pixels(digitTarget),mask=[];
    for(let y=0;y<40;y++)for(let x=0;x<48;x++){const i=(y*48+x)*4;if(p[i+3]>100&&p[i+1]-p[i]>45&&p[i+2]-p[i]>45)mask.push(y*48+x);}
    pages.push({page,mask});
  }
  digit.destroy();digitTarget.destroy(true);list.visible=true;
  // The original BackArea darkens the left detail panel by 50%.
  const bg=new PIXI.Sprite(window.__offlineModule('COMMON_MAIN').COMMON_MAIN.getTexture(13));bg.position.set(147,141);root.addChildAt(bg,0);
  const name=new Text(27,0x54483c);name.position.set(189,161);root.addChild(name);
  const lv=new Text(28,0x54483c);lv.position.set(471,165);lv.anchor.x=1;root.addChild(lv);
  const shade=new PIXI.Graphics();shade.beginFill(0,0.5);shade.drawRect(0,103,501,617);shade.endFill();root.addChild(shade);
  for(const ship of data.ships) {name.text=ship.name;sample('ship',ship.id,[189,161,180,36]);}
  name.text='';
  for(let level=1;level<=200;level++) {
    lv.text=String(level);lv.anchor.x=1;lv.x=471;
    if(level===99){lv.anchor.x=0;lv.x=147+238+9+window.__offlineModule('COMMON_MISC').COMMON_MISC.getTexture(187).width;}
    sample('ship-level',level,[405,165,66,36]);
  }
  const pack={...data,schema:2,templates,selector,pages,selector_oracle:oracle};
  const response=await fetch('/__offline/equipment-bonus-templates',{method:'POST',body:JSON.stringify(pack)});
  if(!response.ok)throw Error('Reference installation failed');
  root.destroy({children:true});target.destroy(true);
  return response.json();
};

// Explicit, visible test-harness control only. This changes local fixture UI
// state, never equipment assignment, never contacts a live game endpoint.
window.captureEquipmentSelectorCases=async function() {
  if(location.hostname!=='127.0.0.1')throw Error('Offline only');
  const app=window.__offlineApp();
  const task=app.view.getNowScene()?._taskChoiceSlotItem;
  if(!task?._slotitemlist?.parent || task._slot_index<0)throw Error('通常装備スロットの候補一覧を開いてください');
  const view=task._slotitemlist;
  if(view._slotItemFilterView._show_list || view._slotItemFilterView._reselect_slot_filter_detail)throw Error('フィルタメニューを閉じてください');
  const saved={...task._memory},source=task._sourceSlotItems;
  const modes=window.__offlineModule('SlotListMode').SlotListMode;
  let count=0;
  try {
    for(const mode of [modes.UNSET,modes.SET])for(const [key,details] of Object.entries(view._slotItemFilterView._FILTER_MAP))for(const detail of [0,...details||[]]) {
      const filter=Number(key),rows=task._genFilterAndSortSlotItems(mode,filter,detail);
      const pages=new Set([0]);
      if([0,15,16].includes(filter) && rows.length>10) {pages.add(Math.floor((rows.length-1)/20));pages.add(Math.floor((rows.length-1)/10));}
      for(const page of pages) {
        Object.assign(task._memory,{mode,filter,filter_detail:detail,slotItemPage:page});
        task._sourceSlotItems=rows;view.update(rows,task._memory);
        await new Promise(resolve=>setTimeout(resolve,180));
        const response=await fetch('/__offline/capture',{method:'POST',body:JSON.stringify(window.offlineInspect())});
        if(!response.ok)throw Error(await response.text());count++;
      }
    }
  } finally {Object.assign(task._memory,saved);task._sourceSlotItems=source;view.update(source,saved);}
  return {frames:count};
};
