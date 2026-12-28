// Shared by the checks in this folder. Run them from the repository root,
// after the server and the isolated build are up (see ../README.md).
import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';
import { appPage, attach, hostPage, sleep, targets } from '../lib.mjs';

export * from '../lib.mjs';

export const GAME = 'KanColle';
export const MANAGEMENT = 'KanColle Browser';
export const WINDOWS = {
  quests: 'KanColle Browser - 任務',
  kantai: 'KanColle Browser - 艦隊',
  ships: 'KanColle Browser - 艦娘',
  improvement: 'KanColle Browser - 改修',
  event: 'KanColle Browser - イベント',
};
export const OUT = path.resolve(process.env.UI_CHECK_OUT || '.offline-client/ui-check');

// Screens the application itself recorded while playing, 1200x720.
const SCREENS = process.env.UI_CHECK_SCREENS
  || path.join(process.env.LOCALAPPDATA, 'com.eo.kancolle-browser/local/action_logs/screenshots/known');
export const SCREEN = {
  homeport: '20261214_003300_375',
  fleet: '20261213_211247_313',
  map: '20261219_210847_084',
  formation: '20261214_003740_003',
  battle: '20261214_003835_270',
  resultFour: '20261213_212010_461',
  resultSix: '20261214_003928_324',
  advance: '20261214_003522_668',
};
export function screenFile(name) {
  const file = fs.readdirSync(SCREENS).find((entry) => entry.includes(name) && entry.endsWith('.png'));
  if (!file) throw new Error(`no recorded screen ${name}`);
  return path.join(SCREENS, file);
}

/**
 * The port of the isolated build itself. When the everyday application already
 * holds 19080 the build takes another one, and recordings sent to 19080 would
 * be counted as real play.
 */
async function isolatedProxyPort() {
  const page = await appPage('battle-info.html')
    .catch(() => { throw new Error('the isolated build is not running (see scripts/ui-check/README.md)'); });
  const port = await page.evaluate(`window.__TAURI_INTERNALS__.invoke('get_proxy_port')`);
  page.close();
  if (!port) throw new Error('the proxy of the isolated build is not ready');
  return port;
}
export const PROXY = await isolatedProxyPort();

export const windows = (...args) =>
  execFileSync('python', ['scripts/ui-check/windows.py', ...args.map(String)], { encoding: 'utf8' });
export const listWindows = () => JSON.parse(windows('list'));
export const windowOf = (title) => listWindows().find((window) => window.title === title);
export const isVisible = (title) => windowOf(title).visible;
/** Client area relative to the game window. */
export function placeOf(title) {
  const all = listWindows();
  const { client: game } = all.find((window) => window.title === GAME);
  return all.find((window) => window.title === title).client.map((value, index) => value - game[index % 2]);
}

export const shotOf = (title, name) => windows('shot', title, path.join(OUT, name));

/** The game with every overlay, each page captured with its real transparency. */
export async function shotOfGame(name) {
  const shown = new Set(listWindows().filter((window) => window.owned && window.visible).map((window) => window.title));
  const pages = [];
  for (const target of (await targets()).filter(({ type, url }) => type === 'page' && url.includes('.html'))) {
    const page = await attach(({ ws }) => ws === target.ws);
    const label = await page.evaluate('window.__TAURI_INTERNALS__.metadata.currentWindow.label');
    if (shown.has(label)) {
      await page.send('Emulation.setDefaultBackgroundColorOverride', { color: { r: 0, g: 0, b: 0, a: 0 } });
      const { data } = await page.send('Page.captureScreenshot', { format: 'png' });
      const file = path.join(OUT, `page-${label}.png`);
      fs.writeFileSync(file, Buffer.from(data, 'base64'));
      pages.push(`${label}=${file}`);
    }
    page.close();
  }
  windows('game', path.join(OUT, name), ...pages);
}

/** Reload the page under the bar, so a check starts without earlier state. */
export async function freshHost() {
  // A check that stopped halfway may have left the full-screen warning.
  const warning = await appPage('overlay.html');
  if (await warning.evaluate('innerWidth > 2 && !!document.querySelector("#taiha-dismiss")')) await warning.click('#taiha-dismiss');
  warning.close();
  const page = await hostPage();
  await page.evaluate('setTimeout(() => location.reload(), 50), 1');
  page.close();
  await sleep(1800);
  return hostPage();
}
/** The bar as the player reads it. */
export const bar = (host) => ({
  lit: () => host.evaluate(`[...document.querySelectorAll('[data-view][aria-pressed=true]')].map((e) => e.dataset.view).join()`),
  notices: () => host.evaluate(`document.getElementById('kc-notices').innerText.replace(/\\n/g, ' ')`),
  noticesAreCut: () => host.evaluate(`((box) => [...box.children].some((item) => {
    const inner = item.getBoundingClientRect(), outer = box.getBoundingClientRect();
    return inner.left < outer.left - 1 || inner.right > outer.right + 1;
  }))(document.getElementById('kc-notices'))`),
  setZoom: (zoom) => host.evaluate(`((select) => { select.value = '${zoom}'; select.dispatchEvent(new Event('change')); })(document.getElementById('kc-zoom'))`),
});

let count = 0;
let failed = 0;
export function check(name, ok, detail) {
  count += 1;
  if (!ok) failed += 1;
  const shown = detail === undefined ? '' : `  [${typeof detail === 'string' ? detail : JSON.stringify(detail)}]`;
  process.stdout.write(`${ok ? 'OK ' : 'NG '}${name}${shown}\n`);
}
export function finish() {
  process.stdout.write(`${count - failed}/${count} passed\n`);
  process.exit(failed ? 1 : 0);
}
