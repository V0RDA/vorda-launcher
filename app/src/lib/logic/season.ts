// Сезонная тема (docs/ideas/winter-2026.md): зима с 1 декабря по 15 января включительно.
// Чистые функции — проверяются в season.test.ts.

export type SeasonMode = 'auto' | 'on' | 'off';

export interface WinterInfo {
  /** Какой по счёту день сезона, с 1 */
  day: number;
  /** Сколько дней в сезоне (1 дек – 15 янв = 46) */
  total: number;
  /** Сколько дней осталось после сегодняшнего */
  left: number;
  /** Год, на который приходится Новый год сезона */
  newYear: number;
}

const DAY = 86_400_000;
const utcDay = (y: number, m: number, d: number) => Date.UTC(y, m, d) / DAY;

/** Где сейчас сезон по местной дате. null — не зима. */
export function winterInfo(now: Date): WinterInfo | null {
  const y = now.getFullYear();
  const m = now.getMonth();
  const today = utcDay(y, m, now.getDate());
  // декабрь — сезон этого года; январь до 15-го — сезон прошлого
  const startYear = m === 11 ? y : m === 0 && now.getDate() <= 15 ? y - 1 : null;
  if (startYear === null) return null;
  const start = utcDay(startYear, 11, 1);
  const end = utcDay(startYear + 1, 0, 15);
  return { day: today - start + 1, total: end - start + 1, left: end - today, newYear: startYear + 1 };
}

/** Включена ли зимняя тема: «Авто» — по датам, «Всегда» — круглый год (предпросмотр), «Выкл» — никогда. */
export function winterOn(mode: SeasonMode | undefined, now: Date): boolean {
  if (mode === 'off') return false;
  if (mode === 'on') return true;
  return winterInfo(now) !== null;
}

/** До следующей полуночи — когда перепроверить сезон в открытом лаунчере. */
export function msToMidnight(now: Date): number {
  const next = new Date(now.getFullYear(), now.getMonth(), now.getDate() + 1);
  return Math.max(1000, next.getTime() - now.getTime());
}
