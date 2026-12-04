// «Задания» 2.0 (quests-v2): чистая логика экрана — без Svelte, чтобы проверять тестами.
import type { DuoContract, PassTier, PassTrack, PassView, TrialSplit } from '../bridge';

const DAY = 864e5;

/** 24:31,7 — минуты:секунды,десятые; от часа — 1:02:03,4. */
export function fmtTime(ms: number | null | undefined): string {
  if (ms == null || !Number.isFinite(ms) || ms < 0) return '—';
  const d = Math.floor(ms / 100) % 10, s = Math.floor(ms / 1000) % 60, m = Math.floor(ms / 60000) % 60, h = Math.floor(ms / 3600000);
  const ss = String(s).padStart(2, '0');
  return h ? `${h}:${String(m).padStart(2, '0')}:${ss},${d}` : `${m}:${ss},${d}`;
}
/** Разница со знаком: «+0,9 с», «−1:12,0». */
export function fmtDelta(ms: number): string {
  const sign = ms > 0 ? '+' : ms < 0 ? '−' : '±';
  const a = Math.abs(ms);
  return a < 60000 ? `${sign}${(a / 1000).toFixed(1).replace('.', ',')} с` : `${sign}${fmtTime(a)}`;
}

/** До момента `end`: дни, часы, минуты, секунды (не меньше нуля). */
export function countdown(end: string | number, now = Date.now()) {
  const left = Math.max(0, (typeof end === 'number' ? end : Date.parse(end)) - now);
  return { d: Math.floor(left / DAY), h: Math.floor(left / 3600000) % 24, m: Math.floor(left / 60000) % 60, s: Math.floor(left / 1000) % 60, left };
}

export type CardState = 'claimed' | 'ready' | 'waiting' | 'locked';
/**
 * Состояние награды на тропе. «waiting» — ветка VORDA+ на пройденном уровне у игрока без оплаченной подписки:
 * награда видна и копится, заберёт после оформления (правила выдачи — на сайте).
 */
export function cardState(p: Pick<PassView, 'level' | 'plusPaid' | 'state' | 'claimed'>, t: Pick<PassTier, 'level'>, track: PassTrack): CardState {
  if (p.claimed.includes(`${track}:${t.level}`)) return 'claimed';
  const open = p.state === 'live' || p.state === 'claim';
  if (t.level > p.level || !open) return 'locked';
  if (track === 'plus' && !p.plusPaid) return 'waiting';
  return 'ready';
}

/** Прогноз по темпу последних 7 дней: когда будет 30-й уровень и какой уровень к концу сезона. */
export function forecast(p: Pick<PassView, 'xp' | 'level' | 'levels' | 'xpPerLevel' | 'season'> & { weekXp?: number }, now = Date.now()) {
  const perDay = Math.max(0, (p.weekXp ?? 0) / 7);
  const end = Date.parse(p.season.end);
  const daysToEnd = Math.max(0, (end - now) / DAY);
  const max = p.levels * p.xpPerLevel;
  const left = Math.max(0, max - p.xp);
  const levelAtEnd = Math.min(p.levels, Math.floor((p.xp + perDay * daysToEnd) / p.xpPerLevel));
  if (left === 0) return { perDay, daysToEnd, levelAtEnd: p.levels, reach: now, onTrack: true, spare: daysToEnd };
  if (perDay <= 0) return { perDay, daysToEnd, levelAtEnd, reach: null as number | null, onTrack: false, spare: 0 };
  const reach = now + (left / perDay) * DAY;
  return { perDay, daysToEnd, levelAtEnd, reach, onTrack: reach <= end, spare: Math.max(0, (end - reach) / DAY) };
}

/** Опыт до следующего уровня и доля текущего. */
export function levelProgress(p: Pick<PassView, 'xp' | 'level' | 'levels' | 'xpPerLevel'>) {
  if (p.level >= p.levels) return { inLevel: p.xpPerLevel, toNext: 0, pct: 100 };
  const inLevel = p.xp - p.level * p.xpPerLevel;
  return { inLevel, toNext: p.xpPerLevel - inLevel, pct: Math.max(0, Math.min(100, (inLevel / p.xpPerLevel) * 100)) };
}

/** Доля контракта на двоих 0…1: у общего (минуты) — от цели, иначе половина — вклад каждого. */
export function contractShare(c: DuoContract): number {
  if (c.done) return 1;
  const g = Math.max(1, c.goal);
  if (c.shared) return Math.min(1, (c.me ?? 0) / g);
  return (Math.min(1, (c.me ?? 0) / g) + Math.min(1, (c.partner ?? 0) / g)) / 2;
}
/** Общая полоска «Вдвоём», %: среднее по контрактам. */
export function duoPct(cs: DuoContract[]): number {
  if (!cs.length) return 0;
  return Math.round((cs.reduce((s, c) => s + contractShare(c), 0) / cs.length) * 100);
}
/** Что мешает контракту прямо сейчас — короткая подсказка рядом с ним. */
export function contractNote(c: DuoContract, mate: string): string {
  if (c.done) return 'Готово';
  const me = c.me ?? 0, they = c.partner ?? 0;
  if (c.shared) return `вместе: ${me} из ${c.goal} ${c.unit}`;
  if (me >= c.goal && they < c.goal) return `Ждём ${mate}`;
  if (they >= c.goal && me < c.goal) return `${mate} сделал(а) свою часть`;
  if (c.id === 'boss' && me > 0 && they > 0) return 'Нужно победить в одно время';
  if (c.id === 'dance' && me > 0 && they > 0) return 'Станцуйте рядом одновременно';
  return '';
}

/** Отрезки против лидера: у каждого отрезка — моё время, лидера и разница (по отрезкам, которые есть у обоих). */
export function splitRows(segments: { id: string; title: string }[], mine: TrialSplit[] | null | undefined, leader: TrialSplit[] | null | undefined) {
  const at = (list: TrialSplit[] | null | undefined, id: string) => list?.find((s) => s.id === id)?.ms ?? null;
  return segments.map((g) => {
    const m = at(mine, g.id), l = at(leader, g.id);
    return { id: g.id, title: g.title, mine: m, leader: l, delta: m != null && l != null ? m - l : null };
  });
}
/** Где больше всего теряю: отрезок, на котором разница с лидером выросла сильнее всего. */
export function worstSegment(rows: ReturnType<typeof splitRows>) {
  let prev = 0, worst: { title: string; lost: number; mine: number; leader: number } | null = null, pm = 0, pl = 0;
  for (const r of rows) {
    if (r.delta == null || r.mine == null || r.leader == null) continue;
    const lost = r.delta - prev;
    if (!worst || lost > worst.lost) worst = { title: r.title, lost, mine: r.mine - pm, leader: r.leader - pl };
    prev = r.delta;
    pm = r.mine;
    pl = r.leader;
  }
  return worst && worst.lost > 0 ? worst : null;
}

/** Голова скина по игровому нику (mc-heads разрешён в CSP лаунчера). */
export const skinOf = (mcName: string | null | undefined) => (mcName && /^[A-Za-z0-9_]{3,16}$/.test(mcName) ? `https://mc-heads.net/skin/${mcName}` : null);
