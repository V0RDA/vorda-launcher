// Студия: quests — ИИ-агент квестов. Скелет главы — из черновика по рецептам (studio_quests_draft): предметы только
// из этой сборки. Сайт (lib/ai-quests.mjs на сайте) пишет план и русские тексты по ключам квестов; здесь — сборка глав:
// оформление строк пресетами стиля, награды и раскладка по нормам корпуса ~100 книг (docs/studio-quests-ai-corpus.md).
// Лимит — на сайте: всем 5 запросов в сутки, с VORDA+ 10.
import { isTauri } from '$lib/bridge';
import { BOOK_TEXT_THEMES, STYLE_PRESETS, type Style, type TextCaps, writeLine } from './text';
import type { Chapter, Quest, Reward, Task } from './types';

/* ---------------------------------------------------------------------------------------------- договор */
export type LineStyle = 'plain' | 'tip' | 'lore' | 'important' | 'danger';
export interface AiLine { s: LineStyle; t: string }
/** after — порядок для квеста без связей в скелете (план модели; сайт уже отбросил петли) */
export interface AiQuest { k: number; keep: boolean; optional: boolean; milestone: boolean; after?: number | null; title: string; subtitle: string; desc: AiLine[] }
export interface AiChapter { key: string; title: string; subtitle: string; intro: { title: string; subtitle?: string; desc: AiLine[] } | null; quests: AiQuest[] }
export interface AiLimits { day: { used: number; limit: number; left: number; resetsAt: string }; plusDay: number; device: { used: number; limit: number } | null }
export interface AiStatus { enabled: boolean; plus: boolean; allowed: boolean; reason: string | null; text: string | null; limits: AiLimits; availableAt?: string; voices: { id: string; name: string }[] }
export interface AiResult { book: { title: string; story: string }; chapters: AiChapter[]; voice: string; limits: AiLimits }
export interface SkelQuest { k: number; item: string; name: string; depth: number; deps: number[]; uses: string[] }
export interface Skeleton { key: string; mod: string; name: string; quests: SkelQuest[] }
export interface AiRequest { prompt: string; voice: string; pack: { name: string; mc: string; loader: string; mods: string[] }; chapters: Skeleton[] }

export const VOICES = [
  { id: 'adventure', name: 'Приключение', hint: 'у главы есть цель и маленькая история' },
  { id: 'guide', name: 'Справочник', hint: 'что это, из чего, где пригодится' },
  { id: 'tale', name: 'Сказка', hint: 'старый мастер рассказывает ученику' },
  { id: 'brief', name: 'Коротко', hint: 'одна строка по делу' },
];
/** Пределы сайта (AI_QUESTS): глав и квестов в одном запросе */
export const AI_SIZES = { chapters: 4, questsPerChapter: 40, quests: 120, prompt: 600 };

/* -------------------------------------------------------------------------------- нормы корпуса */
/**
 * Нормы из корпуса книг FTB Quests (docs/studio-quests-ai-corpus.md): медианы по книгам. Награды — опыт растёт со
 * ступенью, ключевым квестам — предмет-заготовка следующего шага; шаг сетки и форма ключевых — как в сборках.
 */
export const NORMS = {
  /** шаг по связи: медиана расстояния между квестом и его предшественником — 2 клетки (корпус, 81 книга) */
  step: 2,
  /** между рядами одной ступени */
  row: 1.5,
  /** квестов в колонне не больше: дальше — соседняя подколонна */
  rows: 5,
  /** опыт за квест: медиана в книгах с опытом — 50 (четверти 15–100), к глубоким ступеням растёт до ×1,5–2 */
  xp: { base: 25, perDepth: 7.5, max: 150, generous: 2 },
  /** предмет в награду: медиана — 1–2 штуки; ключевому — больше */
  gift: { modest: 2, generous: 4 },
  /** ключевой квест: шестиугольник — самая частая особая форма (9 % квестов), размер 1,5 */
  milestone: { size: 1.5, shape: 'hexagon' },
};

