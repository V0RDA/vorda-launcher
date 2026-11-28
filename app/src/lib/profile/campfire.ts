// «Костёр» — серия дней игры (сайт lib/streak.mjs). Правила, как на сервере:
// день считается по Москве; засчитывается после 15 минут игры; пропущенный день сжигает полено вместо серии
// (поленьев до 3, друзья подкидывают по одному в день); без поленьев серия гаснет, рекорд остаётся.
// Чистые функции — campfire.test.ts.
import type { StreakInfo } from '../bridge';

const DAY = 86_400_000;
const MSK = 3 * 3_600_000;
export const MAX_LOGS = 3;
export const PLAY_MINUTES = 15;

export const mskDay = (ms: number) => new Date(ms + MSK).toISOString().slice(0, 10);
export const dayGap = (from: string, to: string) => Math.round((Date.parse(to + 'T00:00:00Z') - Date.parse(from + 'T00:00:00Z')) / DAY);
const shift = (day: string, n: number) => new Date(Date.parse(day + 'T00:00:00Z') + n * DAY).toISOString().slice(0, 10);

/** lit — сегодня засчитано; waiting — вчера играл, сегодня ещё нет; smolder — были пропуски, их закроют поленья;
    out — серия погасла (рекорд остался); new — костёр ещё не разжигали. */
export type FireState = 'lit' | 'waiting' | 'smolder' | 'out' | 'new';
export type DayMark = 'lit' | 'today' | 'burn' | 'none';

export interface Fire {
  state: FireState;
  /** дней пропущено с последней игры (не считая сегодня) */
  missed: number;
  /** сколько поленьев сгорит при следующей игре */
  burn: number;
  /** часов до конца суток по Москве */
  hoursLeft: number;
  week: { day: string; label: string; mark: DayMark }[];
}

const WD = ['Вс', 'Пн', 'Вт', 'Ср', 'Чт', 'Пт', 'Сб'];

export function fireOf(s: StreakInfo, now = Date.now()): Fire {
  const today = mskDay(now);
  const missed = s.lastDay ? Math.max(0, dayGap(s.lastDay, today) - 1) : 0;
  let state: FireState;
  if (s.today && s.days > 0) state = 'lit';
  else if (s.days > 0 && missed === 0) state = 'waiting';
  else if (s.days > 0 && missed <= s.logs) state = 'smolder';
  else state = s.best > 0 ? 'out' : 'new';
  const burn = state === 'smolder' ? missed : 0;
  const msLeft = DAY - ((now + MSK) % DAY);
  const week = Array.from({ length: 7 }, (_, k) => {
    const day = shift(today, k - 6);
    let mark: DayMark = 'none';
    if (day === today) mark = s.today ? 'lit' : 'today';
    else if (s.lastDay && state !== 'out' && state !== 'new') {
      if (day <= s.lastDay && dayGap(day, s.lastDay) < s.days) mark = 'lit';
      else if (day > s.lastDay) mark = 'burn';
    }
    return { day, label: WD[new Date(day + 'T12:00:00Z').getUTCDay()], mark };
  });
  return { state, missed, burn, hoursLeft: Math.ceil(msLeft / 3_600_000), week };
}

export interface Reward {
  days: number;
  kind: string;
  id: string;
  title: string;
  text: string;
}
/** Следующая награда по рекорду и прогресс к ней (от предыдущей ступени). */
export function ladder(best: number, rewards: Reward[]) {
  const list = [...rewards].sort((a, b) => a.days - b.days);
  const next = list.find((r) => best < r.days) ?? null;
  const prev = [...list].reverse().find((r) => best >= r.days) ?? null;
  const from = prev?.days ?? 0;
  return { next, prev, got: list.filter((r) => best >= r.days).length, left: next ? next.days - best : 0, progress: next ? (best - from) / (next.days - from) : 1 };
}

export const FIRE_TEXT: Record<FireState, { title: string; text: (f: Fire, s: StreakInfo) => string }> = {
  lit: { title: 'Горит', text: () => 'Сегодня засчитано. Завтра — ещё 15 минут в любой сборке, и серия растёт.' },
  waiting: { title: 'Ждёт тебя сегодня', text: (f) => `Сыграй ${PLAY_MINUTES} минут в любой сборке — до полуночи по Москве ${f.hoursLeft} ч.` },
  smolder: { title: 'Тлеет', text: (f, s) => `Пропущено дней: ${f.missed}. Зайди сегодня — сгорит ${f.burn} из ${s.logs} полен, серия сохранится.` },
  out: { title: 'Погас', text: (_, s) => `Рекорд — ${s.best}. Сыграй ${PLAY_MINUTES} минут, чтобы разжечь заново: награды за рекорд остаются твоими.` },
  new: { title: 'Ещё не разожжён', text: () => `Сыграй ${PLAY_MINUTES} минут в любой сборке — и костёр загорится. Каждый день подряд — +1.` },
};
