// Notices, overlay switches, minimap adjustment, zoom and UI size.
import fs from 'node:fs';
import path from 'node:path';
import * as u from './common.mjs';

const host = await u.freshHost();
const bar = u.bar(host);
const replay = (name) => u.replay(u.PROXY, name);
const RAW = path.join(process.env.LOCALAPPDATA, 'com.eo.kancolle-browser/sync/raw_api');
const recorded = (name) => JSON.parse(fs.readFileSync(path.join(RAW, fs.readdirSync(RAW).find((file) => file.includes(name))), 'utf8')).response_body;
const pressed = (selector) => host.evaluate(`document.querySelector('${selector}').ariaPressed === 'true'`);
u.windows('front', u.GAME);

// --- expeditions and practice
await u.setScreen(u.screenFile(u.SCREEN.homeport));
await replay('000002_api_start2_getData');
await replay('000644_api_port_port');
const now = Date.now();
const decks = recorded('000644').api_data.api_deck_port.map((deck, index) => ({
  ...deck, api_mission: index ? [1, 5, now + [0, 12345, 2700, 30][index] * 1000, 0] : [0, 0, 0, 0],
}));
await u.respond(u.PROXY, '/kcsapi/api_get_member/deck', { api_result: 1, api_result_msg: 'OK', api_data: decks });
await u.sleep(1600);
const items = await host.evaluate(`[...document.querySelectorAll('#kc-notices span')].map((e) => e.innerText + (e.className ? '(' + e.className + ')' : ''))`);
u.check('遠征の残り時間が常に見え、1分以内は強調', items.length === 3 && items[0].includes('3:2') && items[1].includes('45分') && items[2].includes('帰投(due)'), items);
await u.shotOfGame('r_bar.png');

const base = {
  open: ['kantai'], overlays: { minimap: true }, minimap_adjusting: false, in_sortie: true, taiha: [], exercise_minutes: 58,
  expeditions: [86340, 12345, 2700].map((seconds, index) => ({ fleet_id: index + 2, name: '長距離練習航海', return_time: Date.now() + seconds * 1000 })),
};
const show = async (state) => {
  await host.answer('get_control_bar_state', { ...base, ...state });
  await u.sleep(1300);
  return { text: await bar.notices(), cut: await bar.noticesAreCut() };
};
const full = await show({});
u.check('演習の締切と遠征3つが同時に収まる', full.text.includes('演習 58分') && full.text.includes('23:59') && !full.cut, full);
const long = await show({ taiha: ['Samuel B.Roberts Mk.II', '朝潮改二丁', 'Gambier Bay Mk.II'] });
u.check('大破中は大破だけを出し、艦名が長くても「大破」が残る', long.text.startsWith('⚠ 大破3隻') && !long.text.includes('遠征') && !long.text.includes('演習'), long);
await host.send('Fetch.disable');

// --- overlay switches, both ways
const pages = (await u.targets()).filter(({ url }) => /^http:\/\/(localhost:1420|tauri\.localhost)\/$/.test(url));
const views = await Promise.all(pages.map((target) => u.attach(({ ws }) => ws === target.ws)));
const isManagement = await Promise.all(views.map((page) => page.evaluate(`!!document.querySelector('.tab-bar')`)));
const management = views[isManagement.indexOf(true)];
const openTab = async (name) => { await management.evaluate(`[...document.querySelectorAll('.tab-btn')].find((e) => e.innerText.includes('${name}')).click()`); await u.sleep(400); };
await openTab('重ね表示');
const setting = (label) => `[...document.querySelectorAll('.overlay-setting-row')].find((row) => row.querySelector('strong').innerText.includes('${label}')).querySelector('input')`;
await host.click('#kc-minimap');
await u.sleep(500);
u.check('バーのミニマップ1クリックが設定画面にも反映', !(await management.evaluate(`${setting('ミニマップ')}.checked`)));
await management.evaluate(`${setting('ミニマップ')}.click()`);
await u.sleep(1300);
u.check('設定画面での変更がバーにも反映', await pressed('#kc-minimap'));
const places = () => host.evaluate(`['kc-minimap', 'kc-display'].map((id) => { const { left, right } = document.getElementById(id).getBoundingClientRect(); return [left, right].map(Math.round).join('-'); }).join(' ')`);
const closed = await places();
await host.click('#kc-display');
await u.sleep(200);
u.check('重ね表示を開いてもボタンの位置が動かず、2度押しで閉じられる', await places() === closed, { closed, open: await places() });
const switches = await host.evaluate(`[...document.querySelectorAll('[data-overlay]')].filter((e) => e.offsetWidth).map((e) => e.dataset.overlay)`);
const wrong = [];
for (const key of switches) {
  const selector = `[data-overlay=${key}]`;
  const states = [await pressed(selector)];
  for (let round = 0; round < 2; round += 1) {
    await host.click(selector);
    await u.sleep(250);
    states.push(await pressed(selector));
  }
  if (String(states) !== 'true,false,true') wrong.push([key, states]);
}
u.check('重ね表示6種をバーから切り替えられる', switches.length >= 6 && wrong.length === 0, wrong.length ? wrong : switches);