/* ------------------------------------------------------------------------------------------ скелет */
const ITEM = /^[a-z0-9_.-]{1,64}:[a-z0-9_./-]{1,96}$/;
/** Черновик главы по рецептам → скелет для сайта: ключ — номер квеста, ступень — длиннейший путь от сырья. */
export function skeletonOf(draft: Chapter, mod: string, name: string, names: Record<string, string> = {}): Skeleton {
  const qs = draft.quests.filter((q) => q.tasks[0]?.item && ITEM.test(q.tasks[0].item.id)).slice(0, AI_SIZES.questsPerChapter);
  const idx = new Map(qs.map((q, i) => [q.id, i]));
  const depth = new Map<string, number>();
  const d = (q: Quest, seen = new Set<string>()): number => {
    if (depth.has(q.id)) return depth.get(q.id)!;
    if (seen.has(q.id)) return 0;
    seen.add(q.id);
    const v = Math.max(0, ...q.deps.map((x) => qs.find((p) => p.id === x)).filter((p): p is Quest => !!p).map((p) => d(p, seen) + 1));
    depth.set(q.id, v);
    return v;
  };
  const users = new Map<string, string[]>();
  for (const q of qs) for (const x of q.deps) users.set(x, [...(users.get(x) ?? []), q.id]);
  const nameOf = (q: Quest) => names[q.tasks[0].item!.id] || q.title || q.tasks[0].item!.id.split(':')[1].replace(/_/g, ' ');
  return {
    key: mod,
    mod,
    name,
    quests: qs.map((q, k) => ({
      k,
      item: q.tasks[0].item!.id,
      name: nameOf(q).slice(0, 60),
      depth: d(q),
      deps: q.deps.map((x) => idx.get(x)).filter((x): x is number => x !== undefined),
      uses: (users.get(q.id) ?? []).slice(0, 4).map((u) => nameOf(qs[idx.get(u)!])),
    })),
  };
}

/* --------------------------------------------------------------------------------------- сборка */
const PRESET: Record<LineStyle, Style | null> = {
  plain: null,
  tip: STYLE_PRESETS.find((p) => p.id === 'tip')!.style,
  lore: STYLE_PRESETS.find((p) => p.id === 'lore')!.style,
  important: STYLE_PRESETS.find((p) => p.id === 'important')!.style,
  danger: STYLE_PRESETS.find((p) => p.id === 'danger')!.style,
};
const line = (l: AiLine, caps: TextCaps) => writeLine([{ ...(PRESET[l.s] ?? {}), text: l.t }], caps);
const styled = (t: string, st: Style | undefined, caps: TextCaps) => (t ? writeLine([{ ...(st ?? {}), text: t }], caps) : '');

export interface ApplyOptions {
  caps: TextCaps;
  /** 0 — без наград, 1 — скромные, 2 — щедрые */
  rewards: 0 | 1 | 2;
  /** тема текста книги (BOOK_TEXT_THEMES) — цвет названий и подзаголовков; '' — без цвета */
  theme: string;
  /** уникальная приставка временных id (несколько запросов подряд) */
  tag: string;
}

/** Опыт за квест по ступени (нормы корпуса); ключевому — вдвое, побочному — половина. */
export function xpFor(depth: number, o: { milestone?: boolean; optional?: boolean; level: 1 | 2 }): number {
  const x = NORMS.xp;
  let v = (x.base + x.perDepth * depth) * (o.level === 2 ? x.generous : 1);
  if (o.milestone) v *= 2;
  if (o.optional) v /= 2;
  return Math.min(x.max * (o.level === 2 ? x.generous : 1), Math.max(5, Math.round(v / 5) * 5));
}

/**
 * Скелет + ответ сайта → глава модели Студии (временные id `new:…`). Выброшенный квест не рвёт ветку: его
 * зависимые получают его предшественников. Вводный квест-галочка встаёт перед корнями. Предметы — только из скелета.
 */
