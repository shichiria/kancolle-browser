// Pictures of every view, for looking at them. Nothing is checked here.
import * as u from './common.mjs';

const host = await u.freshHost();
u.windows('front', u.GAME);
const recordings = [
  '000002_api_start2_getData', '000964_api_port_port', '000723_api_get_member_slot_item',
  '000740', '000741', '000742', '000745_api_get_member_mapinfo',
];
for (const name of recordings) await u.replay(u.PROXY, name);
await u.setScreen(u.screenFile(u.SCREEN.homeport));
if (!u.isVisible(u.WINDOWS.quests)) await host.click('[data-view=quests]');
await host.click('[data-view=homeport]');
u.windows('front', u.GAME);
await u.sleep(1500);
await u.shotOfGame('v_home.png');
await host.click('#kc-display');
await u.sleep(300);
await u.shotOfGame('v_switches.png');
await host.click('#kc-display');

const views = { ...u.WINDOWS, ...Object.fromEntries(['homeport', 'battle', 'equips', 'overlay', 'options'].map((tab) => [tab, u.MANAGEMENT])) };
const toggle = (view) => host.evaluate(`window.__TAURI_INTERNALS__.invoke('toggle_view', { view: '${view}' })`);
for (const [view, title] of Object.entries(views)) {
  if (title !== u.MANAGEMENT && u.isVisible(title)) await toggle(view);
  await toggle(view);
  await u.sleep(1000);
  if (!u.isVisible(title)) { await toggle(view); await u.sleep(1000); }
  u.shotOf(title, `v_${view}.png`);
  if (title !== u.MANAGEMENT) await toggle(view);
}
await toggle('options');
process.exit(0);
