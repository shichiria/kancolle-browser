/* Runs only in the local, network-restricted derivative of the game. */
// Advance from the fixture's time, avoiding already-expired dock polling loops.
const OfflineNativeDate = Date;
const offlineClockOffset = window.__offlineSnapshotEpoch - OfflineNativeDate.now();
function OfflineDate(...args) {
  if (!new.target) return new OfflineNativeDate(OfflineDate.now()).toString();
  return Reflect.construct(OfflineNativeDate,args.length ? args : [OfflineDate.now()],new.target);
}
Object.setPrototypeOf(OfflineDate,OfflineNativeDate);
OfflineDate.prototype=OfflineNativeDate.prototype;
OfflineDate.now=()=>OfflineNativeDate.now()+offlineClockOffset;
window.Date=OfflineDate;
window.open = () => { throw new Error('External windows are disabled in offline inspection'); };
window.offlineInspect = function () {
  const app = window.__offlineClient.require(0x48be).default;
  const labels = new Map();
  const moduleIds = new Map();
  for (const [moduleId,module] of Object.entries(window.__offlineClient.cache)) {
    for (const [name, value] of Object.entries(module.exports || {})) if (typeof value === 'function') { labels.set(value, name); moduleIds.set(value,Number(moduleId)); }
  }
  const root = app.view;
  const canvas = document.querySelector('canvas');
  const rect = canvas?.getBoundingClientRect();
  const nodes = [];
  const inspectionErrors = [];
  const nameOf = obj => labels.get(obj.constructor) || obj.constructor?.name || 'DisplayObject';
  function visit(node, path, visible, interactiveAncestors, masks, ancestorsRenderable = true) {
    // PIXI's interaction traversal checks visible, not alpha/renderable. A fully
    // transparent hit surface can still receive clicks (e.g. dialog backdrops).
    const inputVisible = visible && node.visible !== false;
    const renderable = ancestorsRenderable && node.renderable !== false;
    const shown = inputVisible && renderable && node.worldAlpha > 0;
    const currentMasks = node.mask ? [...masks, path + '.mask'] : masks;
    const matrix = node.worldTransform;
    if (node.interactive) {
      try {
      const b = node.getBounds();
      const hit = node.hitArea;
      const shape = hit ? { type:hit.type, constructor:hit.constructor?.name, x:hit.x,y:hit.y,width:hit.width,height:hit.height,radius:hit.radius,points:hit.points } : null;
      const bounds = { x:b.x,y:b.y,width:b.width,height:b.height };
      let area = bounds;
      if (hit && matrix) {
        const radius = hit.radius;
        const ellipse = hit instanceof PIXI.Ellipse;
        const rx = radius ?? (ellipse ? hit.width : 0);
        const ry = radius ?? (ellipse ? hit.height : 0);
        const local = hit.points ? Array.from(hit.points).reduce((p,v,i,a) => (i%2 ? p : [...p,{x:v,y:a[i+1]}]),[]) : [
          {x:hit.x-rx,y:hit.y-ry},
          {x:hit.x+(radius ?? hit.width ?? 0),y:hit.y-ry},
          {x:hit.x+(radius ?? hit.width ?? 0),y:hit.y+(radius ?? hit.height ?? 0)},
          {x:hit.x-rx,y:hit.y+(radius ?? hit.height ?? 0)},
        ];
        const points = local.map(p => matrix.apply(p));
        const xs = points.map(p=>p.x), ys = points.map(p=>p.y);
        area = {x:Math.min(...xs),y:Math.min(...ys),width:Math.max(...xs)-Math.min(...xs),height:Math.max(...ys)-Math.min(...ys)};
      }
      const verifiedPoints = [];
      if (inputVisible && interactiveAncestors && area.width > 0 && area.height > 0) {
        for (const [fx,fy] of [[.5,.5],[.25,.5],[.75,.5],[.5,.25],[.5,.75]]) {
          const point = new PIXI.Point(area.x+area.width*fx,area.y+area.height*fy);
          if (point.x<0 || point.y<0 || point.x>=canvas.width || point.y>=canvas.height) continue;
          let target = app.settings.renderer.plugins.interaction.hitTest(point, root);
          while (target && target !== node) target = target.parent;
          if (target === node) verifiedPoints.push({x:point.x,y:point.y});
        }
      }
      const screenBounds = rect && { x:rect.x+area.x*rect.width/canvas.width,y:rect.y+area.y*rect.height/canvas.height,width:area.width*rect.width/canvas.width,height:area.height*rect.height/canvas.height };
      nodes.push({ path, class:nameOf(node), sourceModule:moduleIds.get(node.constructor), visible:inputVisible, drawn:shown, ancestorAllowsChildren:interactiveAncestors, alpha:node.worldAlpha, bounds, hitBounds:area, screenBounds, hitArea:shape, transform:matrix && {a:matrix.a,b:matrix.b,c:matrix.c,d:matrix.d,tx:matrix.tx,ty:matrix.ty}, masks:currentMasks, events:node.eventNames?.().map(String) || [], buttonMode:node.buttonMode, verifiedPoints });
      } catch(error) {
        // Some inactive/destroyed sprites retain interactive=true but no texture.
        // Keep this explicit: a partial capture must never imply full coverage.
        inspectionErrors.push({path,class:nameOf(node),visible:inputVisible,message:error.message,stack:error.stack});
      }
    }
    for (const [index, child] of (node.children || []).entries()) {
      const field = Object.keys(node).find(k => !['parent','children'].includes(k) && node[k] === child);
      visit(child, `${path}.${field || `${nameOf(child)}[${index}]`}`, inputVisible, interactiveAncestors && node.interactiveChildren !== false, currentMasks, renderable);
    }
  }
  // Force current world matrices before recording bounds.
  root.getBounds();
  visit(root, nameOf(root), true, true, []);
  const scene=root.getNowScene(), task=scene?._taskChoiceSlotItem;
  let equipmentFrame=null;
  if(task?._slotitemlist?.parent) {
    const ship=app.model.ship.get(task._mem_ship_id);
    const list=task._slotitemlist;
    const imageTarget=PIXI.RenderTexture.create(1200,720);
    app.settings.renderer.render(root,imageTarget,true);
    equipmentFrame={png:app.settings.renderer.plugins.extract.base64(imageTarget),truth:{
      ship:task._mem_ship_id,master:ship.mstID,level:ship.level,slot:task._slot_index,
      selection:{mode:task._memory.mode,filter:task._memory.filter,detail:task._memory.filter_detail,page:task._memory.slotItemPage},
      blocked:!!(list._slotItemFilterView._show_list || list._slotItemFilterView._reselect_slot_filter_detail),
      source:task._sourceSlotItems.map(r=>r.item.memID),
      list:{x:list.x,y:list.y},shipDetail:{x:scene._shipDetail.x,y:scene._shipDetail.y},
      rows:list._listItems.filter(r=>r.visible).map(r=>{const e=app.model.slot.get(r.memSlotItemId);return {id:e.memID,master:e.mstID,level:e.level,name:e.name};})}};
    imageTarget.destroy(true);
  }
  return { schemaVersion:2, capturedAt:new OfflineNativeDate().toISOString(), fixtureTime:new Date().toISOString(), scene:nameOf(scene), canvas:{width:canvas?.width,height:canvas?.height}, coordinateSpace:'game canvas; screenBounds are iframe viewport CSS pixels', nodes, inspectionErrors, equipmentFrame };
};
let offlineCaptureTimer;
document.addEventListener('click', () => {
  clearTimeout(offlineCaptureTimer);
  offlineCaptureTimer = setTimeout(async () => {
    try {
      await fetch('/__offline/capture', {method:'POST',body:JSON.stringify(window.offlineInspect())});
    } catch (error) { console.error('Offline capture failed', error); }
  }, 2500);
});
window.offlineHitTest = function (x,y) {
  const app = window.__offlineClient.require(0x48be).default;
  const target = app.settings.renderer.plugins.interaction.hitTest(new PIXI.Point(x,y), app.view);
  return target ? { class:target.constructor?.name, events:target.eventNames?.().map(String) || [] } : null;
};
window.offlineGoScene = async function (id) {
  if (![0,11,12,13,14,15,21,23,24,25,26,31].includes(id)) throw new Error('この画面は対象外です');
  const app=window.__offlineClient.require(0x48be).default;
  if (!app.model.basic.member_id || !app.view.portMain.visible || app.scene.isChangingNow()) throw new Error('起動・画面遷移の完了を待ってください');
  app.scene.change(id);
  const deadline=Date.now()+20000;
  while(app.scene.isChangingNow()) {
    if(Date.now()>deadline)throw new Error('画面遷移が完了しません。ローカルの不足記録を確認してください');
    await new Promise(resolve=>setTimeout(resolve,100));
  }
  await new Promise(resolve=>requestAnimationFrame(()=>requestAnimationFrame(resolve)));
  // Scene initialization can finish before its entrance animation releases input.
  await new Promise(resolve=>setTimeout(resolve,2500));
};
