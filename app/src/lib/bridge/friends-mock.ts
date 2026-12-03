// Мок «Друзей» v2 (04.12): 120+ друзей для проверки списка, лента друзей страницами и «Попросить приглашение».
// Только браузерный мок (npm run dev): в Tauri не грузится. Правила — как у сайта (site/lib/friends-feed.mjs).
import type { AvatarId, CmdArgs, CmdResult, FeedItem, FeedReaction, Friend, InviteAsk } from './types';
import { FRIENDS } from './mock-data';

const AV: AvatarId[] = ['traveler', 'knight', 'mage', 'fox', 'creeper', 'ender'];
const NICKS = ['Lisa_fox', 'timka', 'MaxGG', 'Petya_K', 'Nastya_Bee', 'Gleb_Craft', 'Egorka', 'Sanya_Krot', 'Danya_play', 'KseniaMoon', 'Kira_mur', 'Dimon4ik', 'vovan_pro', 'sonya_k', 'Artemka2010', 'Oleg_Snow', 'Roma_Builder', 'Katya_meow', 'Ilyuha', 'Timur_K', 'Polinka', 'Stas_Off', 'Yarik', 'Alina_rose', 'Fedya_PvP', 'Matvey_go', 'Lyoha228', 'Vlad_Miner', 'Denchik', 'Masha_kuku', 'Nikita_TNT', 'Kostya_Pro', 'Lera_kot', 'Sergo', 'Anya_pixel', 'Zhenya_X'];
const ACT = ['В Мастерской', 'Выбирает сборку', 'В лаунчере', 'Смотрит миры', 'В профиле'];
const PACKS: [string, string][] = [['immortal', 'Immortal'], ['aeronautics', 'All of Aeronautics'], ['avaloria', 'Avaloria'], ['wild-blood', 'Wild Blood']];
const H = 3600_000;

/** Детерминированная «случайность»: список одинаковый между перезагрузками */
const rnd = (n: number) => {
  const x = Math.sin(n * 9301 + 49297) * 233280;
  return x - Math.floor(x);
};
const t0 = Date.now();
export const MANY_FRIENDS: Friend[] = Array.from({ length: 118 }, (_, i): Friend => {
  const nick = i < NICKS.length ? NICKS[i] : `${NICKS[i % NICKS.length].replace(/[_0-9]+$/, '')}_${100 + i}`;
  const r = rnd(i + 1);
  const presence: Friend['presence'] = i < 6 ? 'playing' : i < 20 ? (r < 0.25 ? 'away' : 'online') : 'offline';
  const pack = PACKS[i % PACKS.length];
  return {
    id: 'm' + i,
    nick,
    avatar: AV[i % AV.length],
    presence,
    activity: presence === 'playing' ? `Играет в ${pack[1]}` : presence === 'offline' ? null : presence === 'away' ? 'Отошёл' : ACT[i % ACT.length],
    packId: presence === 'playing' ? pack[0] : null,
    joinable: presence === 'playing' && i % 2 === 0,
    lastSeen: presence === 'offline' ? t0 - Math.round((0.2 + r * 300) * H) : null,
  };
});
export const ALL_FRIENDS: Friend[] = [...FRIENDS, ...MANY_FRIENDS];

