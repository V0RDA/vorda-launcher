// Мок вордов, витрины, оплаты и профиля для браузера. Деньги не настоящие, на сайт ничего не уходит.
// Подсказки: пополнение «проходит» само через 3 с; сумма 777 — «оплата не прошла»; промокод VORDA — принят.
import type * as S from './shop';
import type { AvatarId, Quest } from './types';
import { FRIENDS } from './mock-data';
import { challengeBoard } from './challengeBoard';
import catalog from '../workshop/catalog.json';
import skinplus from '../../../public/skinplus/catalog.json';
import graffiti from '../../../public/graffiti/catalog.json';

const LS = 'vorda.mock.shop.';
const load = <V>(k: string, d: V): V => {
  try {
    const s = localStorage.getItem(LS + k);
    return s ? (JSON.parse(s) as V) : d;
  } catch {
    return d;
  }
};
const save = (k: string, v: unknown) => {
  try {
    localStorage.setItem(LS + k, JSON.stringify(v));
  } catch {
    /* приватный режим */
  }
};

export const PRICES: S.Prices = {
  topupMin: 50,
  topupMax: 10000,
  bonuses: [[500, 5], [1000, 10], [3000, 15]],
  plusTerms: [[1, 399], [3, 1079], [6, 1999], [9, 2799], [12, 3499]],
  bonusShare: 50,
  methods: { card: true, sbp: true, crypto: true },
};
export const bonusFor = (rub: number) => Math.floor((rub * PRICES.bonuses.reduce((p, [min, b]) => (rub >= min ? b : p), 0)) / 100);

