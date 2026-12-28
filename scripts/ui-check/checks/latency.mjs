// How long a press on the bar takes until the window has reacted.
import * as u from './common.mjs';

const host = await u.freshHost();
const times = await host.evaluate(`(async () => {
  const invoke = (command, args) => window.__TAURI_INTERNALS__.invoke(command, args);
  const times = [];
  const measure = async (command, args) => {
    const start = performance.now();
    await invoke(command, args);
    times.push([command, performance.now() - start]);
  };
  const end = performance.now() + 25000;
  while (performance.now() < end) {
    for (const view of ['quests', 'kantai', 'ships']) {
      for (let round = 0; round < 2; round += 1) {
        await measure('toggle_view', { view });
        await measure('get_control_bar_state');
        await new Promise((resolve) => setTimeout(resolve, 120));
      }
    }
  }
  return times;
})()`);
const summary = ['toggle_view', 'get_control_bar_state'].map((command) => {
  const sorted = times.filter(([name]) => name === command).map(([, ms]) => ms).sort((a, b) => a - b);
  const at = (share) => Math.round(sorted[Math.min(sorted.length - 1, Math.floor(sorted.length * share))]);
  return { command, count: sorted.length, median: at(0.5), p95: at(0.95), max: at(1) };
});
u.check('窓の開閉が95%の場合に100ミリ秒以内で終わる', summary.every(({ p95 }) => p95 <= 100), summary);
u.finish();
