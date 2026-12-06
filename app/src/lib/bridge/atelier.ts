// «Ателье игроков» (Мастерская → Ателье): игрок рисует плащ или граффити, отправляет на проверку, продаёт работы в ленте.
// Отдельный файл, как quests2.ts: Commands расширяет AtelierCommands. Всё решает сайт (site/lib/atelier.mjs): лимиты,
// проверка названия, цены, покупка с правилом 50 % бонусными, доля автора (теми же вордами, какими платил покупатель). Пиксели: 0xRRGGBB, -1 — прозрачно.

export type AtelierKind = 'cape' | 'graffiti';
export type AtelierStatus = 'pending' | 'approved' | 'rejected' | 'withdrawn' | 'removed';
export interface AtelierRules {
  kinds: Record<AtelierKind, { w: number; h: number; alpha: boolean; title: string }>;
  /** цену автор назначает сам: целое число вордов в этих границах (проверяет и сайт) */
  price: { min: number; max: number };
  /** подсказки в поле цены (ворды) */
  prices: number[];
  /** доля автора, % */
  share: number;
  /** чем приходит доля: split — теми же вордами, какими платил покупатель (обычные — обычными, бонусные — бонусными) */
  royaltyKind: 'bonus' | 'split';
  limits: { pending: number; daily: number; live: number; nameMin: number; nameMax: number };
}
export interface AtelierWork {
  id: string;
  kind: AtelierKind;
  name: string;
  price: number;
  pixels: number[];
  likes: number;
  sales: number;
  /** продажи за 7 дней («Лучшее недели») */
  week: number;
  author: { nickname: string };
  mine: boolean;
  liked: boolean;
  owned: boolean;
}
export interface AtelierMineWork {
  id: string;
  kind: AtelierKind;
  name: string;
  price: number;
  pixels: number[];
  status: AtelierStatus;
  /** причина отказа (видна автору) */
  reason: string | null;
  sales: number;
  likes: number;
  /** заработано всего, ворды */
  earned: number;
  createdAt: string;
}
export interface AtelierMine {
  items: AtelierMineWork[];
  /** заработано за 7 дней, ворды */
  earnedWeek: number;
  /** сколько ещё можно отправить: мест на проверке и за сегодня */
  left: { pending: number; today: number };
}
/** Что можно надеть: купленные и свои одобренные работы. item — id в образе ('atelier-<id>'). */
export interface AtelierOwned {
  id: string;
  item: string;
  kind: AtelierKind;
  slot: 'cape' | 'graffiti';
  name: string;
  pixels: number[];
  author: { nickname: string };
  mine: boolean;
}
export type AtelierSort = 'week' | 'new';
export type AtelierBuyResult =
  | { ok: true; duplicate: boolean; balance: number | null }
  | { ok: false; code: 'short' | 'auth' | 'closed' | 'unknown' | 'own' | 'error'; message: string };

export interface AtelierCommands {
  atelier_rules: [void, AtelierRules];
  atelier_feed: [{ sort: AtelierSort; kind?: AtelierKind | ''; offset?: number }, { items: AtelierWork[]; next: number | null }];
  atelier_mine: [void, AtelierMine];
  atelier_owned: [void, AtelierOwned[]];
  /** отправить на проверку; отказ (лимит, название, копия) — ошибкой с текстом сайта */
  atelier_submit: [{ kind: AtelierKind; name: string; price: number; pixels: number[] }, AtelierMine];
  atelier_buy: [{ id: string; bonus?: number }, AtelierBuyResult];
  atelier_like: [{ id: string; on: boolean }, { liked: boolean; likes: number }];
  /** с проверки — отозвать, из продажи — снять (у купивших остаётся) */
  atelier_withdraw: [{ id: string }, AtelierMine];
}

/** Правила, пока сайт не ответил (те же, что в site/public/shared/atelier.mjs). */
export const ATELIER_DEFAULTS: AtelierRules = {
  kinds: { cape: { w: 10, h: 16, alpha: false, title: 'Плащ' }, graffiti: { w: 16, h: 16, alpha: true, title: 'Граффити' } },
  price: { min: 10, max: 500 },
  prices: [40, 60, 90],
  share: 50,
  royaltyKind: 'split',
  limits: { pending: 3, daily: 10, live: 40, nameMin: 3, nameMax: 28 },
};
