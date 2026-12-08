// «Приведи друга» и программа авторов (07.12): тексты и расчёты для панели «Подарок» (shell/ReferralGift.svelte).
// Правила считает сайт (site/lib/referrals.mjs, site/lib/creators.mjs); здесь — только как показать.
import type { CreatorTerms, CreatorVideo, ReferralFriend } from '../bridge/shop';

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

export type Tone = 'ok' | 'wait' | 'warn' | 'off';
/**
 * Строка друга (статусы сайта: pending, qualified, review). needMinutes — qualifyMinutes с сайта; null — сайт его не
 * прислал: тогда без полосы и без цифр. Засчитан друг, когда наиграл час и сайт видел его пополнение или испытание.
 */
export function friendState(f: ReferralFriend, needMinutes: number | null): { label: string; detail: string; tone: Tone; pct: number | null } {
  if (f.status === 'qualified' || f.status === 'counted') return { label: 'Засчитан', detail: 'Друг в счёт наград', tone: 'ok', pct: null };
  if (f.status === 'review') return { label: 'На проверке', detail: 'Один компьютер или сеть с тобой — команда VORDA посмотрит вручную', tone: 'warn', pct: null };
  if (f.status !== 'pending') return { label: 'Не засчитан', detail: '', tone: 'off', pct: null };
  if (needMinutes && f.minutes < needMinutes) return { label: 'Играет', detail: `Наиграл ${hm(f.minutes)} из ${hm(needMinutes)}`, tone: 'wait', pct: Math.round((Math.max(0, f.minutes) / needMinutes) * 100) };
  return { label: 'Играет', detail: needMinutes ? 'Час есть — засчитаем после пополнения или испытания' : 'Засчитаем после часа игры и пополнения или испытания', tone: 'wait', pct: needMinutes ? 100 : null };
}

/** «3 друга», «10 друзей» */
export const friendsWord = (n: number) => `${n} ${n % 10 === 1 && n % 100 !== 11 ? 'друг' : [2, 3, 4].includes(n % 10) && ![12, 13, 14].includes(n % 100) ? 'друга' : 'друзей'}`;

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