const pick = <V>(a: V[], n: number) => a[n % a.length];
const fr = (n: number) => {
  const f = pick(ALL_FRIENDS.filter((x) => x.presence !== 'offline' || x.id.startsWith('m')), n);
  return { id: f.id, nick: f.nick, avatar: f.avatar, avatarUrl: null };
};
const ITEMS: [string, string, string, string][] = [['pet', 'wisp-frost', 'Морозный дух', 'legendary'], ['wings', 'shop-rainbow-wings', 'Радужные крылья', 'epic'], ['cape', 'shop-starfall', 'Звездопад', 'epic'], ['aura', 'shop-campfire-sparks', 'Искры костра', 'rare']];
const CLIPS = ['Упал в лаву за два блока до портала', 'Третий босс на половине сердца', 'Первый полёт дирижабля', 'Ферма железа за 10 минут', 'Ночь на хардкоре'];
const reacts = new Map<string, { r: Partial<Record<FeedReaction, number>>; mine: FeedReaction[] }>();
/** 70 событий за двое суток: клипы, вещи, рекорды, открытые миры */
const FEED: FeedItem[] = Array.from({ length: 70 }, (_, i): FeedItem => {
  const kind = (['clip', 'item', 'rec', 'world', 'clip', 'item'] as const)[i % 6];
  const at = t0 - Math.round((i * 0.7 + rnd(i) * 0.5) * H) - 4 * 60_000;
  const base = { id: `${kind}:mock${i}`, kind, at, user: fr(i * 7 + 3), reactions: { fire: Math.round(rnd(i + 3) * 30), wow: Math.round(rnd(i + 5) * 9) }, mine: [] as FeedReaction[] };
  if (kind === 'clip') return { ...base, clip: { id: 'c' + i, title: pick(CLIPS, i), durationMs: 18_000 + Math.round(rnd(i) * 40_000), views: Math.round(rnd(i + 9) * 1800), pack: pick(PACKS, i)[1], url: null, poster: null } };
  if (kind === 'item') {
    const [slot, id, name, rarity] = pick(ITEMS, i);
    return { ...base, item: { key: `${slot}:${id}`, slot, id, name, rarity, source: 'shop' } };
  }
  if (kind === 'rec') return { ...base, record: { challengeId: 'one-block', title: i % 4 ? 'Один блок' : 'Паркур: первая трасса', rank: 'time', timeMs: 300_000 + Math.round(rnd(i) * 400_000), score: null, me: i % 3 ? { timeMs: 820_000, score: null } : null } };
  return { ...base, reactions: {}, world: { pack: pick(PACKS, i)[1], minecraft: '1.20.1', loader: 'forge', guests: 'any' } };
});

let asks: InviteAsk[] = [{ from: { id: 'm2', nick: 'MaxGG', avatar: 'fox', avatarUrl: null }, at: t0 - 60_000, expiresAt: t0 + 9 * 60_000 }];
const askedAt = new Map<string, number>();
const wait = (ms: number) => new Promise((r) => setTimeout(r, ms));

export const friendsMock = {
  friends_list: (): Friend[] => ALL_FRIENDS,
  friends_feed: async ({ before, kind, limit }: CmdArgs<'friends_feed'>): Promise<CmdResult<'friends_feed'>> => {
    await wait(260);
    const n = Math.max(1, Math.min(30, limit ?? 20));
    const from = before ? Number(before) : Infinity;
    const list = FEED.filter((x) => x.at < from && (!kind || kind === 'all' || x.kind === kind)).map((x) => ({ ...x, ...(reacts.get(x.id) ? { reactions: reacts.get(x.id)!.r, mine: reacts.get(x.id)!.mine } : {}) }));
    const items = list.slice(0, n);
    return { items, next: list.length > n ? String(items[items.length - 1].at) : null };
  },
  feed_react: ({ id, kind, on }: CmdArgs<'feed_react'>): CmdResult<'feed_react'> => {
    const cur = reacts.get(id) ?? { r: { ...(FEED.find((x) => x.id === id)?.reactions ?? {}) }, mine: [] };
    const has = cur.mine.includes(kind);
    if (on && !has) (cur.mine.push(kind), (cur.r[kind] = (cur.r[kind] ?? 0) + 1));
    if (!on && has) ((cur.mine = cur.mine.filter((k) => k !== kind)), (cur.r[kind] = Math.max(0, (cur.r[kind] ?? 1) - 1)));
    reacts.set(id, cur);
    return { reactions: cur.r, mine: cur.mine };
  },
  invite_ask: async ({ friendId }: CmdArgs<'invite_ask'>): Promise<CmdResult<'invite_ask'>> => {
    await wait(200);
    const last = askedAt.get(friendId) ?? 0;
    if (Date.now() - last < 120_000) return { ok: false, message: `Уже попросили — можно снова через ${Math.ceil((last + 120_000 - Date.now()) / 1000)} с.` };
    askedAt.set(friendId, Date.now());
    return { ok: true };
  },
  invite_ask_dismiss: ({ friendId }: CmdArgs<'invite_ask_dismiss'>): void => {
    asks = asks.filter((a) => a.from.id !== friendId);
  },
};
/** Просьбы, которые «уже пришли» при старте мока (их выдаёт событие 'invite-ask') */
export const mockAsks = () => asks;