export function applyAi(draft: Chapter, sk: Skeleton, ai: AiChapter, o: ApplyOptions): Chapter {
  const theme = BOOK_TEXT_THEMES.find((t) => t.id === o.theme);
  const byK = new Map(ai.quests.map((q) => [q.k, q]));
  const orig = new Map(draft.quests.map((q) => [q.tasks[0]?.item?.id ?? '', q]));
  const qid = (k: number) => `new:ai:${o.tag}:${sk.key}:${k}`;
  // кто остаётся и связи сквозь выброшенных
  const keep = new Set(sk.quests.filter((q) => byK.get(q.k)?.keep !== false).map((q) => q.k));
  const depsOf = (k: number, seen = new Set<number>()): number[] => {
    const out: number[] = [];
    const a = byK.get(k)?.after;
    const own = !sk.quests[k].deps.length && typeof a === 'number' && a >= 0 && a < sk.quests.length && a !== k ? [a] : [];
    for (const d of [...sk.quests[k].deps, ...own]) {
      if (seen.has(d)) continue;
      seen.add(d);
      if (keep.has(d)) out.push(d);
      else out.push(...depsOf(d, seen));
    }
    return [...new Set(out)];
  };
  // раскладка: колонка — уровень среди оставшихся, в колонке по среднему y предшественников
  const level = new Map<number, number>();
  const lv = (k: number): number => level.get(k) ?? (level.set(k, Math.max(0, ...depsOf(k).map((d) => lv(d) + 1))), level.get(k)!);
  const kept = sk.quests.filter((q) => keep.has(q.k));
  const cols = new Map<number, number[]>();
  for (const q of kept) cols.set(lv(q.k), [...(cols.get(lv(q.k)) ?? []), q.k]);
  const pos = new Map<number, [number, number]>();
  const intro = ai.intro && ai.intro.title ? ai.intro : null;
  const x0 = intro ? NORMS.step : 0;
  // колонна ставится у своих предшественников (упаковка по y без наложений); высокая колонна (веер из одного
  // предмета) режется на подколонны по rows квестов — связи остаются короткими, как в книгах корпуса
  let x = x0;
  for (const [, ks] of [...cols.entries()].sort((a, b) => a[0] - b[0])) {
    const want = (k: number) => { const ds = depsOf(k).map((d) => pos.get(d)?.[1] ?? 0); return ds.length ? ds.reduce((a, b) => a + b, 0) / ds.length : 0; };
    ks.sort((a, b) => want(a) - want(b) || a - b);
    const parts = Math.ceil(ks.length / NORMS.rows);
    for (let j = 0; j < parts; j++) {
      const part = ks.filter((_, i) => i % parts === j);
      const ys = pack1d(part.map(want), NORMS.row);
      part.forEach((k, i) => pos.set(k, [x + j * NORMS.row, ys[i]]));
    }
    x += NORMS.step + (parts - 1) * NORMS.row;
  }
  const quests: Quest[] = [];
  // вводный ведёт к корням, только если их мало: веер из десятка связей от одной галочки в книгах не встречается
  const introLinks = !!intro && kept.filter((q) => !depsOf(q.k).length).length <= 3;
  if (intro) {
    const top = Math.min(0, ...[...pos.values()].map((p) => p[1]));
    quests.push(blank({
      id: `new:ai:${o.tag}:${sk.key}:intro`, x: 0, y: introLinks ? 0 : top, size: 1.25, shape: 'rsquare',
      title: styled(intro.title, theme?.title, o.caps), subtitle: styled(intro.subtitle ?? '', theme?.subtitle, o.caps),
      description: intro.desc.map((l) => line(l, o.caps)),
      tasks: [{ id: `new:ai:${o.tag}:${sk.key}:intro:t`, type: 'checkmark', item: null, count: 1, target: '', title: '' }],
    }));
  }
  for (const s of kept) {
    const a = byK.get(s.k);
    const src = orig.get(s.item);
    const [x, y] = pos.get(s.k)!;
    const deps = depsOf(s.k).map(qid);
    if (introLinks && !deps.length) deps.push(`new:ai:${o.tag}:${sk.key}:intro`);
    const ms = !!a?.milestone, opt = !!a?.optional && !ms;
    const task: Task = { ...(src?.tasks[0] ?? { type: 'item', count: 1, target: '', title: '' }), id: qid(s.k) + ':t', item: { id: s.item, count: 1 } } as Task;
    const rewards: Reward[] = [];
    if (o.rewards > 0) {
      rewards.push({ id: qid(s.k) + ':xp', type: 'xp', item: null, count: xpFor(s.depth, { milestone: ms, optional: opt, level: o.rewards as 1 | 2 }), command: '', table: '', title: '' });
      // предмет — заготовка следующего шага (предшественник, в сборке он точно есть): ключевым всегда, при «щедрых» — всем
      const gift = ms || o.rewards === 2 ? sk.quests[s.deps[0]]?.item : undefined;
      if (gift) rewards.push({ id: qid(s.k) + ':gift', type: 'item', item: { id: gift, count: 1 }, count: ms ? NORMS.gift.generous : NORMS.gift.modest, command: '', table: '', title: '' });
    }
    quests.push(blank({
      id: qid(s.k), x, y,
      size: ms ? NORMS.milestone.size : 1,
      shape: ms ? NORMS.milestone.shape : '',
      title: styled(a?.title || '', theme?.title, o.caps),
      subtitle: styled(a?.subtitle ?? '', theme?.subtitle, o.caps),
      description: (a?.desc ?? []).map((l) => line(l, o.caps)),
      deps, optional: opt, tasks: [task], rewards,
    }));
  }
  const icon = kept.find((q) => byK.get(q.k)?.milestone)?.item ?? draft.icon?.id ?? kept[0]?.item;
  return {
    ...draft,
    id: `new:ai:${o.tag}:${sk.key}`,
    filename: '',
    title: styled(ai.title || sk.name, theme?.chapter, o.caps),
    subtitle: ai.subtitle ? [ai.subtitle] : [],
    icon: icon ? { id: icon, count: 1 } : null,
    quests,
  };
}

