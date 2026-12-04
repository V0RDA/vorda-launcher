// Сколько бонусных вордов списать на покупку — расчёт окна подтверждения (PayConfirm / BonusSplit), чистые функции.
// Правило то же, что на сайте (site lib/hosting/wallet.mjs, bonusSplit): бонусными — не больше bonusShare % цены и не
// больше, чем их на балансе; остальное — обычными. Сайт всё равно проверяет границы сам, окно лишь даёт выбрать.
// Всё в целых вордах: лаунчер получает баланс уже округлённым вниз (shop-tauri.ts, v()).

/** Потолок ползунка: min(бонусных на балансе, ⌊цена × доля %⌋). Пример владельца: цена 100 → 50; бонусных 25 → 25. */
export function bonusMax(cost: number, bonus: number, share: number): number {
  const c = Math.max(0, Math.floor(cost || 0));
  const s = Math.max(0, Math.min(100, share || 0));
  return Math.max(0, Math.min(Math.floor(bonus || 0), Math.floor((c * s) / 100)));
}

/**
 * Что ввёл игрок → допустимое целое в [0, max]. Пусто или не число — `fallback` (обычно максимум: по умолчанию окно
 * берёт столько бонусных, сколько можно, как раньше). Дробное — вниз, отрицательное — 0, больше потолка — потолок.
 */
export function clampBonus(v: unknown, max: number, fallback = max): number {
  const top = Math.max(0, Math.floor(max));
  const n = typeof v === 'number' ? v : typeof v === 'string' && v.trim() !== '' ? Number(v.trim().replace(',', '.')) : NaN;
  if (!Number.isFinite(n)) return Math.max(0, Math.min(top, Math.floor(fallback)));
  return Math.max(0, Math.min(top, Math.floor(n)));
}

export interface Split {
  /** столько бонусных уйдёт */
  bonus: number;
  /** столько обычных уйдёт (или нужно, если их не хватает) */
  paid: number;
  /** потолок ползунка */
  max: number;
  /** не хватает обычных при этом выборе (0 — хватает) */
  short: number;
  /** останется на балансе после покупки */
  leftPaid: number;
  leftBonus: number;
}

/**
 * Разбивка цены на обычные и бонусные при выборе `want` (null — максимум). `cap` — свой потолок (несколько вещей:
 * bonusMaxMany), иначе bonusMax.
 */
export function splitPay(cost: number, paid: number, bonus: number, want: number | null, share: number, cap?: number): Split {
  const c = Math.max(0, Math.floor(cost || 0));
  const p = Math.max(0, Math.floor(paid || 0));
  const b = Math.max(0, Math.floor(bonus || 0));
  const max = cap === undefined ? bonusMax(c, b, share) : Math.max(0, Math.min(b, Math.floor(cap), c));
  const fromBonus = want === null ? max : clampBonus(want, max);
  const need = c - fromBonus;
  const short = Math.max(0, need - p);
  // paid — сколько обычных нужно при этом выборе (обычные + бонусные = цена), даже если их не хватает: short скажет сколько
  return { bonus: fromBonus, paid: need, max, short, leftPaid: short ? p : p - need, leftBonus: short ? b : b - fromBonus };
}

/**
 * Несколько вещей покупаются по одной (Мастерская: «Купить всё»), а игрок выбрал общую сумму бонусных. Делим её по
 * вещам: каждой — не больше её доли (⌊цена × доля %⌋), по порядку, пока сумма не кончится. Сумма частей = min(total,
 * сумма долей), так что сайт возьмёт ровно выбранное.
 */
export function spreadBonus(prices: number[], total: number, share: number): number[] {
  let left = Math.max(0, Math.floor(total || 0));
  return prices.map((price) => {
    const take = Math.min(left, bonusMax(price, Number.MAX_SAFE_INTEGER, share));
    left -= take;
    return take;
  });
}

/** Потолок для нескольких вещей: сумма долей каждой, но не больше бонусных на балансе. */
export function bonusMaxMany(prices: number[], bonus: number, share: number): number {
  const cap = prices.reduce((s, price) => s + bonusMax(price, Number.MAX_SAFE_INTEGER, share), 0);
  return Math.max(0, Math.min(Math.floor(bonus || 0), cap));
}
