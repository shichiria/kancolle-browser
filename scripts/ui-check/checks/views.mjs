// Opening, closing and finding the windows from the bar.
import * as u from './common.mjs';

await u.setScreen(u.screenFile(u.SCREEN.homeport));
await u.replay(u.PROXY, '000964_api_port_port');
const host = await u.freshHost();
const bar = u.bar(host);
const press = async (view) => { await host.click(`[data-view=${view}]`); await u.sleep(500); };

for (const title of [...Object.values(u.WINDOWS), u.MANAGEMENT]) {
  if (u.isVisible(title)) u.windows('close', title);
}
await u.sleep(1300);

for (const [view, title] of Object.entries(u.WINDOWS)) {
  await press(view);
  const opened = u.isVisible(title);
  const lit = await bar.lit();
  await press(view);
  u.check(`${view}: 1回で開き、もう1回で閉じる`, opened && lit === view && !u.isVisible(title) && await bar.lit() === '', { opened, lit });
}
for (const view of ['homeport', 'battle', 'equips', 'options']) {
  await press(view);
  u.check(`${view}: 管理の該当タブが1回で開く`, u.isVisible(u.MANAGEMENT) && await bar.lit() === view, await bar.lit());
}
await press('options');
u.check('同じタブをもう一度押すと閉じる', !u.isVisible(u.MANAGEMENT));

const quests = u.WINDOWS.quests;
await press('quests');
u.windows('close', quests);
await u.sleep(1300);
u.check('×で閉じると点灯も消える', !u.isVisible(quests) && await bar.lit() === '', await bar.lit());

// Beside the game most of the window stays in view, so one press closes it.
const settle = async () => { u.windows('front', u.GAME); await u.sleep(2200); };
const game = u.windowOf(u.GAME).client;
await press('quests');
u.windows('move', quests, game[2] - 200, game[1]);
await settle();
await press('quests');
u.check('半分以上見えている窓は1回で閉じる', !u.isVisible(quests));

await press('quests');
u.windows('move', quests, game[0] + 100, game[1]);
await settle();
const window = u.windowOf(quests).client;
await press('quests');
await u.sleep(200);
const middle = [0, 1].map((axis) => Math.round((Math.max(game[axis], window[axis]) + Math.min(game[axis + 2], window[axis + 2])) / 2));
const top = JSON.parse(u.windows('at', ...middle)).title;
u.check('ゲームの後ろに隠れた窓は閉じずに前へ出る', u.isVisible(quests) && top === quests, top);

// Brought to the front by hand, then straight to the bar: closes at once.
// Moving the mouse from the window to the bar takes longer than this.
await settle();
u.windows('front', quests);
await u.sleep(350);
await press('quests');
u.check('手で前に出した直後の窓は1回で閉じる', !u.isVisible(quests));

await press('quests');
u.windows('minimize', quests);
await u.sleep(1200);
const lit = await bar.lit();
await press('quests');
u.check('最小化した窓は消灯し、1回で元に戻る', lit === '' && u.isVisible(quests) && !u.windowOf(quests).minimized, lit);
await press('quests');
u.finish();
