// Уровень, звание и мастерство по сборкам — формулы старого профиля (profile.mjs, mastery.mjs), чистые функции.
import type { Achievement, PlaytimeEntry } from '../bridge';

export const XP_PER_LEVEL = 300;
export const ACH_XP = 60;
const RANKS: [number, string][] = [[1, 'Новичок'], [5, 'Искатель'], [10, 'Строитель'], [20, 'Мастер'], [35, 'Легенда']];

/** Мастерство в сборке по часам: 5 ч — значок, 15 — рамка, 30 — фон, 50 — «Легенда». */
export const MASTERY: { hours: number; id: 'badge' | 'frame' | 'background' | 'legend'; title: string }[] = [
  { hours: 5, id: 'badge', title: 'Значок' },
  { hours: 15, id: 'frame', title: 'Рамка' },
  { hours: 30, id: 'background', title: 'Фон' },
  { hours: 50, id: 'legend', title: 'Легенда' },
];
export function mastery(seconds: number) {
  const h = seconds / 3600;
  const got = MASTERY.filter((m) => h >= m.hours);
  const next = MASTERY.find((m) => h < m.hours) ?? null;
  return { tier: got.at(-1) ?? null, next, toNext: next ? next.hours - h : 0, progress: next ? h / next.hours : 1 };
}

export function xpOf(achievements: Achievement[], playtime: PlaytimeEntry[], bestStreak: number): number {
  const ach = achievements.filter((a) => a.done).length * ACH_XP;
  const hours = playtime.reduce((s, p) => s + p.seconds, 0) / 3600;
  const rewards = playtime.reduce((s, p) => s + MASTERY.filter((m) => p.seconds / 3600 >= m.hours).length, 0);
  return Math.round(ach + rewards * 150 + Math.min(hours, 2000) * 10 + bestStreak * 5);
}

export function levelOf(xp: number) {
  const level = Math.floor(xp / XP_PER_LEVEL) + 1;
  const into = xp % XP_PER_LEVEL;
  const rank = [...RANKS].reverse().find(([min]) => level >= min)![1];
  return { level, rank, into, need: XP_PER_LEVEL, progress: into / XP_PER_LEVEL };
}

/** Награды «Костра» по рекорду — те же ступени, что в Мастерской. */
export const STREAK_STEPS = [15, 50, 100, 200, 365, 700];

export function hoursText(seconds: number): string {
  const h = Math.floor(seconds / 3600);
  const m = Math.round((seconds % 3600) / 60);
  return h ? `${h} ч${m ? ` ${m} мин` : ''}` : `${m} мин`;
}

export function agoText(t: number | null, now = Date.now()): string {
  if (!t) return 'давно';
  const d = Math.floor((now - t) / 86_400_000);
  if (d <= 0) {
    const h = Math.floor((now - t) / 3_600_000);
    return h <= 0 ? 'только что' : `${h} ч назад`;
  }
  if (d === 1) return 'вчера';
  if (d < 30) return `${d} дн. назад`;
  return new Date(t).toLocaleDateString('ru-RU', { day: 'numeric', month: 'short' });
}

/** «с апреля 2026» — месяц в родительном падеже. */
export function sinceText(t: number | null): string {
  if (!t) return '';
  return new Date(t).toLocaleDateString('ru-RU', { day: 'numeric', month: 'long', year: 'numeric' }).replace(/^\d+\s/, '').replace(/\s?г\.$/, '');
}
