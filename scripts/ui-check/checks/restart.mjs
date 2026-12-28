// Windows return to where they were. Run with `before`, start the build again,
// then run with `after`.
import * as u from './common.mjs';

const PLACES = { [u.WINDOWS.quests]: [1000, 120], [u.GAME]: [90, 70] };
const { quests, ships } = u.WINDOWS;
if (process.argv[2] === 'before') {
  const host = await u.freshHost();
  const lit = await u.bar(host).lit();
  for (const view of ['quests', 'battle']) {
    if (!lit.includes(view)) { await host.click(`[data-view=${view}]`); await u.sleep(500); }
  }
  for (const [title, place] of Object.entries(PLACES)) u.windows('move', title, ...place);
  await u.sleep(200);
  u.windows('close', u.GAME);
  process.exit(0);
}
const at = (title) => u.windowOf(title).rect.slice(0, 2);
u.check('再起動でゲームの位置が戻る', String(at(u.GAME)) === String(PLACES[u.GAME]), at(u.GAME));
u.check('開いていた窓だけが同じ位置で開く', u.isVisible(quests) && String(at(quests)) === String(PLACES[quests]) && u.isVisible(u.MANAGEMENT) && !u.isVisible(ships), at(quests));
const [, , right, bottom] = u.windowOf(quests).client;
const [left, top] = u.windowOf(quests).client;
u.check('窓の大きさも戻る', String([right - left, bottom - top]) === '800,800', [right - left, bottom - top]);
const lit = await u.bar(await u.freshHost()).lit();
u.check('管理のタブも前回のまま', lit.includes('battle'), lit);
u.finish();
