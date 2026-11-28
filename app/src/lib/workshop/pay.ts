// Расчёты вордов и опрос платежа — чистые функции (pay.test.ts).
import type { Prices } from '../bridge/shop';

/** Бонус за пополнение на `rub` рублей: наибольшая ступень, до которой дотянула сумма. */
export function bonusFor(rub: number, p: Prices): number {
  const pct = p.bonuses.reduce((acc, [min, b]) => (rub >= min ? b : acc), 0);
  return Math.floor((rub * pct) / 100);
}

/** Следующая ступень бонуса — «ещё N ₽, и бонус станет P %». */
export function nextBonus(rub: number, p: Prices): { need: number; pct: number } | null {
  const step = p.bonuses.find(([min]) => rub < min);
  return step ? { need: step[0] - rub, pct: step[1] } : null;
}

export function validAmount(rub: number, p: Prices): string | null {
  if (!Number.isInteger(rub)) return 'Сумма — целое число рублей.';
  if (rub < p.topupMin) return `Минимум — ${p.topupMin} ₽.`;
  if (rub > p.topupMax) return `Максимум — ${p.topupMax.toLocaleString('ru-RU')} ₽ за один платёж.`;
  return null;
}

/** Сколько можно потратить на покупку стоимостью `cost`: бонусными — не больше bonusShare % цены. */
export function canPay(cost: number, paid: number, bonus: number, share: number): boolean {
  return paid + Math.min(bonus, Math.floor((cost * share) / 100)) >= cost;
}

/** Сколько докинуть, чтобы хватило: с учётом правила бонусов, не меньше минимального пополнения. */
export function shortfall(cost: number, paid: number, bonus: number, share: number, min: number): number {
  const fromBonus = Math.min(bonus, Math.floor((cost * share) / 100));
  const need = cost - paid - fromBonus;
  return need <= 0 ? 0 : Math.max(min, need);
}

/** Интервал опроса платежа (контракт сессии платежей: раз в 3–5 с): первые 30 с — раз в 3 с, затем раз в 4 с; через 10 минут — стоп. */
export function pollDelay(elapsedMs: number): number | null {
  if (elapsedMs > 10 * 60_000) return null;
  return elapsedMs < 30_000 ? 3000 : 4000;
}

/** Цена месяца VORDA+ при сроке: 399 → 360 → 333… и выгода в процентах к помесячной. */
export function perMonth(term: [number, number], base: number): { month: number; save: number } {
  const month = Math.round(term[1] / term[0]);
  return { month, save: Math.max(0, Math.round((1 - term[1] / (base * term[0])) * 100)) };
}

/**
 * Способ, который уходит на сайт в `POST payments/topup`. В лаунчере два пункта: «Карта или СБП» и «Крипта».
 * «Карта или СБП» → `card`: сайт ведёт его на форму Getplatinum, где игрок сам выбирает карту или СБП
 * (GETPLATINUM_PRESELECT выключен — docs/reports/payments.md). `card` понимают и старые версии сайта.
 * Крипта — только если сайт её включил (hosting/config → methods.crypto), иначе тоже `card`.
 */
export function payWay(choice: 'card' | 'sbp' | 'crypto', methods: { crypto?: boolean } | undefined): 'card' | 'crypto' {
  return choice === 'crypto' && methods?.crypto === true ? 'crypto' : 'card';
}
