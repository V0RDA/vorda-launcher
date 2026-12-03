// Мок монетизации для браузера: Battle Pass на 7-м уровне, наборы, подарки. На сайт ничего не уходит.
// Уровни повторяют site/lib/battle-pass.mjs (TIERS), наборы — site/public/shared/bundles.mjs.
import type * as M from './monetize';
import catalog from '../workshop/catalog.json';

type Handlers = { [K in keyof M.MonetizeCommands]: (a: M.MonetizeCommands[K][0]) => Promise<M.MonetizeCommands[K][1]> };
const rows = (catalog as unknown as { rows: [string, string, string, string, string, string, string, Record<string, unknown>?][] }).rows;
const row = (key: string) => rows.find((r) => r[0] + ':' + r[1] === key);
const price = (key: string) => {
  const x = row(key)?.[7] as { price?: number } | undefined;
  return x?.price ?? 20;
};
const SLOT: Record<string, string> = { graffiti: 'Граффити', cape: 'Плащ', aura: 'Аура', wings: 'Крылья', pet: 'Питомец' };
// граффити нет в catalog.json Мастерской (у них свой каталог public/graffiti) — имена как на сайте (cosmetics.mjs),
// иначе превью показывало «graffiti:graffiti-bro» на 5-м уровне
const GRAFFITI: Record<string, string> = { 'graffiti:graffiti-bro': 'Бро', 'graffiti:graffiti-hype': 'Хайп', 'graffiti:graffiti-cat-vibe': 'Кот на вайбе', 'graffiti:graffiti-capybara': 'Капибара', 'graffiti:graffiti-king': 'Король района' };
const item = (key: string): M.PassReward => {
  const r = row(key);
  const slot = r?.[0] ?? key.split(':')[0];
  const name = r?.[2] ?? GRAFFITI[key] ?? key;
  return { kind: 'workshop_item', amount: 1, item: key, slot, id: r?.[1] ?? key.split(':')[1], rarity: r?.[3] ?? 'rare', name, title: `${SLOT[slot] ?? 'Вещь'} «${name}»` };
};
const FREE: Record<number, string> = { 5: 'graffiti:graffiti-bro', 10: 'cape:pass-frost-cape', 15: 'pet:penguin-snow', 20: 'wings:pass-snow-crystals', 25: 'graffiti:graffiti-cat-vibe', 30: 'cape:pass-winter-aurora' };
const PLUS: Record<number, string> = { 5: 'graffiti:graffiti-hype', 10: 'cape:pass-plus-constellation', 15: 'pet:wolf-ice', 20: 'cape:pass-plus-starfrost', 25: 'pet:wisp-frost', 30: 'wings:pass-plus-polar-wings' };
const TIERS: M.PassTier[] = Array.from({ length: 30 }, (_, i) => {
  const lv = i + 1, b = lv < 10 ? 3 : lv < 20 ? 5 : 8, p = lv < 10 ? 2 : lv < 20 ? 3 : 5;
  return {
    level: lv,
    free: FREE[lv] ? item(FREE[lv]) : { kind: 'vordy', amount: b, title: `${b} бонусных вордов` },
    plus: PLUS[lv] ? item(PLUS[lv]) : { kind: 'vordy_paid', amount: p, title: `${p} вордов` },
  };
});