interface State {
  paid: number;
  bonus: number;
  owned: string[];
  equipped: Record<string, string>;
  plus: S.PlusState;
  history: S.WalletEntry[];
  avatarUrl: string | null;
  bannerUrl?: string | null;
  showcase?: string[];
  publicProfile?: boolean;
  about: string;
  quests: Record<string, boolean>;
  /** испытания недели (мок) */
  ch?: Record<string, { bestMs: number | null; rewarded: boolean }>;
  referral: string | null;
  /** Программа авторов (мок): заявка → через 3 с одобрена; ролик → через 3 с проверен с просмотрами */
  creator?: S.Creator | null;
  logs?: number;
  nickColor?: string | null;
}
const D = 86_400_000;
let st: State = load('state', {
  paid: 200,
  bonus: 40,
  owned: ['emote:point-step', 'aura:shop-campfire-sparks'],
  equipped: {},
  plus: { active: false, endsAt: null, autoRenew: false },
  history: [
    { id: 'h3', amount: -10, bonus: 0, kind: 'cosmetic', note: 'Мастерская: Тыц-тыц', at: Date.now() - 2 * D },
    { id: 'h2', amount: -20, bonus: -10, kind: 'cosmetic', note: 'Мастерская: Искры костра', at: Date.now() - 3 * D },
    { id: 'h1', amount: 300, bonus: 0, kind: 'topup', note: 'Пополнение 300 ₽', at: Date.now() - 5 * D },
    { id: 'h0', amount: 30, bonus: 30, kind: 'quest', note: 'Задания недели', at: Date.now() - 6 * D },
  ],
  avatarUrl: null,
  about: 'Строю фермы и зову друзей в Create.',
  quests: {},
  referral: null,
});
const commit = () => save('state', st);
const CREATOR_TERMS: S.CreatorTerms = { rate: 100, minViews: 1000, holdDays: 14, capVideo: 5000, capMonth: 30000, minPayout: 500, vordsBonus: 20, videosPerDay: 5 };
const creatorBlank = (): S.Creator => ({ status: null, note: null, channels: [], code: null, link: null, terms: CREATOR_TERMS, balance: { available: 0, earned: 0, month: 0, paid: 0, requested: 0, pending: 0 }, videos: [], payouts: [], canReapplyAt: null });
const platformOf = (url: string) => (/tiktok/i.test(url) ? 'tiktok' : /twitch/i.test(url) ? 'twitch' : /vk(video)?\.(com|ru)/i.test(url) ? 'vk' : 'youtube');
/** Для ручной проверки и скриншотов: автор с роликами и балансом — __vorda.creator() */
export function mockCreatorShowcase() {
  const ago = (d: number) => new Date(Date.now() - d * D).toISOString();
  const v = (id: string, platform: string, url: string, title: string, status: S.CreatorVideo['status'], views: number, days: number, extra: Partial<S.CreatorVideo> = {}): S.CreatorVideo =>
    ({ id, platform, url, title, status, views, viewsAt: ago(0.2), viewsSource: platform === 'tiktok' ? 'moderator' : 'api', linkOk: platform === 'tiktok' ? null : true, holdUntil: new Date(Date.now() + (14 - days) * D).toISOString(), settled: days >= 14, earned: Math.min(5000, Math.floor(views / 10)), note: null, createdAt: ago(days), ...extra });
  st.creator = {
    ...creatorBlank(),
    status: 'approved',
    channels: [{ platform: 'youtube', url: 'https://www.youtube.com/@guest29' }, { platform: 'tiktok', url: 'https://www.tiktok.com/@guest29' }],
    code: 'GUEST29',
    link: 'https://playvorda.ru/r/GUEST29',
    balance: { available: 3120, earned: 3120, month: 3120, paid: 0, requested: 0, pending: 4821 },
    videos: [
      v('v4', 'tiktok', 'https://www.tiktok.com/@guest29/video/7449012345678901234', 'Как я позвал друга в Create за 1 клик', 'pending', 0, 0.3, { holdUntil: null, linkOk: null }),
      v('v3', 'youtube', 'https://www.youtube.com/watch?v=dQw4w9WgXcQ', 'Лаунчер, который сам ставит сборку — VORDA', 'approved', 48210, 6),
      v('v2', 'youtube', 'https://www.youtube.com/shorts/aBcDeFgHiJk', 'Играю с другом в один клик: VORDA + Create', 'approved', 31200, 20),
      v('v1', 'vk', 'https://vkvideo.ru/video-1_456239017', 'Топ-5 сборок на русском', 'rejected', 800, 22, { note: 'В описании нет ссылки или кода', earned: 0, settled: false, holdUntil: null }),
    ],
    payouts: [],
  };
  commit();
}
// Значки как с сайта (site/lib/profile-badges.mjs): выданные, у друга — свои, прогресс — только свой
const MY_BADGES = [
  { id: 'plus', rarity: 'epic', at: '2026-11-01T10:00:00Z' },
  { id: 'early', rarity: 'legendary', at: '2026-04-12T10:00:00Z' },
  { id: 'inviter', rarity: 'epic', at: '2026-11-12T18:00:00Z' },
  { id: 'hours', tier: 50, rarity: 'rare', at: '2026-10-20T10:00:00Z' },
  { id: 'builder', rarity: 'rare', at: '2026-11-01T12:00:00Z' },
  { id: 'telegram', rarity: 'common', at: '2026-10-02T10:00:00Z' },
  { id: 'first', rarity: 'common', at: '2026-04-12T10:00:00Z' },
];
const FRIEND_BADGES = [
  { id: 'early', rarity: 'legendary', at: '2026-03-10T10:00:00Z' },
  { id: 'campfire', rarity: 'epic', at: '2026-11-02T10:00:00Z' },
  { id: 'challenger', rarity: 'epic', at: '2026-11-20T10:00:00Z' },
  { id: 'hours', tier: 100, rarity: 'epic', at: '2026-11-15T10:00:00Z' },
  { id: 'friends', rarity: 'rare', at: '2026-09-01T10:00:00Z' },
  { id: 'first', rarity: 'common', at: '2026-03-10T10:00:00Z' },
];
const MY_PROGRESS = [
  { id: 'hours', rarity: 'rare', kind: 'auto', have: 67, need: 100 },
  { id: 'campfire', rarity: 'epic', kind: 'auto', have: 17, need: 30 },
  { id: 'challenger', rarity: 'epic', kind: 'auto', have: 0, need: 1 },
  { id: 'friends', rarity: 'rare', kind: 'auto', have: 6, need: 10 },
  { id: 'quester', rarity: 'rare', kind: 'auto', have: 4, need: 10 },
  { id: 'veteran', rarity: 'rare', kind: 'auto', have: 228, need: 365 },
  { id: 'stylist', rarity: 'common', kind: 'auto', have: 2, need: 5 },
  { id: 'discord', rarity: 'rare', kind: 'soon' },
];
const total = () => st.paid + st.bonus;
// wish — выбор окна подтверждения (сколько бонусных); как сайт: не больше доли и баланса, без выбора — максимум
const fromBonusFor = (cost: number, wish?: number) => Math.min(st.bonus, Math.floor((cost * PRICES.bonusShare) / 100), typeof wish === 'number' ? Math.max(0, Math.floor(wish)) : Infinity);
const spendableFor = (cost: number, wish?: number) => st.paid + fromBonusFor(cost, wish);
function charge(cost: number, kind: S.WalletEntry['kind'], note: string, wish?: number) {
  const fromBonus = fromBonusFor(cost, wish);
  st.bonus -= fromBonus;
  st.paid -= cost - fromBonus;
  st.history = [{ id: 'h' + Date.now(), amount: -cost, bonus: -fromBonus, kind, note, at: Date.now() }, ...st.history].slice(0, 50);
}
/** Списание из общего кошелька мока для других моков (Ателье игроков); null — не хватает, баланс не тронут. */
export function mockWalletSpend(cost: number, note: string, wish?: number): number | null {
  if (spendableFor(cost, wish) < cost) return null;
  charge(cost, 'cosmetic', note, wish);
  commit();
  return total();
}
export const mockWalletTotal = () => total();
function credit(paid: number, bonus: number, kind: S.WalletEntry['kind'], note: string) {
  st.paid += paid;
  st.bonus += bonus;
  st.history = [{ id: 'h' + Date.now(), amount: paid + bonus, bonus, kind, note, at: Date.now() }, ...st.history].slice(0, 50);
}

