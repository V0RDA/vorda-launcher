// Ответ сайта GET /api/challenges (site/lib/challenges.mjs list) → доска испытаний лаунчера (types.ts ChallengesBoard).
// Баг 28.11 «+[object Object]»: сайт отдаёт `rewardThisWeek` как запись о выплате `{status, vords}` (или null — ещё не
// получал), `best` — числом (мс или очки), `caps` — `{cap, paid, left}`; мост передавал это как есть, а интерфейс ждёт
// число «сколько ещё дадут на этой неделе», `best: {timeMs}` и `caps: {weekly, left}`. Мок отдавал уже готовый формат —
// поэтому в превью всё было верно. Принимаем оба формата: старый мок и сайт.
import type { ChallengeItem, ChallengesBoard } from './types';

type Raw = Record<string, unknown>;
const num = (x: unknown): number | null => (typeof x === 'number' && Number.isFinite(x) ? x : typeof x === 'string' && x.trim() && Number.isFinite(Number(x)) ? Number(x) : null);
const str = (x: unknown, fallback = ''): string => (typeof x === 'string' ? x : fallback);

/** Результат: число мс/очков от сайта или объект `{timeMs|score}` от мока. */
function result(x: unknown, rank: string): ChallengeItem['best'] {
  if (x && typeof x === 'object') {
    const o = x as Raw;
    const timeMs = num(o.timeMs), score = num(o.score);
    return timeMs != null ? { timeMs } : score != null ? { score } : null;
  }
  const n = num(x);
  if (n == null) return null;
  return rank === 'score' ? { score: n } : { timeMs: n };
}

export function challengeItem(raw: unknown): ChallengeItem | null {
  if (!raw || typeof raw !== 'object') return null;
  const c = raw as Raw;
  const id = str(c.id);
  if (!id) return null;
  const rank = str(c.rank, 'time');
  const reward = Math.max(0, Math.round(num(c.reward) ?? 0));
  // сайт: объект выплаты (paid/review) — награда уже получена → 0; null — получит полную. Мок: уже число.
  const w = c.rewardThisWeek;
  const rewardThisWeek = typeof w === 'number' || typeof w === 'string' ? Math.max(0, Math.round(num(w) ?? reward)) : w && typeof w === 'object' ? 0 : reward;
  const rec = c.record && typeof c.record === 'object' ? (c.record as Raw) : null;
  const record = rec ? { ...result(rec, rank), ...(typeof rec.nickname === 'string' ? { nickname: rec.nickname } : {}) } : null;
  return {
    id,
    kind: str(c.kind),
    title: str(c.title, 'Испытание'),
    text: str(c.text),
    rank,
    limitMinutes: Math.max(1, Math.round(num(c.limitMinutes) ?? 10)),
    players: Math.max(1, Math.round(num(c.players) ?? 1)),
    reward,
    rewardThisWeek,
    best: result(c.best, rank),
    record,
  };
}

export function challengeBoard(data: unknown): ChallengesBoard {
  const d = (data && typeof data === 'object' ? data : {}) as Raw;
  const items = Array.isArray(d.items) ? d.items.map(challengeItem).filter((x): x is ChallengeItem => !!x) : [];
  const caps = d.caps && typeof d.caps === 'object' ? (d.caps as Raw) : null;
  const weekly = caps ? num(caps.weekly) ?? num(caps.cap) : null;
  const left = caps ? num(caps.left) : null;
  return {
    enabled: !!d.enabled,
    server: typeof d.server === 'string' ? d.server : null,
    week: String(d.week ?? ''),
    items,
    caps: weekly != null && left != null ? { weekly, left } : null,
  };
}
