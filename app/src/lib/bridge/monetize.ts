// Монетизация 27.11 (docs/handoff/monetization.md): Battle Pass, наборы «образ целиком», подарки другу, возврат через
// поддержку. Отдельный файл, как watch.ts: Commands расширяет MonetizeCommands. Всё считает и выдаёт сайт
// (site/lib/battle-pass.mjs, bundles.mjs, gifts.mjs, refunds.mjs), лаунчер только показывает и нажимает кнопки.

export type PassTrack = 'free' | 'plus';
export interface PassReward {
  kind: 'vordy' | 'vordy_paid' | 'workshop_item';
  amount: number;
  title: string;
  /** вещь Мастерской: 'slot:id', её слот/id/редкость — карточку рисует каталог Мастерской */
  item?: string;
  slot?: string;
  id?: string;
  rarity?: string;
  name?: string;
}
export interface PassTier { level: number; free: PassReward; plus: PassReward }
export interface PassView {
  season: { id: string; title: string; start: string; end: string; claimUntil: string };
  /** soon — до 1 декабря; live — идёт; claim — неделя, чтобы забрать; over — всё */
  state: 'soon' | 'live' | 'claim' | 'over';
  xp: number;
  level: number;
  xpPerLevel: number;
  levels: number;
  xpBoost: number;
  /** подписка есть (любая) */
  plus: boolean;
  /** подписка оплачена — только она открывает ветку VORDA+ */
  plusPaid: boolean;
  /** 'free:3', 'plus:3' */
  claimed: string[];
  /** сколько наград можно забрать прямо сейчас */
  ready: number;
  sources: { quest: Record<string, number>; playDay: number; adventDay: number; duo?: number; trialFinish?: number; trialTop?: number };
  tiers: PassTier[];
  /** 04.12 (quests-v2): награды VORDA+ пройденных уровней, которые бесплатный игрок заберёт, оформив подписку */
  waiting?: number;
  /** опыт по источникам (без прибавки VORDA+) */
  breakdown?: { quests: number; play: number; advent: number; duo: number; trials: number } | null;
  /** опыт за последние 7 дней — темп для прогноза */
  weekXp?: number;
  /** друзья на тропе */
  friends?: { nickname: string; mcName: string | null; level: number }[];
}
export interface PassClaimed { level: number; track: PassTrack; duplicate: boolean; reward: PassReward }
export type PassResult<T> = { ok: true; data: T } | { ok: false; code: 'auth' | 'plus' | 'level' | 'closed' | 'error'; message: string };

export interface BundleItem { key: string; slot: string; id: string; name: string; rarity: string; price: number; owned: boolean }
export interface Bundle {
  id: string;
  name: string;
  about: string;
  tone: string;
  discount: number;
  items: BundleItem[];
  /** цена всех вещей по отдельности и набора целиком */
  full: number;
  price: number;
  /** то же — только за вещи, которых ещё нет */
  missingFull: number;
  missingPrice: number;
  complete: boolean;
}
export interface Bundles { shop: boolean; discount: number; items: Bundle[] }

export interface Gift { id: string; kind: 'item' | 'vords' | 'plus'; plusDays?: number; item: string | null; vords: number | null; cost?: number; note: string | null; status: 'sent' | 'refunded'; createdAt: string; title: string; to?: string; from?: string }
export interface GiftLimits {
  /** дни VORDA+ другу: null — нет оплаченной подписки; true — можно в этом месяце; false — уже дарил */
  plusGift: boolean | null;
  plusDays: number;
  plusAccountDays: number;
  giftsLeftToday: number; vordsLeftMonth: number; friendDays: number; perDay: number; vordsMin: number; vordsMax: number; vordsMonthOut: number; noteMax: number }
export interface GiftJournal { sent: Gift[]; received: Gift[]; limits: GiftLimits; giftable: string[] }
export type GiftResult = { ok: true; gift: Gift | null; duplicate: boolean } | { ok: false; code: string; message: string };
export type BuyBundleResult = { ok: true; items: string[] } | { ok: false; code: 'short' | 'complete' | 'closed' | 'error'; message: string };

export interface PlusMonthly { month: string; item: string; slot: string; id: string; name: string; rarity: string; claimed: boolean; until: string }
export interface PlusStyleOption { id: string; name: string; colors: string[] }
export interface PlusStyle { frame: string | null; bg: string | null; frames: PlusStyleOption[]; backgrounds: PlusStyleOption[] }
export interface Perks { plus: boolean; plusPaid: boolean; monthly: PlusMonthly | null }

export interface MonetizeCommands {
  /** «Что даёт VORDA+»: подписка и вещь месяца */
  perks_get: [void, Perks | null];
  plus_monthly_claim: [void, { ok: true; name: string } | { ok: false; message: string }];
  pass_get: [void, PassView | null];
  pass_claim: [{ level: number; track: PassTrack }, PassResult<PassClaimed>];
  pass_claim_all: [void, PassResult<{ claimed: PassClaimed[] }>];
  bundles_get: [void, Bundles];
  bundle_buy: [{ id: string; bonus?: number }, BuyBundleResult];
  gifts_get: [void, GiftJournal | null];
  /** item — 'slot:id' вещи витрины, или vords — сколько настоящих вордов */
  gift_send: [{ to: string; item?: string; vords?: number; plusDays?: number; note?: string; requestId: string; bonus?: number }, GiftResult];
  /** Рамка аватара и фон публичного профиля (VORDA+) */
  plus_style_get: [void, PlusStyle | null];
  plus_style_set: [{ frame?: string | null; bg?: string | null }, { ok: true } | { ok: false; message: string }];
  /** Возврат — только через поддержку: обращение с номером покупки */
  refund_request: [{ purchase: string; reason?: string }, { ok: true; number: string } | { ok: false; message: string }];
}