// ---- Испытания (мок): три первых испытания, таблица недели, лучший результат и награда раз в неделю
const CH_WEEK = '2026-11-16';
const CH_ITEMS = [
  { id: 'one-block', kind: 'oneblock', title: 'Один блок', text: 'Из одного блока дойди до цели.', rank: 'epic', limitMinutes: 10, players: 1, reward: 15 },
  { id: 'parkour-1', kind: 'parkour', title: 'Паркур: Небесный мост', text: 'Трасса с чекпоинтами на время.', rank: 'rare', limitMinutes: 5, players: 1, reward: 7 },
  { id: 'puzzle-door', kind: 'puzzle', title: 'Открой дверь', text: 'Редстоун-головоломка: найди, как открыть.', rank: 'rare', limitMinutes: 15, players: 1, reward: 7 },
];
const CH_OTHERS: Record<string, [string, number][]> = {
  'one-block': [['Arcanist_77', 252_000], ['Mykola_Bud', 281_500], ['lisichka', 305_200], ['creepa', 341_000], ['EnderVlad', 402_700], ['Traveler_Ann', 455_300]],
  'parkour-1': [['lisichka', 98_400], ['Arcanist_77', 104_900], ['Mykola_Bud', 131_000]],
  'puzzle-door': [['Mykola_Bud', 244_000], ['creepa', 390_500]],
};
const ch = (id: string): { bestMs: number | null; rewarded: boolean } => st.ch?.[id] ?? { bestMs: null, rewarded: false };
function board(id: string) {
  const rows = (CH_OTHERS[id] ?? []).map(([nickname, timeMs]) => ({ nickname, timeMs, me: false }));
  const me = ch(id);
  if (me.bestMs) rows.push({ nickname: 'Player_UA', timeMs: me.bestMs, me: true });
  return rows.sort((a, b) => a.timeMs - b.timeMs);
}
/** Сервер испытаний прислал результат (мок): время, лучший результат недели, ворды — раз в неделю за испытание */
export function mockChallengeFinish(id: string, completed: boolean, timeMs: number): NonNullable<S.ChallengeRunState['result']> {
  const c = CH_ITEMS.find((x) => x.id === id);
  if (!c) return { completed: false, status: 'none' };
  const me = ch(id);
  const next = { bestMs: completed && (!me.bestMs || timeMs < me.bestMs) ? timeMs : me.bestMs, rewarded: me.rewarded || completed };
  const paid = completed && !me.rewarded;
  if (paid) credit(0, c.reward, 'quest', `Испытание: ${c.title}`);
  st = { ...st, ch: { ...(st.ch ?? {}), [id]: next } };
  commit();
  const place = completed ? board(id).findIndex((r) => r.me) + 1 || undefined : undefined;
  return { completed, timeMs: completed ? timeMs : undefined, status: !completed ? 'none' : paid ? 'paid' : 'repeat', reward: paid ? c.reward : 0, place };
}

type Row = [string, string, string, string, string, string, string, Record<string, unknown>?];
const SHOP = new Map(
  (catalog.rows as Row[])
    .filter((r) => r[7]?.src)
    .map((r) => [`${r[0]}:${r[1]}`, { name: r[2], price: (r[7]!.price as number) ?? null, soon: !!r[7]!.soon, src: r[7]!.src as string }] as [string, { name: string; price: number | null; soon: boolean; src: string }])
    // VORDA Skin+ (как на сайте: ключи skin:plus-<id>, платные — source shop)
    .concat((['looks', 'hair', 'faces', 'acc'] as const).flatMap((g) => Object.entries((skinplus as unknown as Record<string, Record<string, { name: string; price?: number }>>)[g] ?? {}).filter(([, d]) => (d.price ?? 0) > 0).map(([id, d]) => [`skin:plus-${id}`, { name: d.name, price: d.price!, soon: false, src: 'shop' }] as [string, { name: string; price: number | null; soon: boolean; src: string }])))
    // Граффити VORDA Nexus 1.5 (как на сайте: ключи graffiti:<id>, продаются платные)
    .concat(graffiti.items.filter((g) => g.price > 0).map((g) => [`graffiti:${g.id}`, { name: g.name, price: g.price, soon: false, src: 'shop' }] as [string, { name: string; price: number | null; soon: boolean; src: string }])),
);

const payments = new Map<string, { amount: number; bonus: number; at: number; fail: boolean; purpose: string | null; months: number }>();

type Handlers = { [K in keyof S.ShopCommands]: (a: S.ShopCommands[K][0]) => Promise<S.ShopCommands[K][1]> | S.ShopCommands[K][1] };
const wait = (ms: number) => new Promise((r) => setTimeout(r, ms));

