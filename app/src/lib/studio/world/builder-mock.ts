// Мок API ИИ-строителя для браузерного превью (в установщик не входит — vite.config.ts, stubMocks).
// localStorage['vorda.mock.builder']: '' — VORDA+ есть (10 в день); 'noplus' — без подписки (5 в день); 'limit' — свои
// на сегодня кончились; 'budget' — общий бюджет на сегодня кончился; 'off'; 'login'; 'none' — сервера нет.
// Сцена идёт ~15 с по стадиям; описание со словом «ошибка» — сцена падает, «запрет» — 422.
import type { BuilderStatus, Scene, Stage } from './builder';

type Reply = { status: number; data: unknown };

const STAGES: [Stage, number, string][] = [
  ['queued', 0, 'В очереди: 1-я'],
  ['plan', 6, 'Продумываю сцену: рельеф, постройку, свет'],
  ['build', 16, 'Строю мельницу и поле'],
  ['render', 30, 'Круг 1 из 3: снимаю сцену с четырёх сторон'],
  ['critic', 42, 'Круг 1 из 3: смотрю на сцену с четырёх сторон'],
  ['render', 55, 'Круг 2 из 3: правлю крылья и туман'],
  ['critic', 68, 'Круг 2 из 3: оценка 7,5 — почти готово'],
  ['export', 84, 'Собираю файл'],
  ['check', 93, 'Проверяю файл'],
];
const STEP_MS = 1600;

export function mockTransport() {
  const mode = () => globalThis.localStorage?.getItem('vorda.mock.builder') ?? '';
  let used = { day: 2 };
  let scenes: (Scene & { t0: number })[] = [];
  const day = () => new Date(Date.now() + 86_400_000).toISOString().slice(0, 10) + 'T21:00:00.000Z';

  function view(s: Scene & { t0: number }): Scene {
    const { t0, ...base } = s;
    if (base.status === 'canceled' || base.status === 'failed') return base;
    const i = Math.floor((Date.now() - t0) / STEP_MS);
    if (base.prompt.includes('ошибка') && i >= 4) {
      return { ...base, status: 'failed', stage: 'render', progress: 30, text: 'Сцена не получилась', error: { code: 'render_failed', text: 'Рендер сцены не удался. Лимит не потрачен — попробуй ещё раз.' }, refunded: true };
    }
    if (i >= STAGES.length) {
      return {
        ...base,
        status: 'done',
        stage: 'done',
        round: 2,
        progress: 100,
        text: 'Готово: оценка 8 из 10',
        score: 8,
        title: 'Мельница в тумане',
        preview: { url: '/studio/world/preset-mill.jpg', width: 960, height: 540 },
        file: { url: '', name: 'Мельница в тумане.nbt', bytes: 0, sha256: '', size: [192, 62, 192], blocks: 438_528, needsMods: ['tall-crops'], quality: { floating: 0, holes: 0, entrances: 3, unreachable: 0, dark: 0, chestsBlocked: 0, rooms: 4, furnished: 4 }, expiresAt: new Date(Date.now() + 3_600_000).toISOString() },
      };
    }
    const [stage, progress, text] = STAGES[i];
    return { ...base, status: i === 0 ? 'queued' : 'running', stage, progress, text, position: i === 0 ? 1 : null, round: i < 5 ? 1 : 2, score: i >= 6 ? 7.5 : i >= 4 ? 6 : null };
  }
  const active = () => scenes.map(view).find((s) => s.status === 'queued' || s.status === 'running') ?? null;

  function status(): BuilderStatus {
    const m = mode();
    const plus = m !== 'noplus';
    const limit = m === 'limit';
    const max = plus ? 10 : 5;
    const reason = limit ? 'limit_day' : m === 'budget' ? 'budget_day' : m === 'off' ? 'off' : null;
    return {
      enabled: true,
      plus,
      allowed: reason === null,
      reason,
      limits: { day: { used: limit ? max : used.day, limit: max, resetsAt: day() }, plusDay: 10 },
      service: { state: m === 'off' ? 'off' : 'ok', queue: 0, text: m === 'off' ? 'Строитель выключен на обслуживание до 22:00.' : null },
      prompt: { min: 8, max: 400 },
      active: active(),
    };
  }

  async function file(): Promise<Reply> {
    const buf = new Uint8Array(await (await fetch('/studio/world/preset-mill.nbt')).arrayBuffer());
    const sha = [...new Uint8Array(await crypto.subtle.digest('SHA-256', buf))].map((b) => b.toString(16).padStart(2, '0')).join('');
    let bin = '';
    for (let i = 0; i < buf.length; i += 0x8000) bin += String.fromCharCode(...buf.subarray(i, i + 0x8000));
    return { status: 200, data: { name: 'Мельница в тумане.nbt', bytes: buf.length, sha256: sha, data: btoa(bin) } };
  }

  return async <T>(method: string, route: string, body?: object): Promise<{ status: number; data: T }> => {
    await new Promise((r) => setTimeout(r, 250));
    const m = mode();
    const out = (status: number, data: unknown) => ({ status, data: data as T });
    if (m === 'none') throw new Error('error sending request');
    if (m === 'login') return out(401, { error: 'Нужен вход' });
    if (route === 'builder/status') return out(200, status());
    if (route === 'builder/scenes' && method === 'GET') return out(200, { items: scenes.map(view) });
    if (route === 'builder/scenes' && method === 'POST') {
      const st = status();
      const prompt = String((body as { prompt?: string })?.prompt ?? '').trim();
      if (st.active) return out(409, { error: 'Одна сцена за раз — дождись этой.', code: 'already_running', scene: st.active });
      if (prompt.length < 8) return out(422, { error: 'Опиши сцену подробнее — хотя бы пару слов о месте и настроении.', code: 'prompt_short' });
      if (prompt.includes('запрет')) return out(422, { error: 'Такую сцену строитель не сделает. Опиши другое место.', code: 'prompt_blocked' });
      const pal = (body as { palette?: { blocks?: unknown[] } })?.palette;
      if (pal && (!Array.isArray(pal.blocks) || pal.blocks.length > 200)) return out(422, { error: 'Палитра сборки не подошла.', code: 'palette_invalid' });
      if (!st.allowed) return out(429, { error: 'Сцены на сегодня закончились.', code: 'limit_day', resetsAt: st.limits.day.resetsAt });
      used = { day: used.day + 1 };
      const s = { id: `mock${scenes.length + 1}`, status: 'queued' as const, stage: 'queued' as const, round: 0, rounds: 3, progress: 0, text: '', position: 1, prompt, title: null, score: null, createdAt: new Date().toISOString(), preview: null, file: null, error: null, refunded: false, t0: Date.now() };
      scenes = [s, ...scenes];
      return out(202, { scene: view(s) });
    }
    const id = route.match(/^builder\/scenes\/([^/]+)/)?.[1];
    const s = scenes.find((x) => x.id === id);
    if (!s) return out(404, { error: 'Сцена не найдена.', code: 'not_found' });
    if (route.endsWith('/file')) return view(s).status === 'done' ? (file() as Promise<{ status: number; data: T }>) : out(409, { error: 'Сцена ещё не готова.', code: 'not_ready' });
    if (method === 'DELETE') {
      const v = view(s);
      const refunded = v.status === 'queued';
      if (refunded) used = { day: used.day - 1 };
      Object.assign(s, { ...v, status: 'canceled', text: 'Отменено', refunded });
      return out(200, { scene: view(s) });
    }
    return out(200, { scene: view(s) });
  };
}