// --- minimap adjustment outside a sortie
await host.click('#kc-adjust');
await u.sleep(500);
const adjusting = u.windowOf('minimap');
u.check('調整中は出撃していなくても見本が出てマウスを受ける', adjusting.visible && !adjusting.clickthrough);
await u.shotOfGame('r_adjust.png');
const minimap = await u.appPage('minimap.html');
const invoke = (command, args) => minimap.evaluate(`window.__TAURI_INTERNALS__.invoke('${command}', ${JSON.stringify(args)})`);
await invoke('move_minimap', { dx: -100, dy: -150 });
await invoke('resize_minimap', { w: 400 });
await u.sleep(300);
u.check('動かした分・広げた分だけ変わる', String(u.placeOf('minimap')) === '715,436,1115,676', u.placeOf('minimap'));
await invoke('move_minimap', { dx: 5000, dy: 5000 });
await u.sleep(200);
u.check('ゲームの外へは出ない', String(u.placeOf('minimap').slice(2)) === '1200,748', u.placeOf('minimap'));
// A real drag of the map itself, up and to the left.
const point = (type, x, y) => minimap.send('Input.dispatchMouseEvent', { type, x, y, button: 'left', buttons: 1, clickCount: 1 });
const from = u.placeOf('minimap');
await point('mousePressed', 60, 60);
for (const step of [55, 50, 45, 40]) { await point('mouseMoved', step, step); await u.sleep(60); }
await point('mouseReleased', 40, 40);
await u.sleep(500);
const dragged = u.placeOf('minimap');
const settings = path.join(process.env.LOCALAPPDATA, 'com.eo.kancolle-browser.uitest');
const saved = fs.readdirSync(settings, { recursive: true }).map(String).find((file) => file.endsWith('minimap_layout.json'));
const layout = saved && JSON.parse(fs.readFileSync(path.join(settings, saved), 'utf8'));
u.check('ドラッグで動き、離した時の位置が保存される', dragged[0] < from[0] && dragged[1] < from[1] && layout && Math.abs(layout.x - dragged[0]) <= 1, { from, dragged, layout });
await host.click('#kc-adjust-reset');
await u.sleep(300);
u.check('元の位置へ戻る', String(u.placeOf('minimap')) === '815,586,1075,742', u.placeOf('minimap'));
await host.click('#kc-adjust');
await u.sleep(400);
const settled = u.windowOf('minimap');
u.check('決定するとクリックを通し、出撃外なので消える', settled.clickthrough && !settled.visible);
await host.click('#kc-adjust');
await u.sleep(400);
const again = u.windowOf('minimap').clickthrough;
await host.click('#kc-display');
await u.sleep(400);
u.check('調整中に「戻る」を押しても調整が終わり、クリックを通す', !again && u.windowOf('minimap').clickthrough);

// --- zoom
const fits = () => host.evaluate(`((bar) => bar.scrollWidth <= bar.clientWidth && document.getElementById('kc-reload').getBoundingClientRect().right <= innerWidth)(document.getElementById('kc-control-bar'))`);
await replay('000636_api_req_map_start');
for (const zoom of [0.5, 0.67, 1.5, 2]) {
  await bar.setZoom(zoom);
  await u.sleep(900);
  const place = u.placeOf('minimap');
  const expected = [815, 586, 1075, 742].map((value) => value * zoom);
  u.check(`倍率${zoom * 100}%: バーが1行に収まり、ミニマップが追従`, await fits() && place.every((value, index) => Math.abs(value - expected[index]) <= 1.5), place);
}
await bar.setZoom(1);
await u.sleep(700);
u.windows('minimize', u.GAME);
await u.sleep(600);
const hidden = u.windowOf('minimap');
u.windows('restore', u.GAME);
await u.sleep(600);
u.check('ゲームを最小化すると重ね表示も消え、戻すと戻る', !hidden.visible && !hidden.topmost && u.isVisible('minimap'));
await replay('000644_api_port_port');

// --- search
await replay('000723_api_get_member_slot_item');
await replay('000644_api_port_port');
await openTab('装備');
await u.sleep(600);
await management.evaluate(`((input) => { Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value').set.call(input, '１０cm 改'); input.dispatchEvent(new Event('input', { bubbles: true })); })(document.querySelector('.name-search'))`);
await u.sleep(300);
const found = await management.evaluate(`[...document.querySelectorAll('.equip-list-tab td.col-name')].map((cell) => cell.innerText.trim())`);
u.check('装備を名前で絞り込める', found.length > 0 && found.every((name) => name.includes('10cm') && name.includes('改')), found);

// --- UI size
await openTab('設定');
await management.evaluate(`((input) => { Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value').set.call(input, '100'); input.dispatchEvent(new Event('input', { bubbles: true })); })(document.querySelector('.options-slider'))`);
await u.sleep(500);
const zooms = (await Promise.all(views.map((page) => page.evaluate(`document.querySelector('.app,.improvement-window,.ships-window,.event-window')?.style.zoom ?? ''`)))).filter(Boolean);
u.check('UIサイズの変更が他の窓へすぐ反映', zooms.length === 4 && zooms.every((zoom) => zoom === '1'), zooms);
await management.evaluate(`document.querySelector('.options-reset-btn').click()`);
const tabs = await management.evaluate(`document.querySelector('.tab-bar').innerText.replace(/\\n/g, ' ')`);
u.check('Debugタブは初期状態で出ない', !tabs.includes('Debug'), tabs);
u.finish();