/** Точки как можно ближе к желаемым y, по возрастанию, не ближе gap друг к другу (сдвиг всей группы — к среднему). */
export function pack1d(want: number[], gap: number): number[] {
  const ys: number[] = [];
  for (const [i, w] of want.entries()) ys.push(i ? Math.max(w, ys[i - 1] + gap) : w);
  const shift = want.reduce((a, w, i) => a + w - ys[i], 0) / Math.max(1, want.length);
  return ys.map((y) => Math.round((y + shift) * 4) / 4);
}

function blank(p: Partial<Quest> & { id: string; x: number; y: number }): Quest {
  return { size: 1, shape: '', title: '', subtitle: '', description: [], deps: [], icon: null, optional: false, hideLines: false, tasks: [], rewards: [], ...p };
}

/* ------------------------------------------------------------------------------------------ сайт */
export class AiError extends Error {
  code: string;
  status: number;
  limits: AiLimits | null;
  constructor(message: string, code: string, status: number, limits: AiLimits | null = null) {
    super(message);
    this.code = code;
    this.status = status;
    this.limits = limits;
  }
}
type Reply<T> = { status: number; data: T };
type Transport = <T>(method: 'GET' | 'POST', route: string, body?: object) => Promise<Reply<T>>;
const tauriTransport: Transport = async (method, route, body) => {
  const { invoke } = await import('@tauri-apps/api/core');
  return invoke('vorda_api', { method, route, body });
};
const FALLBACK: Record<number, string> = {
  401: 'Войди в аккаунт VORDA — тогда агент квестов заработает.',
  413: 'Слишком большой запрос — возьми меньше глав.',
  503: 'Агент квестов сейчас недоступен. Попробуй позже.',
};
export function makeAi(send: Transport) {
  async function call<T>(method: 'GET' | 'POST', route: string, body?: object): Promise<T> {
    let r: Reply<T & { error?: string; code?: string; limits?: AiLimits }>;
    try {
      r = await send(method, route, body);
    } catch (e) {
      const t = e instanceof Error ? e.message : String(e);
      throw new AiError(/timed? ?out|время ожидания/i.test(t) ? 'Сайт не дождался ответа ИИ. Запрос не потрачен — попробуй ещё раз.' : 'Нет связи с сайтом VORDA.', 'network', 0);
    }
    if (r.status >= 200 && r.status < 300) return r.data;
    const d = (r.data ?? {}) as { error?: string; code?: string; limits?: AiLimits };
    throw new AiError(d.error || FALLBACK[r.status] || 'Сайт ответил ошибкой. Попробуй ещё раз.', d.code || String(r.status), r.status, d.limits ?? null);
  }
  return {
    /** null — агента нет (сайт без него или нет сети); 'login' — нужен вход */
    async status(): Promise<AiStatus | 'login' | null> {
      try {
        const s = await call<AiStatus>('GET', 'ai-quests/status');
        return s && typeof s.allowed === 'boolean' ? s : null;
      } catch (e) {
        return e instanceof AiError && e.status === 401 ? 'login' : null;
      }
    },
    generate: (req: AiRequest) => call<AiResult>('POST', 'ai-quests/generate', req),
  };
}
export type Ai = ReturnType<typeof makeAi>;