// ?plus=1 — игрок с оплаченной VORDA+ (экран «Задания» → «Тропа сезона», вариант концепта «С подпиской»)
const plusMock = typeof location !== 'undefined' && new URLSearchParams(location.search).get('plus') === '1';
const claimed = new Set<string>(['free:1', 'free:2', 'free:3', 'free:4', 'free:5', 'free:6', 'free:7', 'free:8', 'free:9', 'free:10', 'free:11', ...(plusMock ? ['plus:1', 'plus:2', 'plus:3', 'plus:4', 'plus:5', 'plus:6', 'plus:7', 'plus:8', 'plus:9', 'plus:10', 'plus:11'] : [])]);
const sent: M.Gift[] = [];
const view = (): M.PassView => {
  const level = 14, plusPaid = plusMock;
  return {
    season: { id: 'winter-2026', title: 'Зима', start: '2026-11-30T21:00:00.000Z', end: '2027-01-15T21:00:00.000Z', claimUntil: '2027-01-22T21:00:00.000Z' },
    state: 'live', xp: 14640, level, xpPerLevel: 1000, levels: 30, xpBoost: plusPaid ? 20 : 0, plus: plusPaid, plusPaid, claimed: [...claimed],
    ready: TIERS.filter((t) => t.level <= level).reduce((n, t) => n + (claimed.has('free:' + t.level) ? 0 : 1) + (plusPaid && !claimed.has('plus:' + t.level) ? 1 : 0), 0),
    waiting: plusPaid ? 0 : TIERS.filter((t) => t.level <= level && !claimed.has('plus:' + t.level)).length,
    breakdown: { quests: 6650, play: 4200, advent: 400, duo: 1630, trials: 300 }, weekXp: 4700,
    friends: [{ nickname: 'Lisa_fox', mcName: 'Lisa_fox', level: 16 }, { nickname: 'MaxGG', mcName: 'MaxGG', level: 12 }, { nickname: 'Sanya_Krot', mcName: 'Sanya_Krot', level: 19 }, { nickname: 'timka', mcName: 'timka', level: 9 }],
    sources: { quest: { common: 250, rare: 400, epic: 650, legendary: 1000, mythic: 1500 }, playDay: 200, adventDay: 100, duo: 1230, trialFinish: 300, trialTop: 700 },
    tiers: TIERS,
  };
};
const BUNDLES: [string, string, string, string, string[]][] = [
  ['starwalker', 'Звёздный путник', 'Плащ-звездопад, полярный венец, поза чемпиона и алмазная корона на стену.', 'amethyst', ['cape:shop-starfall', 'aura:shop-polar-crown', 'emote:champion', 'graffiti:graffiti-diamond-crown']],
  ['void', 'Дитя пустоты', 'Крылья пустоты, эндер-глитч, возрождение и граффити «Демонесса».', 'void', ['wings:shop-void-wings', 'emote:ender-glitch', 'emote:respawn', 'graffiti:graffiti-demon']],
  ['warrior', 'Воин', 'Четыре боевых приёма и граффити «Король района».', 'steel', ['emote:blade-flurry', 'emote:heavy-cleave', 'emote:parry-riposte', 'emote:shield-guard', 'graffiti:graffiti-king']],
];
const bought = new Set<string>();

