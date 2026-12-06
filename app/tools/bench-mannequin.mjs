// Замер манекена Мастерской в безголовом Chrome/Edge через CDP (cosmetics-hd, WebGL2): страница витрины
// cos-lab.html?row=bench (полный образ + танец), CSS-манекен и WebGL2-манекен. Нужен запущенный dev-сервер (порт 1420).
//   node tools/bench-mannequin.mjs [css|gl ...]  → таблица в консоль и JSON в stdout-последней строке
// Метрики CDP Performance за 5 с: доля времени главного потока (TaskDuration), скрипт, стили, раскладка; кадры rAF
// и DOM-узлы — со страницы (window.__bench). Без видеокарты Chrome рисует WebGL программно (SwiftShader) — худший случай.
import { spawn } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';

const BROWSERS = ['C:/Program Files/Google/Chrome/Application/chrome.exe', 'C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe'];
const exe = BROWSERS.find((p) => fs.existsSync(p));
if (!exe) throw new Error('нет Chrome/Edge');
// аргументы: движок или движок:сцена (full | skinplus | minis), например css:skinplus gl:skinplus
const engines = process.argv.slice(2).length ? process.argv.slice(2) : ['css', 'gl'];
const port = 9333;
const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'vorda-bench-'));
const proc = spawn(exe, ['--headless=new', `--remote-debugging-port=${port}`, `--user-data-dir=${dir}`, '--window-size=900,760', '--enable-unsafe-swiftshader', '--use-angle=swiftshader', 'about:blank'], { stdio: 'ignore' });
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

async function target() {
  for (let i = 0; i < 150; i++) { // до 30 с: на загруженной машине Chrome поднимается долго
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

function client(url) {
  const ws = new WebSocket(url);
  let id = 0;
  const wait = new Map();
  ws.onmessage = (e) => {
    const m = JSON.parse(e.data);
    if (m.id && wait.has(m.id)) (m.error ? wait.get(m.id)[1](new Error(m.error.message)) : wait.get(m.id)[0](m.result)), wait.delete(m.id);
  };
  const send = (method, params = {}) => new Promise((ok, no) => (wait.set(++id, [ok, no]), ws.send(JSON.stringify({ id, method, params }))));
  return new Promise((ok) => (ws.onopen = () => ok({ send, close: () => ws.close() })));
}

const metrics = async (c) => Object.fromEntries((await c.send('Performance.getMetrics')).metrics.map((m) => [m.name, m.value]));
const out = {};
try {
  const c = await client(await target());
  await c.send('Performance.enable', { timeDomain: 'timeTicks' });
  for (const engine of engines) {
    const [eng, scene = 'full'] = engine.split(':');
    await c.send('Page.navigate', { url: `http://127.0.0.1:1420/cos-lab.html?row=bench&engine=${eng}&scene=${scene}` });
    await sleep(6000); // загрузка моделей и клипов, разгон
    const a = await metrics(c);
    await sleep(5000);
    const b = await metrics(c);
    let page = null;
    for (let i = 0; i < 20 && !page; i++) {
      page = (await c.send('Runtime.evaluate', { expression: 'JSON.stringify(window.__bench ?? null)', returnByValue: true })).result.value;
      page = page && JSON.parse(page);
      if (!page) await sleep(500);
    }
    const dt = b.Timestamp - a.Timestamp;
    out[engine] = {
      busyPct: +((100 * (b.TaskDuration - a.TaskDuration)) / dt).toFixed(1),
      scriptPct: +((100 * (b.ScriptDuration - a.ScriptDuration)) / dt).toFixed(1),
      stylePct: +((100 * (b.RecalcStyleDuration - a.RecalcStyleDuration)) / dt).toFixed(1),
      layoutPct: +((100 * (b.LayoutDuration - a.LayoutDuration)) / dt).toFixed(1),
      heapMB: +(b.JSHeapUsedSize / 1048576).toFixed(1),
      nodes: b.Nodes,
      ...(page ? { frames: page.frames, meanMs: page.meanMs, p95Ms: page.p95Ms, maxMs: page.maxMs, dom: page.dom, transformed: page.transformed } : {}),
    };
    console.log(engine, out[engine]);
  }
  c.close();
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
console.log(JSON.stringify(out));
