// Stand-in for the DMM page, used to check the application's own UI without
// contacting DMM or the game server. Usage: see README.md in this folder.
import http from 'node:http';
import fs from 'node:fs';
import path from 'node:path';

const PORT = Number(process.env.UI_CHECK_PORT || 19590);
const RAW_DIR = process.env.UI_CHECK_RAW_API
  || path.join(process.env.LOCALAPPDATA, 'com.eo.kancolle-browser', 'sync', 'raw_api');
let screen = null;
let clicks = [];

const HOST_PAGE = `<!DOCTYPE html><meta charset="utf-8"><title>UI check</title>
<body><iframe id="game_frame" src="/screen" width="1200" height="720" frameborder="0"></iframe></body>`;
const SCREEN_PAGE = `<!DOCTYPE html><meta charset="utf-8">
<style>html,body{margin:0;overflow:hidden;background:#123}img{display:block;width:1200px;height:720px}</style>
<img id="screen"><script>
let shown = '';
setInterval(async () => {
  const { version } = await (await fetch('/screen-version')).json();
  if (version !== shown) { shown = version; document.getElementById('screen').src = '/screen-image?' + version; }
}, 150);
addEventListener('pointerdown', (e) => fetch('/clicked', { method: 'POST', body: JSON.stringify([e.clientX, e.clientY]) }));
</script>`;

const body = async (req) => {
  const chunks = [];
  for await (const chunk of req) chunks.push(chunk);
  return Buffer.concat(chunks).toString('utf8');
};
const send = (res, type, content, status = 200) => {
  res.writeHead(status, { 'Content-Type': type, 'Cache-Control': 'no-store' });
  res.end(content);
};
const json = (res, value) => send(res, 'application/json', JSON.stringify(value));

http.createServer(async (req, res) => {
  const url = new URL(req.url, `http://127.0.0.1:${PORT}`);
  if (url.pathname === '/') return send(res, 'text/html; charset=utf-8', HOST_PAGE);
  if (url.pathname === '/screen') return send(res, 'text/html; charset=utf-8', SCREEN_PAGE);
  if (url.pathname === '/screen-version') return json(res, { version: screen ?? '' });
  if (url.pathname === '/screen-image' && screen) return send(res, 'image/png', fs.readFileSync(screen));
  if (url.pathname === '/set-screen') { screen = await body(req); return json(res, { screen }); }
  if (url.pathname === '/clicked') { clicks = [...clicks, JSON.parse(await body(req))]; return json(res, {}); }
  if (url.pathname === '/clicks') { const seen = clicks; clicks = []; return json(res, seen); }
  if (url.pathname.startsWith('/kcsapi/')) {
    // The driver names the recorded response, or sends one of its own.
    const name = path.basename(url.searchParams.get('file') ?? '');
    const override = req.headers['x-ui-check-body'];
    const content = override
      ? Buffer.from(override, 'base64').toString('utf8')
      : JSON.stringify(JSON.parse(fs.readFileSync(path.join(RAW_DIR, name), 'utf8')).response_body);
    return send(res, 'text/plain', `svdata=${content}`);
  }
  return send(res, 'text/plain', 'not found', 404);
}).listen(PORT, '127.0.0.1', () => process.stdout.write(`UI check server on ${PORT}\n`));
