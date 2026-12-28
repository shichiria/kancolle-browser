// Helpers for driving an isolated debug build: DevTools access to its
// WebViews and replay of recorded API responses through its local proxy.
import http from 'node:http';
import fs from 'node:fs';
import path from 'node:path';

const SERVER = `http://127.0.0.1:${process.env.UI_CHECK_PORT || 19590}`;
const RAW_DIR = process.env.UI_CHECK_RAW_API
  || path.join(process.env.LOCALAPPDATA, 'com.eo.kancolle-browser', 'sync', 'raw_api');
const DATA_DIR = path.join(process.env.LOCALAPPDATA, process.env.UI_CHECK_IDENTIFIER || 'com.eo.kancolle-browser.uitest');

export const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

function debugPorts() {
  return [path.join(DATA_DIR, 'EBWebView'), path.join(DATA_DIR, 'local', 'game-webview', 'EBWebView')]
    .map((dir) => path.join(dir, 'DevToolsActivePort'))
    .filter((file) => fs.existsSync(file))
    .map((file) => fs.readFileSync(file, 'utf8').split('\n')[0]);
}

/** Every page the application shows, as { url, title, ws }. */
export async function targets() {
  const lists = await Promise.all(debugPorts().map((port) =>
    fetch(`http://127.0.0.1:${port}/json`).then((res) => res.json()).catch(() => [])));
  return lists.flat().map(({ url, title, type, webSocketDebuggerUrl }) => ({ url, title, type, ws: webSocketDebuggerUrl }));
}

export async function attach(match) {
  const target = (await targets()).find(match);
  if (!target) throw new Error('page not found');
  const socket = new WebSocket(target.ws);
  await new Promise((resolve, reject) => { socket.onopen = resolve; socket.onerror = reject; });
  let nextId = 0;
  const waiting = new Map();
  let onPaused = () => {};
  let intercepting = false;
  socket.onmessage = (event) => {
    const message = JSON.parse(event.data);
    if (message.method === 'Fetch.requestPaused') return void onPaused(message.params);
    const done = waiting.get(message.id);
    if (done) { waiting.delete(message.id); done(message); }
  };
  const send = (method, params = {}) => new Promise((resolve, reject) => {
    const id = ++nextId;
    waiting.set(id, (message) => message.error ? reject(new Error(message.error.message)) : resolve(message.result));
    socket.send(JSON.stringify({ id, method, params }));
  });
  const evaluate = async (expression) => {
    const { result, exceptionDetails } = await send('Runtime.evaluate', { expression, awaitPromise: true, returnByValue: true });
    if (exceptionDetails) throw new Error(exceptionDetails.exception?.description ?? exceptionDetails.text);
    return result.value;
  };
  return {
    send,
    evaluate,
    /** Answer one application command from the check instead of the application. */
    async answer(command, value) {
      onPaused = ({ requestId, request }) => request.method === 'OPTIONS' ? send('Fetch.continueRequest', { requestId }) : send('Fetch.fulfillRequest', {
        requestId,
        responseCode: 200,
        responseHeaders: Object.entries({
          'Content-Type': 'application/json',
          'Tauri-Response': 'ok',
          'Access-Control-Allow-Origin': '*',
          'Access-Control-Expose-Headers': 'Tauri-Response',
        }).map(([name, content]) => ({ name, value: content })),
        body: Buffer.from(JSON.stringify(value)).toString('base64'),
      });
      if (intercepting) return;
      intercepting = true;
      await send('Fetch.enable', { patterns: [{ urlPattern: `*ipc.localhost/${command}*` }] });
    },
    /** Click like a mouse at the centre of an element. */
    async click(selector) {
      const [x, y] = await evaluate(`(() => { const r = document.querySelector(${JSON.stringify(selector)}).getBoundingClientRect(); return [r.x + r.width / 2, r.y + r.height / 2]; })()`);
      for (const type of ['mousePressed', 'mouseReleased']) {
        await send('Input.dispatchMouseEvent', { type, x, y, button: 'left', clickCount: 1 });
      }
    },
    close: () => socket.close(),
  };
}

export const hostPage = () => attach((target) => target.url === `${SERVER}/`);
export const appPage = (part) => attach((target) => target.url.includes(part));

export const setScreen = (file) => fetch(`${SERVER}/set-screen`, { method: 'POST', body: file });
export const clicks = () => fetch(`${SERVER}/clicks`).then((res) => res.json());

function throughProxy(proxyPort, target, requestBody, headers) {
  return new Promise((resolve, reject) => {
    const req = http.request({
      host: '127.0.0.1', port: proxyPort, method: 'POST', path: target,
      headers: { Host: new URL(target).host, 'Content-Type': 'application/x-www-form-urlencoded', ...headers },
    }, (res) => { res.resume(); res.on('end', resolve); });
    req.on('error', reject);
    req.end(requestBody);
  });
}

/** Replay one recorded API exchange, found by its sequence number or name. */
export async function replay(proxyPort, name) {
  const file = fs.readdirSync(RAW_DIR).find((entry) => entry.includes(name));
  if (!file) throw new Error(`no recording for ${name}`);
  const { endpoint, request_body: requestBody } = JSON.parse(fs.readFileSync(path.join(RAW_DIR, file), 'utf8'));
  await throughProxy(proxyPort, `${SERVER}${endpoint}?file=${encodeURIComponent(file)}`, requestBody);
  return endpoint;
}

/** Send a response made up by the check. Small bodies only. */
export const respond = (proxyPort, endpoint, response, requestBody = '') =>
  throughProxy(proxyPort, `${SERVER}${endpoint}`, requestBody, {
    'X-UI-Check-Body': Buffer.from(JSON.stringify(response)).toString('base64'),
  });
