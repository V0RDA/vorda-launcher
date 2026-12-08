// Ворды, VORDA+, Мастерская, профиль и свой аватар (сессия «Мастерская и профиль»).
// Отдельный файл, чтобы не пересекаться с правками общего types.ts: Commands расширяет ShopCommands.
// Деньги в лаунчере — только целые ворды (1 ворд = 1 ₽); сайт считает в копейках, адаптер делит на 100.
import type { AvatarId, Achievement, ChallengesBoard, FriendRef, Quest, QuestRun } from './types';

export interface PlusState {
  active: boolean;
  endsAt: string | null;
  autoRenew: boolean;
}
export interface WalletEntry {
  id: string;
  /** + пополнение/награда, − покупка */
  amount: number;
  bonus: number;
  kind: 'topup' | 'cosmetic' | 'plus' | 'hosting' | 'quest' | 'grant' | 'referral' | 'refund' | 'other';
  note: string;
  at: number;
}
/** Способ оплаты: card — банковская карта и sbp — СБП (страница Getplatinum), crypto — криптовалюта (страница Platega). */
export type PayMethod = 'card' | 'sbp' | 'crypto';
export interface Prices {
  topupMin: number;
  topupMax: number;
  /** [от N ₽, +P %] */
  bonuses: [number, number][];
  /** [месяцев, цена] */
  plusTerms: [number, number][];
  /** доля покупки, которую можно оплатить бонусными вордами, % */
  bonusShare: number;
  /** какие способы оплаты включены на сайте (GET hosting/config → methods) */
  methods: { card: boolean; sbp: boolean; crypto: boolean };
}
export interface Wallet {
  /** false — баланс вордов на сайте ещё выключен */
  enabled: boolean;
  balance: number;
  paid: number;
  bonus: number;
  /** сколько можно потратить прямо сейчас (бонусные — не больше половины покупки) */
  spendable: number;
  plus: PlusState;
  history: WalletEntry[];
  prices: Prices;
}
export type PayStatus = 'pending' | 'succeeded' | 'canceled' | 'failed' | 'mismatch' | 'refunded';
export type TopupResult =
  | { ok: true; paymentId: string; url: string | null; amount: number; bonus: number; status: PayStatus }
  | { ok: false; code: 'disabled' | 'limit' | 'invalid' | 'error'; message: string };
export interface PaymentStatus {
  id: string;
  status: PayStatus;
  amount: number;
  bonus: number;
  failure: string | null;
  balance: number | null;
  plus: PlusState | null;
}
export type PlusResult = { ok: true; plus: PlusState; balance: number } | { ok: false; code: 'short' | 'disabled' | 'error'; message: string };

/** Витрина Мастерской с сайта (GET cosmetics). */
export interface WorkshopShowcase {
  shop: boolean;
  balance: { vords: number } | null;
  /** early — новый танец ещё не в продаже: 'early' — неделя, когда его покупает только VORDA+; 'soon' — раньше */
  items: { key: string; price: number | null; owned: boolean; early?: 'early' | 'soon'; basePrice?: number }[];
  equipped: Record<string, string>;
}
export type BuyResult =
  | { ok: true; duplicate: boolean; balance: number | null }
  | { ok: false; code: 'short' | 'closed' | 'unknown' | 'not_for_sale' | 'auth' | 'error'; message: string; need?: number; have?: number };

export interface PlaytimeEntry {
  packId: string;
  packName: string;
  seconds: number;
  lastAt: number | null;
}
export interface Passport {
  hours: number;
  km: number;
  mined: number;
  mobKills: number;
  deaths: number;
  bosses: string[];
}
/** Значок-награда профиля (site/lib/profile-badges.mjs): id, ступень (часы: 10/50/100/500), редкость, когда получен. */
export interface ProfileBadge {
  id: string;
  tier?: number;
  rarity?: string;
  at?: string | null;
}
/** Прогресс к значку (только свой профиль): «ещё need − have»; kind 'soon' — пока нельзя получить. */
export interface ProfileBadgeProgress {
  id: string;
  rarity?: string;
  kind?: string;
  have?: number;
  need?: number;
  closed?: boolean;
}
export interface ProfileFull {
  self: boolean;
  id: string;
  nick: string;
  avatar: AvatarId;
  avatarUrl: string | null;
  /** Свой баннер 4:1 (site/lib/banners.mjs); null — фон сцены из Мастерской */
  bannerUrl: string | null;
  badges: ProfileBadge[];
  /** витрина в шапке профиля: до 5 id, выбирает игрок */
  showcase: string[];
  progress?: ProfileBadgeProgress[];
  joinedAt: number | null;
  about: string;
  nickColor: string | null;
  plus: PlusState;
  streak: { days: number; best: number };
  achievements: Achievement[];
  playtime: PlaytimeEntry[];
  friends: (FriendRef & { avatarUrl?: string | null })[];
  passport: Passport | null;
  banned: string | null;
}
/** Друг по ссылке (site/lib/referrals.mjs view, как в проде): pending — ещё не засчитан, qualified — засчитан,
 *  review — один компьютер или сеть с тобой, ждёт проверки командой. minutes — наигранные минуты, не больше часа. */
