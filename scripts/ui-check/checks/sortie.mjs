// One recorded sortie, replayed with the screens the player had.
import * as u from './common.mjs';

const host = await u.freshHost();
const bar = u.bar(host);
const replay = (name) => u.replay(u.PROXY, name);
const screen = (name) => u.setScreen(u.screenFile(u.SCREEN[name]));
const battleInfo = async () => {
  const page = await u.appPage('battle-info.html');
  const text = await page.evaluate(`document.getElementById('taiha').innerText`);
  page.close();
  return text;
};
const reload = () => host.evaluate(`document.getElementById('kc-reload').innerText`);

u.windows('front', u.GAME);
await replay('000002_api_start2_getData');
await replay('000634');
await replay('000633_api_port');
await screen('homeport');
await u.sleep(1500);
u.check('母港では重ね表示が出ない', !u.isVisible('minimap') && !u.isVisible('battle-info'));

await replay('000636_api_req_map_start');
await screen('map');
await u.sleep(2500);
u.check('出撃でミニマップが (815,558) 260x156 に出る', u.isVisible('minimap') && String(u.placeOf('minimap')) === '815,586,1075,742', u.placeOf('minimap'));
await u.shotOfGame('s_map.png');
const map = u.windowOf('minimap').client;
const below = JSON.parse(u.windows('at', map[0] + 100, map[1] + 60)).title;
u.check('ミニマップの上のクリックはゲームに届く', below === u.GAME, below);
await screen('formation');
await u.sleep(500);
await u.shotOfGame('s_form.png');

await replay('000637_api_req_sortie_battle');
await screen('battle');
await u.sleep(1200);
u.check('戦闘で戦闘情報が (450,6) に出る', u.isVisible('battle-info') && String(u.placeOf('battle-info').slice(0, 2)) === '450,34', u.placeOf('battle-info'));
u.check('戦闘中はミニマップが敵艦隊のHPを避けて左へ寄る', u.placeOf('minimap')[0] === 610, u.placeOf('minimap'));
await u.shotOfGame('s_battle.png');

await replay('000638_api_req_sortie_battleresult');
await screen('resultSix');
await u.sleep(1300);
u.check('戦果画面ではミニマップが経験値の右へ戻る', u.placeOf('minimap')[0] === 815, u.placeOf('minimap'));
u.check('大破がいなければ大破の知らせは出ない', !(await bar.notices()).includes('大破') && await battleInfo() === '');
await u.shotOfGame('s_result.png');

await replay('000639');
await replay('000640_api_req_map_next');
await u.sleep(1200);
u.check('次のマスで戦闘情報が消え、ミニマップは同じ位置に残る', !u.isVisible('battle-info') && u.placeOf('minimap')[0] === 815);
await replay('000641_api_req_map_next');
await replay('000642_api_req_sortie_battle');
await u.sleep(1300);
u.check('戦闘中は結果を先に知らせない', !(await bar.notices()).includes('大破') && await battleInfo() === '');

await replay('000643_api_req_sortie_battleresult');
await screen('advance');
await u.sleep(1500);
const [notice, large] = [await bar.notices(), await battleInfo()];
u.check('進撃・撤退を選ぶ前に大破艦の名前がバーと画面上部に出る', notice.includes('大破') && large.includes('大破') && u.isVisible('battle-info'), { notice, large });
await u.shotOfGame('s_adv.png');

const loaded = () => host.evaluate('performance.timeOrigin');
const before = await loaded();
await host.click('#kc-reload');
await u.sleep(300);
u.check('出撃中のリロードは1回では実行しない', await loaded() === before, await reload());
await u.sleep(3200);
u.check('3秒たつとリロードの確認は解除される', await reload() === '↻');

await replay('000640_api_req_map_next');
await u.sleep(1300);
await u.shotOfGame('s_taiha.png');
const warning = await u.appPage('overlay.html');
const size = () => warning.evaluate('innerWidth + "x" + innerHeight');
u.check('そのまま進撃すると全画面の警告が出る', await size() === '1200x748', await size());
await warning.click('#taiha-dismiss');
await u.sleep(600);
u.check('確認を押すとゲームを操作でき、バーには大破が残る', await warning.evaluate('innerWidth + innerHeight') <= 2 && (await bar.notices()).includes('大破'), await bar.notices());

await replay('000644_api_port_port');
await screen('homeport');
await u.sleep(1300);
u.check('母港に戻ると重ね表示と大破の知らせが全部消える', !u.isVisible('minimap') && !u.isVisible('battle-info') && !(await bar.notices()).includes('大破') && await battleInfo() === '');

// The recorded formation is known now, so the same cell shows it at once.
const button = (zoom) => [894, 28 + 491, 894 + 154, 28 + 491 + 48].map((value) => value * zoom);
const onButton = (zoom) => u.placeOf('formation-hint').every((value, index) => Math.abs(value - button(zoom)[index]) <= 1.5);
await replay('000636_api_req_map_start');
await screen('formation');
await u.sleep(700);
u.check('前回の陣形（単横陣）のボタンを枠で囲む', u.isVisible('formation-hint') && onButton(1), u.placeOf('formation-hint'));
await bar.setZoom(0.67);
await u.sleep(700);
u.check('陣形の枠が倍率に追従する', onButton(0.67), u.placeOf('formation-hint'));
await bar.setZoom(1);
await replay('000641_api_req_map_next');
await u.sleep(500);
const left = u.isVisible('formation-hint');
await warning.click('#taiha-dismiss'); // the recorded fleet is still damaged
await replay('000636_api_req_map_start');
await replay('000644_api_port_port');
await u.sleep(500);
u.check('次のマス・母港では陣形の枠が残らない', !left && !u.isVisible('formation-hint'));
await screen('homeport');
await u.sleep(1200); // the bar learns about the end of the sortie once a second

await host.evaluate('setTimeout(() => document.getElementById("kc-reload").click(), 50), 1');
host.close();
await u.sleep(2000);
const again = await u.hostPage();
u.check('出撃していないときのリロードは1回で実行する', await again.evaluate('performance.timeOrigin') !== before);
u.finish();