/** Мок для браузерного превью: те же правила, тексты из имён предметов, 5 запросов «в сутки». */
export function mockTransport(): Transport {
  let used = 0;
  const limits = () => ({ day: { used, limit: 5, left: 5 - used, resetsAt: new Date(Date.now() + 864e5).toISOString() }, plusDay: 10, device: null });
  return async <T>(_method: 'GET' | 'POST', route: string, body?: object): Promise<Reply<T>> => {
    if (route === 'ai-quests/status') return { status: 200, data: { enabled: true, plus: false, allowed: used < 5, reason: used < 5 ? null : 'limit_day', text: used < 5 ? null : 'На сегодня запросы кончились (5 в сутки, с VORDA+ — 10).', limits: limits(), voices: VOICES } as T };
    if (used >= 5) return { status: 429, data: { error: 'На сегодня запросы кончились (5 в сутки, с VORDA+ — 10). Новые — после полуночи по Москве.', code: 'limit_day', limits: limits() } as T };
    await new Promise((r) => setTimeout(r, 900));
    used++;
    const req = body as AiRequest;
    const chapters: AiChapter[] = req.chapters.map((c) => ({
      key: c.key,
      title: c.name,
      subtitle: `Всё о моде «${c.name}» по шагам`,
      intro: { title: `Знакомство: ${c.name}`, desc: [{ s: 'lore', t: 'С чего начать и к чему придёшь.' }] },
      quests: c.quests.map((q, i) => ({
        k: q.k, keep: true, optional: i > 3 && i % 5 === 0, milestone: q.uses.length >= 2,
        title: q.depth === 0 ? `Начало: ${q.name}` : q.name, subtitle: i % 3 === 0 ? `Шаг ${q.depth + 1}` : '',
        desc: [{ s: 'plain', t: q.uses.length ? `Пригодится для: ${q.uses.join(', ')}.` : `Вершина ветки — ${q.name}.` }, ...(i % 4 === 1 ? [{ s: 'tip' as const, t: 'Сделай пару про запас.' }] : [])],
      })),
    }));
    return { status: 200, data: { book: { title: 'Дорога мастера', story: 'От первых заготовок до машин.' }, chapters, voice: req.voice, limits: limits() } as T };
  };
}

let mockAi: Ai | null = null;
export const ai: Ai = isTauri ? makeAi(tauriTransport) : new Proxy({} as Ai, { get: (_t, k: keyof Ai) => (...a: unknown[]) => ((mockAi ??= makeAi(mockTransport()))[k] as (...x: unknown[]) => unknown)(...a) });

/** «осталось сегодня N» и мягкая строка про VORDA+ для тех, у кого её нет */
export function leftText(s: { plus: boolean; limits: AiLimits }): { left: string; plus: string | null } {
  const n = Math.max(0, s.limits.day.left);
  return { left: `осталось сегодня: ${n} из ${s.limits.day.limit}`, plus: s.plus || s.limits.plusDay <= s.limits.day.limit ? null : `с VORDA+ — ${s.limits.plusDay} в день` };
}