export interface ReferralFriend {
  nick: string;
  status: string;
  minutes: number;
}
/** Ступень награды за друзей (tiers сайта): 1 — доля с пополнений, 3 — плащ «Знамя у костра», 10 — VORDA+. */
export interface ReferralTier {
  friends: number;
  kind: string;
  amount: number;
  reached: boolean;
}
export interface Referrals {
  code: string;
  link: string;
  counted: number;
  canApply: boolean;
  /** Какой код применён к этому аккаунту (друга или автора) */
  applied: { code: string; kind: string; status: string; label: string | null } | null;
  applyUntil: string | null;
  friends: ReferralFriend[];
  /** Доля с пополнений друга: percent % за months мес., не больше cap с одного друга; start — подарок другу сразу.
   *  null — сайт не прислал: строку не показываем. */
  share: { percent: number; months: number; cap: number; start: number; earned: number } | null;
  tiers: ReferralTier[];
  /** Сколько минут игры нужно другу (плюс пополнение или испытание); null — не прислал */
  qualifyMinutes: number | null;
}
/** Программа контент-мейкеров (site/lib/creators.mjs). Деньги — в рублях (сайт хранит копейки). */
export type CreatorStatus = 'pending' | 'approved' | 'rejected' | 'banned';
export interface CreatorTerms {
  rate: number;
  minViews: number;
  holdDays: number;
  capVideo: number;
  capMonth: number;
  minPayout: number;
  vordsBonus: number;
  videosPerDay: number;
}
export interface CreatorVideo {
  id: string;
  platform: string;
  url: string;
  title: string | null;
  status: 'pending' | 'approved' | 'rejected' | 'banned';
  views: number;
  viewsAt: string | null;
  /** api — с платформы, moderator — вписала команда */
  viewsSource: string | null;
  /** Ссылка или код в описании: true — есть, false — нет, null — не проверено */
  linkOk: boolean | null;
  holdUntil: string | null;
  settled: boolean;
  earned: number;
  note: string | null;
  createdAt: string;
}
export interface CreatorPayout {
  id: string;
  amount: number;
  method: 'money' | 'vords';
  vords: number | null;
  status: 'requested' | 'paid' | 'rejected' | 'canceled';
  note: string | null;
  requestedAt: string;
  doneAt: string | null;
}
export interface Creator {
  /** null — заявки ещё не было */
  status: CreatorStatus | null;
  note: string | null;
  channels: { platform: string; url: string }[];
  code: string | null;
  link: string | null;
  terms: CreatorTerms;
  /** available — можно вывести; pending — ждёт конца удержания (оценка); month — начислено в этом месяце */
  balance: { available: number; earned: number; month: number; paid: number; requested: number; pending: number };
  videos: CreatorVideo[];
  payouts: CreatorPayout[];
  canReapplyAt: string | null;
}
export type CreatorResult = { ok: true; creator: Creator } | { ok: false; message: string };
/** «Костёр» (GET streak, сайт lib/streak.mjs): серия дней, рекорд, поленья (до 3, спасают пропущенный день), день по МСК. */
export interface StreakInfo {
  days: number;
  best: number;
  logs: number;
  lastDay: string | null; // YYYY-MM-DD по Москве
  today: boolean; // сегодня уже засчитано
}
export type AvatarUpload = { ok: true; url: string } | { ok: false; message: string };
export type Simple = { ok: true; message?: string } | { ok: false; message: string };

/** Испытание в ядре (BRIDGE 1.9, событие vorda:challenge): подготовка (сборка «VORDA Испытания», билет) → игра на
 *  сервере испытаний → итог. result приходит от сайта; без него — перечитать GET challenges. */
export interface ChallengeRunState {
  challengeId: string;
  attemptId: string | null;
  phase: 'preparing' | 'playing' | 'finished' | 'failed';
  expiresAt?: string;
  error?: string;
  result?: {
    completed: boolean;
    timeMs?: number;
    score?: number;
    /** paid — ворды начислены; repeat — за неделю уже были; review — топ-результат на проверке повтора;
     *  capped — недельный потолок; budget — бюджет недели исчерпан; ineligible — аккаунт пока без наград; none — без награды */
    status?: 'paid' | 'repeat' | 'review' | 'capped' | 'budget' | 'ineligible' | 'none';
    reward?: number;
    place?: number;
  };
}