let monthlyTaken = false;
const style: { frame: string | null; bg: string | null } = { frame: null, bg: null };
export const monetizeMock: Handlers = {
  perks_get: async () => ({ plus: false, plusPaid: false, monthly: { month: '2026-12', item: 'wings:plus-month-2026-12', slot: 'wings', id: 'plus-month-2026-12', name: 'Крылья северного сияния', rarity: 'legendary', claimed: monthlyTaken, until: '2026-12-31T21:00:00.000Z' } }),
  plus_monthly_claim: async () => ((monthlyTaken = true), { ok: true, name: 'Крылья северного сияния' }),
  pass_get: async () => view(),
  pass_claim: async ({ level, track }) => {
    if (track === 'plus' && !plusMock) return { ok: false, code: 'plus', message: 'Эта награда — для VORDA+.' };
    if (level > 14) return { ok: false, code: 'level', message: `Нужен уровень ${level}.` };
    claimed.add(`${track}:${level}`);
    return { ok: true, data: { level, track, duplicate: false, reward: TIERS[level - 1][track] } };
  },
  pass_claim_all: async () => {
    const out: M.PassClaimed[] = [];
    for (const t of TIERS) for (const track of plusMock ? (['free', 'plus'] as const) : (['free'] as const)) if (t.level <= 14 && !claimed.has(track + ':' + t.level)) (claimed.add(track + ':' + t.level), out.push({ level: t.level, track, duplicate: false, reward: t[track] }));
    return { ok: true, data: { claimed: out } };
  },
  bundles_get: async () => ({
    shop: true, discount: 25,
    items: BUNDLES.map(([id, name, about, tone, keys]) => {
      const items = keys.map((k) => ({ key: k, slot: k.split(':')[0], id: k.split(':')[1], name: row(k)?.[2] ?? k, rarity: row(k)?.[3] ?? 'rare', price: price(k), owned: bought.has(k) }));
      const full = items.reduce((s, i) => s + i.price, 0), miss = items.filter((i) => !i.owned).reduce((s, i) => s + i.price, 0);
      return { id, name, about, tone, discount: 25, items, full, price: Math.ceil(full * 0.75), missingFull: miss, missingPrice: Math.ceil(miss * 0.75), complete: miss === 0 };
    }),
  }),
  bundle_buy: async ({ id }) => {
    const b = BUNDLES.find((x) => x[0] === id);
    if (!b) return { ok: false, code: 'error', message: 'Такого набора нет.' };
    for (const k of b[4]) bought.add(k);
    return { ok: true, items: b[4] };
  },
  gifts_get: async () => ({
    sent: [...sent],
    received: [{ id: 'g0', kind: 'vords', item: null, vords: 50, note: 'С наступающим!', status: 'sent', createdAt: new Date(Date.now() - 864e5).toISOString(), title: '50 вордов', from: 'Lisa' }],
    limits: { plusGift: null, plusDays: 3, plusAccountDays: 7, giftsLeftToday: 5 - sent.length, vordsLeftMonth: 1000, friendDays: 3, perDay: 5, vordsMin: 10, vordsMax: 500, vordsMonthOut: 1000, noteMax: 120 },
    giftable: rows.filter((r) => (r[7] as { src?: string } | undefined)?.src === 'shop' && r[0] !== 'skin').map((r) => r[0] + ':' + r[1]),
  }),
  gift_send: async (a) => {
    if (sent.length >= 5) return { ok: false, code: 'limit_day', message: 'Сегодня ты уже подарил 5 подарков — следующий завтра.' };
    const g: M.Gift = { id: 'g' + Date.now(), kind: a.item ? 'item' : a.plusDays ? 'plus' : 'vords', item: a.item ?? null, vords: a.vords ?? null, note: a.note ?? null, status: 'sent', createdAt: new Date().toISOString(), title: a.item ? (row(a.item)?.[2] ?? a.item) : a.plusDays ? `${a.plusDays} дня VORDA+` : `${a.vords} вордов`, to: a.to };
    sent.unshift(g);
    return { ok: true, gift: g, duplicate: false };
  },
  plus_style_get: async () => ({ frame: style.frame, bg: style.bg, frames: [{ id: 'aurora', name: 'Северное сияние', colors: ['#5ee2ff', '#7bff8a', '#b685ff', '#5ee2ff'] }, { id: 'ember', name: 'Угли костра', colors: ['#ffcb45', '#ff7a2e', '#ff3d3d', '#ffcb45'] }, { id: 'frost', name: 'Иней', colors: ['#ffffff', '#a8e6ff', '#5ab0e6', '#ffffff'] }, { id: 'void', name: 'Пустота', colors: ['#b685ff', '#2a0f5c', '#ff3fd2', '#b685ff'] }, { id: 'gold', name: 'Золото VORDA+', colors: ['#fff0b3', '#ffd66b', '#f2a93b', '#fff0b3'] }], backgrounds: [{ id: 'aurora', name: 'Полярная ночь', colors: ['#06121f', '#0f3b45', '#1b1f4f', '#06121f'] }, { id: 'nebula', name: 'Туманность', colors: ['#120a24', '#3a1f5f', '#1b2a52', '#120a24'] }] }),
  plus_style_set: async (a) => (a.frame !== undefined && (style.frame = a.frame), a.bg !== undefined && (style.bg = a.bg), { ok: true }),
  refund_request: async ({ purchase }) => ({ ok: true, number: purchase.replace(/-/g, '').slice(0, 8).toUpperCase() }),
};
