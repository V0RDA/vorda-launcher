// «Приведи друга» и программа авторов (07.12): тексты и расчёты для панели «Подарок» (shell/ReferralGift.svelte).
// Правила считает сайт (site/lib/referrals.mjs, site/lib/creators.mjs); здесь — только как показать.
import type { CreatorTerms, CreatorVideo, ReferralFriend, ReferralProgress } from '../bridge/shop';

export const PLATFORM_NAME: Record<string, string> = { youtube: 'YouTube', tiktok: 'TikTok', vk: 'VK Видео', twitch: 'Twitch' };

/** 112 → «1 ч 52 мин», 40 → «40 мин», 180 → «3 ч» */
export function hm(minutes: number): string {
  const m = Math.max(0, Math.floor(minutes));
  const h = Math.floor(m / 60);
  const r = m % 60;
  if (!h) return `${r} мин`;
  return r ? `${h} ч ${r} мин` : `${h} ч`;
}

/** 3120 → «3 120 ₽» (неразрывный пробел, как в остальном лаунчере) */
export const rubles = (n: number) => `${Math.floor(n).toLocaleString('ru-RU').replace(/\s/g, ' ')} ₽`;

/** Доля пути к засчитыванию: часы и разные дни вместе; 100 — только когда выполнено и то и другое. */
export function progressPct(p: Pick<ReferralProgress, 'minutes' | 'needMinutes' | 'days' | 'needDays'>): number {
  const time = p.needMinutes > 0 ? Math.min(1, p.minutes / p.needMinutes) : 1;
  const days = p.needDays > 0 ? Math.min(1, p.days / p.needDays) : 1;
  const pct = Math.round(Math.min(time, (time + days) / 2) * 100);
  return time >= 1 && days >= 1 ? 100 : Math.min(99, pct);
}

const dayWord = (n: number) => (n % 10 === 1 && n % 100 !== 11 ? 'день' : [2, 3, 4].includes(n % 10) && ![12, 13, 14].includes(n % 100) ? 'дня' : 'дней');

export type Tone = 'ok' | 'wait' | 'warn' | 'off';
/** Строка друга в списке: что с ним и сколько осталось. */
export function friendState(f: ReferralFriend): { label: string; detail: string; tone: Tone; pct: number } {
  if (f.status === 'qualified' || f.status === 'counted') return { label: 'Засчитан', detail: 'Награда у вас обоих', tone: 'ok', pct: 100 };
  if (f.status === 'review') return { label: 'На проверке', detail: f.review ?? 'Команда VORDA посмотрит вручную', tone: 'warn', pct: progressPct(f) };
  if (f.status === 'expired') return { label: 'Не успел', detail: `Не наиграл ${hm(f.needMinutes)} за срок`, tone: 'off', pct: progressPct(f) };
  const left: string[] = [];
  if (f.minutes < f.needMinutes) left.push(`ещё ${hm(f.needMinutes - f.minutes)} игры`);
  if (f.days < f.needDays) left.push(`зайти ещё в ${f.needDays - f.days} ${dayWord(f.needDays - f.days)}`);
  const detail = left.join(', ');
  return { label: 'Играет', detail: detail ? detail[0].toUpperCase() + detail.slice(1) : 'Проверяем, что друг играл', tone: 'wait', pct: progressPct(f) };
}

/** Сколько рублей даст ролик при таких просмотрах — как сайт (earnOf): ниже порога 0, выше — не больше потолка. */
export function earnFor(views: number, t: Pick<CreatorTerms, 'rate' | 'minViews' | 'capVideo'>): number {
  const v = Math.max(0, Math.floor(views));
  if (v < t.minViews) return 0;
  return Math.min(t.capVideo, Math.floor((v * t.rate) / 1000));
}

/** Выплата вордами: на vordsBonus % больше рублей. */
export const vordsFor = (rub: number, bonusPct: number) => Math.floor((Math.max(0, Math.floor(rub)) * (100 + bonusPct)) / 100);

const shortDate = (iso: string) => new Date(iso).toLocaleDateString('ru-RU', { day: 'numeric', month: 'short' }).replace('.', '');

/** Состояние ролика для автора. */
export function videoState(v: CreatorVideo, now = Date.now()): { label: string; detail: string; tone: Tone } {
  if (v.status === 'pending') return { label: 'На проверке', detail: 'Команда проверит, что ролик про VORDA и в описании есть ссылка или код', tone: 'wait' };
  if (v.status === 'rejected') return { label: 'Отклонён', detail: v.note ?? 'Не подошёл под условия программы', tone: 'off' };
  if (v.status === 'banned') return { label: 'Снят', detail: v.note ?? 'Накрутка просмотров — начисление отменено', tone: 'warn' };
  if (v.settled) return { label: 'Начислено', detail: 'Деньги на балансе', tone: 'ok' };
  const until = v.holdUntil && Date.parse(v.holdUntil) > now ? `до ${shortDate(v.holdUntil)}` : 'скоро';
  return { label: 'Считаем', detail: `Просмотры фиксируем ${until} — тогда деньги придут на баланс`, tone: 'wait' };
}

/** Заготовка текста для описания ролика. */
export const descriptionText = (link: string, code: string) => `Лаунчер VORDA — ${link}\nПромокод ${code}: подарок при первом входе`;