export interface ShopCommands {
  wallet_get: [void, Wallet];
  /** Создать платёж на сайте; ядро открывает страницу оплаты в браузере. Лаунчер не видит данных карты. */
  wallet_topup: [{ amount: number; method?: PayMethod; purpose?: 'plus'; months?: number }, TopupResult];
  payment_status: [{ id: string }, PaymentStatus];
  /** bonus — сколько бонусных вордов списать (окно подтверждения lib/pay); без поля сайт берёт максимум, как раньше */
  plus_buy: [{ months: number; requestId: string; bonus?: number }, PlusResult];
  plus_auto_renew: [{ on: boolean }, PlusState];
  cosmetics_showcase: [void, WorkshopShowcase];
  cosmetics_buy: [{ key: string; bonus?: number }, BuyResult];
  /** Надеть/снять вещь витрины на сайте (её видят друзья на другом ПК) */
  cosmetics_wear: [{ slot: string; id: string | null }, void];
  /** Записать образ и купленные движения в сборки с модом Nexus */
  /** skinPlus — выбор VORDA Skin+ для config/vorda-skinplus.json (null — удалить файл) */
  wardrobe_save: [{ look: object; owned: object; skinPlus?: object | null }, { written: number }];
  /** Образ, надетый в игре (мод пишет config/vorda-wardrobe.json), если он новее выбора в лаунчере; иначе null */
  wardrobe_from_game: [void, { wardrobe: object; at: number } | null];
  /** capped — задание засчитано, но ворды за задания недели закончились (общий лимит 15) */
  quest_claim: [{ id: string }, Simple & { reward?: number; capped?: boolean }];
  challenges_list: [void, ChallengesBoard];
  challenge_ticket: [{ challengeId: string }, { ticket: string; attemptId: string; expiresAt: string; server: string }];
  /** «Начать» (ядро): билет на 60 с → лёгкая сборка «VORDA Испытания» (ставится один раз) → игра сразу на сервер испытаний.
   *  Дальше обычные события game-state; результат приходит на сайт от сервера испытаний. */
  challenge_start: [{ challengeId: string }, ChallengeRunState];
  /** Испытание, которое идёт сейчас (после перезапуска лаунчера), или null */
  challenge_current: [void, ChallengeRunState | null];
  /** 24.11: задание недели в мире на ПК — сервер заданий на 127.0.0.1 + игра на него; fresh — мир заново, eula — согласие */
  quest_start: [{ slot: number; fresh?: boolean; eula?: boolean }, QuestRun];
  quest_current: [void, QuestRun | null];
  challenge_leaderboard: [{ id: string; week?: string }, { top: { place: number; nickname: string; timeMs?: number; score?: number }[]; me: { place: number; timeMs?: number; score?: number } | null }];
  quests_board: [void, Quest[]];
  profile_full: [{ id?: string }, ProfileFull];
  profile_update: [{ about: string }, Simple];
  profile_avatar_upload: [{ image: string }, AvatarUpload];
  profile_avatar_remove: [void, void];
  /** Баннер профиля: PNG 4:1 (640–1280 px) как data URL */
  profile_banner_upload: [{ image: string }, AvatarUpload];
  profile_banner_remove: [void, void];
  /** Публичный профиль playvorda.ru/u/<ник> (site/lib/public-profile.mjs): виден ли всем; null — сайт ещё не умеет */
  profile_public_get: [void, { visible: boolean } | null];
  profile_public_set: [{ visible: boolean }, Simple];
  /** Витрина значков: до 5 из уже выданных (выдаёт только сайт) */
  profile_badges_showcase: [{ showcase: string[] }, Simple];
  referrals_get: [void, Referrals | null];
  streak_get: [void, StreakInfo];
  /** Подкинуть полено другу (раз в день каждому другу) */
  streak_wood: [{ userId: string }, Simple];
  /** Цвет ника VORDA+: hex из палитры сайта (NICK_COLORS в site/lib/badges.mjs, '#8ff5ae'…); null — обычный */
  profile_nick_color: [{ color: string | null }, Simple];
  /** via: code — ввёл руками; install — код от установщика или из ссылки vorda://ref/<код> */
  referral_apply: [{ code: string; via?: 'code' | 'install' }, Simple];
  creators_get: [void, Creator | null];
  creator_apply: [{ channels: string[]; about: string }, CreatorResult];
  creator_video_add: [{ url: string }, CreatorResult];
  creator_video_remove: [{ id: string }, CreatorResult];
  creator_payout: [{ amount: number; method: 'money' | 'vords' }, CreatorResult];
  creator_payout_cancel: [{ id: string }, CreatorResult];
}