export const shopMock: Handlers = {
  wallet_get: () => ({
    enabled: true,
    balance: total(),
    paid: st.paid,
    bonus: st.bonus,
    spendable: st.paid + st.bonus,
    plus: { ...st.plus, active: !!st.plus.endsAt && Date.parse(st.plus.endsAt) > Date.now() },
    history: st.history,
    prices: PRICES,
  }),
  wallet_topup: async ({ amount, purpose, months }) => {
    await wait(400);
    if (!Number.isInteger(amount) || amount < PRICES.topupMin || amount > PRICES.topupMax)
      return { ok: false, code: 'invalid', message: `Пополнение — от ${PRICES.topupMin} до ${PRICES.topupMax.toLocaleString('ru-RU')} ₽ за платёж.` };
    const id = crypto.randomUUID();
    payments.set(id, { amount, bonus: bonusFor(amount), at: Date.now(), fail: amount === 777, purpose: purpose ?? null, months: months ?? 1 });
    return { ok: true, paymentId: id, url: null, amount, bonus: bonusFor(amount), status: 'pending' };
  },
  payment_status: ({ id }) => {
    const p = payments.get(id);
    if (!p) return { id, status: 'failed', amount: 0, bonus: 0, failure: 'Платёж не найден', balance: null, plus: null };
    const done = Date.now() - p.at > 3000;
    let status: S.PayStatus = done ? (p.fail ? 'failed' : 'succeeded') : 'pending';
    if (done && !p.fail && !(p as { credited?: boolean }).credited) {
      (p as { credited?: boolean }).credited = true;
      credit(p.amount, p.bonus, 'topup', `Пополнение ${p.amount} ₽${p.bonus ? ` + ${p.bonus} бонусом` : ''}`);
      if (p.purpose === 'plus') void shopMock.plus_buy({ months: p.months, requestId: id });
      commit();
    }
    if (done && p.fail) status = 'failed';
    return { id, status, amount: p.amount, bonus: p.bonus, failure: p.fail ? 'Банк отклонил платёж' : null, balance: total(), plus: st.plus };
  },
  plus_buy: async ({ months, bonus }) => {
    await wait(300);
    const term = PRICES.plusTerms.find(([m]) => m === months);
    if (!term) return { ok: false, code: 'error', message: 'Выбери срок VORDA+: 1, 3, 6, 9 или 12 месяцев.' };
    if (spendableFor(term[1], bonus) < term[1]) return { ok: false, code: 'short', message: 'Не хватает вордов на VORDA+. Бонусными вордами можно оплатить до половины цены — пополни баланс.' };
    charge(term[1], 'plus', `VORDA+ на ${months === 1 ? '30 дней' : months + ' мес.'}`, bonus);
    const from = st.plus.endsAt && Date.parse(st.plus.endsAt) > Date.now() ? Date.parse(st.plus.endsAt) : Date.now();
    st.plus = { active: true, endsAt: new Date(from + months * 30 * D).toISOString(), autoRenew: st.plus.autoRenew };
    commit();
    return { ok: true, plus: st.plus, balance: total() };
  },
  plus_auto_renew: ({ on }) => {
    st.plus = { ...st.plus, autoRenew: on };
    commit();
    return st.plus;
  },
  cosmetics_showcase: () => ({
    shop: true,
    balance: { vords: total() },
    // Как сайт после 20.11: все движения мода на витрине (site/public/shared/cosmetics.mjs)
    items: [...SHOP].map(([key, v]) => ({ key, price: v.src === 'shop' ? v.price : null, owned: st.owned.includes(key) })),
    equipped: st.equipped,
  }),
  cosmetics_buy: async ({ key, bonus }) => {
    await wait(500);
    const it = SHOP.get(key);
    if (!it) return { ok: false, code: 'unknown', message: 'Такой вещи нет на витрине.' };
    if (it.src !== 'shop' || !it.price) return { ok: false, code: 'not_for_sale', message: 'Эту вещь не купить — она выдаётся только как награда.' };
    if (st.owned.includes(key)) return { ok: true, duplicate: true, balance: total() };
    if (spendableFor(it.price, bonus) < it.price) {
      const have = spendableFor(it.price, bonus);
      return { ok: false, code: 'short', need: it.price, have, message: `Не хватает вордов: нужно ${it.price}, можно потратить ${have}.` };
    }
    charge(it.price, 'cosmetic', `Мастерская: ${it.name}`, bonus);
    st.owned = [...st.owned, key];
    commit();
    return { ok: true, duplicate: false, balance: total() };
  },
  cosmetics_wear: ({ slot, id }) => {
    if (id) st.equipped = { ...st.equipped, [slot]: id };
    else delete st.equipped[slot];
    commit();
  },
  wardrobe_save: ({ look, owned, skinPlus = null }) => {
    save('wardrobe', { look, owned, skinPlus });
    return { written: 3 };
  },
  quests_board: (): Quest[] => [
    // как отдаст сайт по каталогу docs/quests: уровень, сборка, правила мира, совместные, цепочки
    { id: 'q1', kind: 'world', slot: 1, mode: 'light', modeName: 'Лёгкий мир', modeText: 'Вещи остаются после смерти, фантомов нет. Сложность обычная.', title: 'Выплавь железо', text: 'Печь, уголь и железная руда.', progress: 1, goal: 1, reward: 3, tier: 'common', pack: { id: 'vorda-survival', name: 'VORDA Выживание' }, chain: { title: 'Путь в Незер', step: 1, of: 5 }, claimed: !!st.quests.q1 },
    { id: 'q2', kind: 'world', slot: 2, mode: 'vanilla', modeName: 'Ваниль', modeText: 'Обычные правила Minecraft, сложность обычная.', world: { status: 'paused', pauseReason: 'Мир менялся без сервера заданий — прогресс в нём не засчитывается.', canRestart: true }, title: 'Добудь 6 глубинной алмазной руды', hint: 'Глубинная алмазная руда — у Y = −59. Копай туннель на этой высоте.', text: 'Считается только руда из мира задания.', progress: 2, goal: 6, reward: 2, tierReward: 7, solo: { cap: 15, paid: 13, left: 2 }, tier: 'rare', pack: { id: 'vorda-survival', name: 'VORDA Выживание' }, claimed: !!st.quests.q2 },
    { id: 'q3', title: 'Зайдите в Незер вместе', text: 'Оба игрока получают достижение в одном мире.', progress: 0, goal: 2, reward: 15, tier: 'epic', coop: true, rules: { players: 2 }, pack: { id: 'vorda-survival', name: 'VORDA Выживание' }, claimed: !!st.quests.q3 },
    // как отдаст сайт модовое задание по этапам (site/lib/quest-stages.mjs) на своей закреплённой сборке
    { id: 'q4', kind: 'world', slot: 4, mode: 'light', modeName: 'Лёгкий мир', modeText: 'Вещи остаются после смерти, фантомов нет. Сложность обычная.', title: 'Тайна пирамиды: Древний остов', text: 'Под Проклятой пирамидой спит Древний остов. Пройди охрану и разбуди его.', progress: 0, goal: 1, reward: 40, tier: 'legendary', pack: { id: 'vorda-cataclysm', name: 'VORDA Катаклизм' },
      build: { name: 'VORDA Катаклизм', version: '2026.11.26', minecraft: '1.20.1', loader: 'forge', size: 79_700_000 },
      stages: [
        { title: 'Найди Проклятую пирамиду', hint: 'Компас исследователя уже в инвентаре: открой его, выбери в списке крепость и иди по стрелке. Крепость — «cursed_pyramid», в пустыне.', goal: 1, value: 1, done: true, current: false },
        { title: 'Разгони охрану: 5 коболетонов', hint: 'Коболетоны охраняют вход. Расчисти путь, прежде чем спускаться.', goal: 5, value: 3, done: false, current: true },
        { title: 'Победи Древний остов', hint: 'Бой в зале под пирамидой. В бурю отходи к стене и жди, пока она стихнет.', goal: 1, value: 0, done: false, current: false },
      ],
      prep: 'Полная железная броня и щит. Остов бьёт хвостом и вызывает песчаную бурю.',
      starter: [{ item: 'explorerscompass:explorerscompass', count: 1 }, { item: 'minecraft:bread', count: 16 }, { item: 'minecraft:torch', count: 32 }],
      claimed: !!st.quests.q4 },
    { id: 'q5', kind: 'world', slot: 5, mode: 'hardcore', modeName: 'Хардкор', modeText: 'Одна жизнь, сложность «Сложная».', title: 'Хардкор: дракон', text: 'Классика: победи дракона на одной жизни. Мир создаётся в хардкоре, читы и смена режима заблокированы.', progress: 0, goal: 1, reward: 100, tier: 'mythic', challenge: true, rules: { hardcore: true, maxMinutes: 240 }, pack: { id: 'vorda-survival', name: 'VORDA Выживание' }, claimed: !!st.quests.q5 },
    // как на скриншоте владельца 27.11: каталог пишет «1 разорителей» — мост склоняет (logic/ruCount)
    { id: 'q6', title: 'Победи 1 разорителей', progress: 1, goal: 1, reward: 7, tier: 'rare', category: 'combat', claimed: !!st.quests.q6 },
    { id: 'q7', title: 'Сделай 16 фонарей', progress: 13, goal: 16, reward: 3, tier: 'common', category: 'craft', claimed: !!st.quests.q7 },
    { id: 'q8', title: 'Победи 3 ведьм', progress: 1, goal: 3, reward: 7, tier: 'rare', category: 'combat', claimed: !!st.quests.q8 },
  ],
  quest_claim: ({ id }) => {
    const q = (shopMock.quests_board(undefined) as Quest[]).find((x) => x.id === id);
    if (!q || q.progress < q.goal) return { ok: false, message: 'Задание ещё не выполнено.' };
    if (st.quests[id]) return { ok: true, reward: 0, message: 'Награда уже получена.' };
    st.quests[id] = true;
    credit(0, q.reward, 'quest', `Задание: ${q.title}`);
    commit();
    return { ok: true, reward: q.reward, capped: !!q.tierReward && q.reward < q.tierReward };
  },
  // Испытания на серверах VORDA (сервер на проде): состояние недели — в localStorage мока; результат попытки
  // «присылает сервер» через mockChallengeFinish (mock.ts, challenge_start после игры)
  // 28.11: мок отдаёт ответ в формате сайта (site/lib/challenges.mjs list: rewardThisWeek — запись о выплате или null,
  // best — число, caps — {cap, paid, left}) и пропускает его через тот же разбор, что и мост Tauri, — превью видит то же,
  // что игрок (раньше мок отдавал готовые числа, и «+[object Object]» на проде в превью не воспроизводился).
  challenges_list: () => {
    const paid = CH_ITEMS.filter((c) => ch(c.id).rewarded).reduce((a, c) => a + c.reward, 0);
    return challengeBoard({
      ok: true,
      enabled: true,
      server: 'challenges.playvorda.ru',
      week: CH_WEEK,
      caps: { cap: 40, paid, left: Math.max(0, 40 - paid) },
      items: CH_ITEMS.map((c) => {
        const me = ch(c.id);
        const top = board(c.id)[0];
        return { ...c, rank: 'time', rewardThisWeek: me.rewarded ? { status: 'paid', vords: c.reward } : null, best: me.bestMs ?? null, record: top ? { place: 1, timeMs: top.timeMs, nickname: top.nickname } : null };
      }),
    });
  },
  challenge_ticket: ({ challengeId }) => ({ ticket: 'vct_mock', attemptId: 'ca_' + challengeId + Date.now().toString(36), expiresAt: new Date(Date.now() + 60_000).toISOString(), server: 'challenges.playvorda.ru' }),
  // challenge_start живёт в mock.ts: ему нужен общий game-state мока
  challenge_start: () => {
    throw new Error('mock.ts');
  },
  challenge_current: () => null,
  // quest_start тоже в mock.ts (общий game-state мока)
  quest_start: () => {
    throw new Error('mock.ts');
  },
  quest_current: () => null,
  challenge_leaderboard: ({ id }) => {
    const rows = board(id);
    const top = rows.slice(0, 10).map((r, i) => ({ place: i + 1, nickname: r.nickname, timeMs: r.timeMs }));
    const mine = rows.findIndex((r) => r.me);
    return { top, me: mine >= 0 ? { place: mine + 1, timeMs: rows[mine].timeMs } : null };
  },
  profile_full: ({ id }) => {
    let acc: { nick?: string; avatar?: AvatarId; id?: string } | null = null;
    try {
      acc = JSON.parse(localStorage.getItem('vorda.mock.account') || 'null');
    } catch {
      /* нет хранилища */
    }
    const friend = id ? FRIENDS.find((f) => f.id === id) : null;
    const self = !friend;
    return {
      self,
      id: friend?.id ?? acc?.id ?? 'acc-guest',
      nick: friend?.nick ?? acc?.nick ?? 'Guest',
      avatar: friend?.avatar ?? acc?.avatar ?? 'traveler',
      avatarUrl: self ? st.avatarUrl : null,
      bannerUrl: self ? (st.bannerUrl ?? null) : null,
      // значки как с сайта (site/lib/profile-badges.mjs); у друга — свои
      badges: self ? MY_BADGES.filter((b) => b.id !== 'plus' || st.plus.active) : FRIEND_BADGES,
      showcase: self ? (st.showcase ?? []) : ['early', 'hours', 'campfire'],
      ...(self ? { progress: MY_PROGRESS } : {}),
      joinedAt: Date.now() - 214 * D,
      about: self ? st.about : 'Играю по вечерам, зовите в Immortal.',
      nickColor: self ? (st.nickColor ?? null) : null,
      plus: self ? st.plus : { active: false, endsAt: null, autoRenew: false },
      streak: { days: 4, best: 17 },
      achievements: [
        { id: 'first-login', title: 'Первый вход', text: 'Войди в лаунчер', done: true, progress: null },
        { id: 'install', title: 'Своя сборка', text: 'Установи сборку из каталога', done: true, progress: null },
        { id: 'friend', title: 'Вместе веселее', text: 'Добавь друга', done: true, progress: null },
        { id: 'invite', title: 'Заходи ко мне', text: 'Позови друга в свой мир через VORDA Link', done: false, progress: 0 },
        { id: 'look', title: 'Стилист', text: 'Собери образ в Мастерской', done: true, progress: null },
        { id: 'library-10', title: 'Коллекционер', text: 'Собери 10 сборок в библиотеке', done: false, progress: 0.6 },
        { id: 'streak-7', title: 'Костёр не гаснет', text: 'Играй 7 дней подряд', done: false, progress: 4 / 7 },
        { id: 'crash-doctor', title: 'Механик', text: 'Почини сборку с VORDA AI', done: false, progress: null },
      ],
      playtime: [
        { packId: 'cf:edenium', packName: 'Edenium', seconds: 41 * 3600 + 1200, lastAt: Date.now() - 3 * 3600_000 },
        { packId: 'cf:rlcraft', packName: 'RLCraft', seconds: 17 * 3600, lastAt: Date.now() - 2 * D },
        { packId: 'mr:avaloria', packName: 'Avaloria', seconds: 6 * 3600 + 900, lastAt: Date.now() - 5 * D },
        { packId: 'cf:immortal', packName: 'Immortal', seconds: 2 * 3600, lastAt: Date.now() - 9 * D },
        { packId: 'cf:sevtech', packName: 'SevTech: Ages', seconds: 1500, lastAt: Date.now() - 20 * D },
      ],
      friends: FRIENDS.map((f) => ({ id: f.id, nick: f.nick, avatar: f.avatar })),
      passport: { hours: 67, km: 184, mined: 21450, mobKills: 3120, deaths: 41, bosses: ['dragon', 'wither'] },
      banned: null,
    };
  },
  profile_update: ({ about }) => {
    st.about = about.replace(/[\u0000-\u001f\u007f]/g, ' ').trim().slice(0, 160);
    commit();
    return { ok: true };
  },
  profile_avatar_upload: async ({ image }) => {
    await wait(600);
    if (!/^data:image\/png;base64,/.test(image)) return { ok: false, message: 'Подходит только PNG.' };
    if (image.length > 400_000) return { ok: false, message: 'Картинка больше 300 КБ после обрезки. Попробуй другую.' };
    st.avatarUrl = image;
    commit();
    return { ok: true, url: image };
  },
  profile_avatar_remove: () => {
    st.avatarUrl = null;
    commit();
  },
  profile_banner_upload: async ({ image }) => {
    await wait(600);
    if (!/^data:image\/png;base64,/.test(image)) return { ok: false, message: 'Подходит только PNG.' };
    if (image.length > 1_100_000) return { ok: false, message: 'Картинка больше 800 КБ после обрезки. Попробуй другую.' };
    st.bannerUrl = image;
    commit();
    return { ok: true, url: image };
  },
  profile_public_get: () => ({ visible: st.publicProfile !== false }),
  profile_public_set: async ({ visible }) => {
    await wait(200);
    st.publicProfile = visible;
    commit();
    return { ok: true };
  },
  profile_badges_showcase: async ({ showcase }) => {
    await wait(200);
    const own = new Set(MY_BADGES.map((b) => b.id));
    if (showcase.length > 5 || showcase.some((x) => !own.has(x))) return { ok: false, message: 'Выбери до 5 своих значков.' };
    st.showcase = showcase;
    commit();
    return { ok: true };
  },
  profile_banner_remove: () => {
    st.bannerUrl = null;
    commit();
  },
  streak_get: () => ({ days: 4, best: 17, logs: st.logs ?? 1, lastDay: new Date(Date.now() - 86_400_000 + 3 * 3600_000).toISOString().slice(0, 10), today: false }),
  streak_wood: async ({ userId }) => {
    await wait(300);
    const k = 'wood:' + userId + ':' + new Date().toISOString().slice(0, 10);
    if (load(k, false)) return { ok: false, message: 'Сегодня ты уже подкидывал дров этому другу.' };
    save(k, true);
    return { ok: true, message: 'Полено у друга в костре — пропуск дня ему не страшен.' };
  },
  profile_nick_color: ({ color }) => {
    if (color && !st.plus.active) return { ok: false, message: 'Цвет ника — для VORDA+.' };
    // как сайт (site/lib/badges.mjs cleanNickColor): только hex из палитры
    const SITE_NICK = ['#8ff5ae', '#5ee2ff', '#7aa2ff', '#c9a6ff', '#ff8fcf', '#ff9b4a', '#ffcb45', '#ff5468'];
    if (color && !SITE_NICK.includes(color.toLowerCase())) return { ok: false, message: 'Выбери цвет из палитры.' };
    st.nickColor = color;
    commit();
    return { ok: true };
  },
  referrals_get: () => ({
    code: 'GUEST29',
    link: 'https://playvorda.ru/r/GUEST29',
    counted: 2,
    canApply: !st.referral,
    applied: st.referral,
    applyUntil: new Date(Date.now() + 9 * D).toISOString(),
    friends: [
      { nick: 'Pixel_Masha', status: 'qualified', minutes: 180, needMinutes: 180, days: 2, needDays: 2, until: null, review: null },
      { nick: 'DimaBuilds', status: 'pending', minutes: 112, needMinutes: 180, days: 1, needDays: 2, until: new Date(Date.now() + 4 * D).toISOString(), review: null },
      { nick: 'Kotletka', status: 'qualified', minutes: 180, needMinutes: 180, days: 3, needDays: 2, until: null, review: null },
      { nick: 'Brat_Sanya', status: 'review', minutes: 180, needMinutes: 180, days: 2, needDays: 2, until: null, review: 'Тот же компьютер, что у тебя' },
      { nick: 'Volna', status: 'expired', minutes: 35, needMinutes: 180, days: 1, needDays: 2, until: null, review: null },
    ],
    rules: { hours: 3, days: 7, minDays: 2, friendVords: 50, inviterVords: 50 },
    earned: { vords: 100, share: 12 },
    mine: st.referral ? { status: 'pending', kind: 'friend', label: null, progress: { minutes: 40, needMinutes: 180, days: 1, needDays: 2, until: new Date(Date.now() + 6 * D).toISOString() } } : null,
  }),
  referral_apply: async ({ code }) => {
    await wait(400);
    if (st.referral) return { ok: false, message: 'Код уже применён.' };
    if (code.trim().toUpperCase() !== 'VORDA') return { ok: false, message: 'Такого кода нет. Проверь буквы.' };
    st.referral = 'VORDA';
    commit();
    return { ok: true, message: 'Код принят. 50 бонусных вордов придут, когда наиграешь 3 ч за первые 7 дней.' };
  },
  creators_get: async () => {
    await wait(250);
    return st.creator ?? { ...creatorBlank(), status: null };
  },
  creator_apply: async ({ channels, about }) => {
    await wait(500);
    const ok = channels.map((c) => c.trim()).filter(Boolean);
    if (!ok.length) return { ok: false, message: 'Добавь от 1 до 6 ссылок на каналы.' };
    const bad = ok.find((c) => !/^https?:\/\/(www\.|m\.)?(youtube\.com|youtu\.be|tiktok\.com|vk\.com|vkvideo\.ru|twitch\.tv)\//i.test(c));
    if (bad) return { ok: false, message: `Не похоже на ссылку на канал YouTube, TikTok, VK Видео или Twitch: ${bad.slice(0, 80)}` };
    st.creator = { ...creatorBlank(), status: 'pending', channels: ok.map((url) => ({ platform: platformOf(url), url })) };
    void about;
    commit();
    // мок: команда «одобряет» через 3 с
    setTimeout(() => {
      if (st.creator?.status !== 'pending') return;
      st.creator = { ...st.creator, status: 'approved', code: 'GUEST29', link: 'https://playvorda.ru/r/GUEST29' };
      commit();
    }, 3000);
    return { ok: true, creator: st.creator };
  },
  creator_video_add: async ({ url }) => {
    await wait(400);
    const c = st.creator;
    if (c?.status !== 'approved') return { ok: false, message: 'Ролики можно добавлять после одобрения заявки.' };
    if (!/^https?:\/\/(www\.|m\.)?(youtube\.com\/(watch|shorts)|youtu\.be|tiktok\.com\/@[^/]+\/video|vk\.com\/(video|clip)|vkvideo\.ru\/(video|clip)|twitch\.tv\/videos)/i.test(url.trim()))
      return { ok: false, message: 'Нужна ссылка на ролик YouTube, TikTok, VK Видео или Twitch.' };
    if (c.videos.some((v) => v.url === url.trim())) return { ok: false, message: 'Этот ролик уже добавлен в программу.' };
    const v: S.CreatorVideo = { id: 'v' + Date.now(), platform: platformOf(url), url: url.trim(), title: null, status: 'pending', views: 0, viewsAt: null, viewsSource: null, linkOk: null, holdUntil: null, settled: false, earned: 0, note: null, createdAt: new Date().toISOString() };
    st.creator = { ...c, videos: [v, ...c.videos] };
    commit();
    return { ok: true, creator: st.creator };
  },
  creator_video_remove: async ({ id }) => {
    await wait(250);
    const c = st.creator;
    if (!c) return { ok: false, message: 'Нет заявки.' };
    const v = c.videos.find((x) => x.id === id);
    if (!v || (v.status !== 'pending' && v.status !== 'rejected')) return { ok: false, message: 'Убрать можно только ролик, который ещё не одобрен.' };
    st.creator = { ...c, videos: c.videos.filter((x) => x.id !== id) };
    commit();
    return { ok: true, creator: st.creator };
  },
  creator_payout: async ({ amount, method }) => {
    await wait(400);
    const c = st.creator;
    if (c?.status !== 'approved') return { ok: false, message: 'Выплаты — только для одобренных авторов.' };
    if (!Number.isInteger(amount) || amount < 1) return { ok: false, message: 'Сумма — целое число рублей.' };
    if (method === 'money' && amount < c.terms.minPayout) return { ok: false, message: `Деньгами — от ${c.terms.minPayout} ₽.` };
    if (c.payouts.some((p) => p.status === 'requested')) return { ok: false, message: 'Уже есть заявка на выплату — дождись её.' };
    if (amount > c.balance.available) return { ok: false, message: 'На балансе меньше, чем ты просишь.' };
    const p: S.CreatorPayout = { id: 'p' + Date.now(), amount, method, vords: method === 'vords' ? Math.floor((amount * (100 + c.terms.vordsBonus)) / 100) : null, status: 'requested', note: null, requestedAt: new Date().toISOString(), doneAt: null };
    st.creator = { ...c, payouts: [p, ...c.payouts], balance: { ...c.balance, available: c.balance.available - amount, requested: c.balance.requested + amount } };
    commit();
    return { ok: true, creator: st.creator };
  },
  creator_payout_cancel: async ({ id }) => {
    await wait(250);
    const c = st.creator;
    const p = c?.payouts.find((x) => x.id === id && x.status === 'requested');
    if (!c || !p) return { ok: false, message: 'Эту заявку уже не отменить.' };
    st.creator = { ...c, payouts: c.payouts.map((x) => (x.id === id ? { ...x, status: 'canceled' as const, doneAt: new Date().toISOString() } : x)), balance: { ...c.balance, available: c.balance.available + p.amount, requested: c.balance.requested - p.amount } };
    commit();
    return { ok: true, creator: st.creator };
  },
};
