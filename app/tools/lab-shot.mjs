// Снимок страницы витрины в безголовом Chrome/Edge через CDP (для отчётов «до/после», без видеокарты — SwiftShader).
//   node tools/lab-shot.mjs <url> <out.png|jpg> [ширина=1260] [высота=760] [ожидание мс=9000] [js — выражение, после
//   которого снимать: ждём, пока вернёт true, до 60 с]
// Последней строкой печатает JSON из window.__shot (если страница его выставила) — так проверки витрины отдают числа.
// Окружение: SHOT_DPR — масштаб экрана (1,5 = «150 %»), SHOT_INIT — JS до загрузки страницы (например, состояние мока в
// localStorage), SHOT_CLICK — CSS-селекторы через «;», по которым щёлкнуть по очереди после загрузки (по 2,5 с на каждый).
import { spawn } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';

const [url, out, W = '1260', H = '760', waitMs = '9000', ready = ''] = process.argv.slice(2);
if (!url || !out) throw new Error('node tools/lab-shot.mjs <url> <out> [w] [h] [ms] [js]');
const BROWSERS = ['C:/Program Files/Google/Chrome/Application/chrome.exe', 'C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe'];
const exe = BROWSERS.find((p) => fs.existsSync(p));
if (!exe) throw new Error('нет Chrome/Edge');
const port = 9341;
const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'vorda-shot-'));
const proc = spawn(exe, ['--headless=new', `--remote-debugging-port=${port}`, `--user-data-dir=${dir}`, `--window-size=${W},${H}`, '--enable-unsafe-swiftshader', '--use-angle=swiftshader', '--hide-scrollbars', 'about:blank'], { stdio: 'ignore' });
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

async function target() {
  for (let i = 0; i < 150; i++) {
    try {
      const list = await (await fetch(`http://127.0.0.1:${port}/json/list`)).json();
      const page = list.find((t) => t.type === 'page');
      if (page) return page.webSocketDebuggerUrl;
    } catch {
      /* ещё стартует */
    }
    await sleep(200);
  }
  throw new Error('браузер не ответил');
}
function client(u) {
  const ws = new WebSocket(u);
  let id = 0;
  const wait = new Map();
  ws.onmessage = (e) => {
    const m = JSON.parse(e.data);
    if (m.id && wait.has(m.id)) (m.error ? wait.get(m.id)[1](new Error(m.error.message)) : wait.get(m.id)[0](m.result)), wait.delete(m.id);
  };
  const send = (method, params = {}) => new Promise((ok, no) => (wait.set(++id, [ok, no]), ws.send(JSON.stringify({ id, method, params }))));
  return new Promise((ok) => (ws.onopen = () => ok({ send, close: () => ws.close() })));
}
const evalJs = async (c, expr) => (await c.send('Runtime.evaluate', { expression: expr, returnByValue: true, awaitPromise: true })).result.value;

try {
  const c = await client(await target());
  await c.send('Emulation.setDeviceMetricsOverride', { width: +W, height: +H, deviceScaleFactor: +(process.env.SHOT_DPR || 1), mobile: false });
  await c.send('Page.enable');
  if (process.env.SHOT_INIT) await c.send('Page.addScriptToEvaluateOnNewDocument', { source: process.env.SHOT_INIT });
  await c.send('Page.navigate', { url });
  await sleep(+waitMs);
  for (const sel of (process.env.SHOT_CLICK || '').split(';').filter(Boolean)) {
    await evalJs(c, `document.querySelector(${JSON.stringify(sel)})?.click()`);
    await sleep(2500);
  }
  if (ready) {
    for (let i = 0; i < 120 && !(await evalJs(c, ready)); i++) await sleep(500);
    await sleep(3000); // готово — ещё кадры WebGL и подгрузка текстур
  }
  const jpg = /\.jpe?g$/i.test(out);
  const shot = await c.send('Page.captureScreenshot', { format: jpg ? 'jpeg' : 'png', quality: jpg ? 86 : undefined });
  fs.writeFileSync(out, Buffer.from(shot.data, 'base64'));
  const data = await evalJs(c, 'JSON.stringify(window.__shot ?? null)');
  c.close();
  console.log(data);
} finally {
  // профиль Chrome удаляется только после выхода браузера (иначе файлы заняты и папки копятся в %TEMP%)
  const gone = new Promise((ok) => proc.once('exit', ok));
  proc.kill();
  await Promise.race([gone, sleep(8000)]);
  for (let i = 0; i < 10; i++) {
    try {
      fs.rmSync(dir, { recursive: true, force: true });
      break;
    } catch {
      await sleep(500);
    }
  }
}
