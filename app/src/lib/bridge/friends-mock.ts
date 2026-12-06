// Мок «Друзей» v2 (04.12): 120+ друзей для проверки списка, лента друзей страницами и «Попросить приглашение».
// Только браузерный мок (npm run dev): в Tauri не грузится. Правила — как у сайта (site/lib/friends-feed.mjs).
import type { AvatarId, CmdArgs, CmdResult, FeedItem, FeedReaction, Friend, FriendCardInfo, FriendProfile, InviteAsk, SkinRef, WallComment, WornItem } from './types';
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
// ?mockFriends=2 или localStorage vorda.mock.friends=2 — проверить экран, когда друзей мало (скриншот владельца 06.12: два друга не в сети)
const FEW = typeof location === 'undefined' ? 0 : Number(new URLSearchParams(location.search).get('mockFriends') || localStorage.getItem('vorda.mock.friends')) || 0;
export const ALL_FRIENDS: Friend[] = FEW ? [...FRIENDS, ...MANY_FRIENDS].filter((f) => f.presence === 'offline').slice(0, FEW) : [...FRIENDS, ...MANY_FRIENDS];

const pick = <V>(a: V[], n: number) => a[n % a.length];
const fr = (n: number) => {
  const f = pick([...FRIENDS, ...MANY_FRIENDS].filter((x) => x.presence !== 'offline' || x.id.startsWith('m')), n);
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

/* ---------- карточки, профиль, стена (06.12) ---------- */
const LOOKS = ['courier', 'deep', 'dj', 'frost', 'gardener', 'graffiti', 'nomad', 'north', 'pixel', 'polar', 'ranger', 'runeguard', 'runner', 'samurai', 'skater', 'starmage', 'waves'];
// мок: у каждого друга свой скин из проекта (как будто сайт отдал его хеш); у некоторых — объёмная причёска Skin+
const SP_HAIR = ['hair-starmane', 'hair-mohawk', 'hair-ponytail', 'hair-curls', 'hair-topknot', 'hair-frost'];
const skinOfMock = (id: string): SkinRef | null => {
  let h = 0;
  for (const c of id) h = (h * 31 + c.charCodeAt(0)) >>> 0;
  if (h % 9 === 8) return null; // скин по умолчанию
  const url = h % 6 === 5 ? '/skins/explorer.png' : `/skinplus/looks/look-${LOOKS[h % LOOKS.length]}.png`;
  return { key: 'mock:' + url, url, slim: h % 2 === 0, skinplus: h % 3 === 1 ? { v: 1, hair: SP_HAIR[h % SP_HAIR.length], ...(h % 5 === 0 ? { acc: ['acc-headphones'] } : {}) } : null };
};
const WEAR: WornItem[] = [
  { slot: 'wings', id: 'shop-rainbow-wings', name: 'Радужные крылья', rarity: 'epic' },
  { slot: 'pet', id: 'wisp-frost', name: 'Морозный дух', rarity: 'legendary' },
  { slot: 'cape', id: 'shop-starfall', name: 'Звездопад', rarity: 'epic' },
  { slot: 'aura', id: 'shop-campfire-sparks', name: 'Искры костра', rarity: 'rare' },
  { slot: 'emote', id: 'point-step', name: 'Тыц-тыц', rarity: 'rare' },
];
const BADGE_IDS = ['early', 'hours', 'friends', 'challenger', 'stylist', 'campfire', 'winter2026'];
function cardOf(f: Friend, i: number): FriendCardInfo {
  const r = rnd(i + 11);
  const worn = WEAR.filter((_, k) => rnd(i * 7 + k) > 0.55).slice(0, 4);
  return { id: f.id, level: r < 0.12 ? null : Math.round(r * 26), worn, badges: BADGE_IDS.filter((_, k) => rnd(i * 3 + k) > 0.7).slice(0, 3).map((id) => ({ id, rarity: id === 'early' ? 'legendary' : 'rare' })), fav: r > 0.2 ? { name: pick(PACKS, i)[1], hours: Math.round(r * 120) } : null, skin: skinOfMock(f.id) };
}
const wall = new Map<string, WallComment[]>();
const wallFor = (nick: string) => {
  if (!wall.has(nick)) {
    const t = Date.now();
    wall.set(nick, [
      { id: 'c1', text: 'Спасибо за вчерашний рейд, завтра в 19:00 снова?', at: t - 12 * 60_000, author: 'MaxGG', avatar: '/avatars/fox.svg', mine: false, canDelete: false },
      { id: 'c2', text: 'Крылья — огонь. Где взял?', at: t - 2 * H, author: 'Kira_mur', avatar: '/avatars/mage.svg', mine: false, canDelete: false },
      { id: 'c3', text: 'Ну ты ****, опять обогнал меня в паркуре', at: t - 3 * 24 * H, author: 'Dimon4ik', avatar: '/avatars/creeper.svg', mine: false, canDelete: false },
    ]);
  }
  return wall.get(nick)!;
};

export const friendsMock = {
  skin_publish: async (b: CmdArgs<'skin_publish'>): Promise<CmdResult<'skin_publish'>> => (b ? { hash: 'mock' } : null),
  friends_cards: async (): Promise<FriendCardInfo[]> => {
    await wait(180);
    return ALL_FRIENDS.map(cardOf);
  },
  friend_profile: async ({ id }: CmdArgs<'friend_profile'>): Promise<FriendProfile> => {
    await wait(220);
    const self = id === 'me' || !ALL_FRIENDS.some((f) => f.id === id);
    const i = Math.max(0, ALL_FRIENDS.findIndex((f) => f.id === id));
    const f = ALL_FRIENDS[i];
    const c = cardOf(f, i);
    return {
      self,
      user: self ? { id, nick: 'Tester', avatar: 'traveler', avatarUrl: null, mcName: null, mcType: 'offline', since: t0 - 90 * 24 * H } : { id: f.id, nick: f.nick, avatar: f.avatar, avatarUrl: null, mcName: f.playingAs?.name ?? null, mcType: f.playingAs?.kind ?? null, since: t0 - 200 * 24 * H },
      level: { level: c.level ?? 3, levels: 30, season: 'Зима' },
      worn: self ? WEAR.slice(0, 3) : c.worn.length ? c.worn : WEAR.slice(1, 3),
      owned: 27,
      badges: { showcase: BADGE_IDS.slice(0, 4), items: BADGE_IDS.slice(0, 6).map((bid, k) => ({ id: bid, rarity: k ? 'rare' : 'legendary' })) },
      packs: PACKS.slice(0, 3).map(([pid, name], k) => ({ id: pid, name, hours: [112, 61, 28][k] })),
      totalHours: 214,
      challenges: [
        { id: 'one-block', title: 'Один блок', rank: 'time', timeMs: 298_200, score: null, me: self ? null : { timeMs: 820_000, score: null } },
        { id: 'parkour-1', title: 'Паркур: первая трасса', rank: 'time', timeMs: 72_900, score: null, me: self ? null : { timeMs: 90_400, score: null } },
        { id: 'dragon', title: 'Эндер-дракон на время', rank: 'time', timeMs: 1_100_500, score: null, me: null },
      ],
      challengesDone: 9,
      together: self ? null : { games: 18, last: t0 - 26 * H, pack: 'Immortal' },
      wall: { canWrite: true, why: null },
      skin: self ? { key: 'mock:/skins/arcanist.png', url: '/skins/arcanist.png', slim: false, skinplus: null } : c.skin,
    };
  },
  wall_list: async ({ nick }: CmdArgs<'wall_list'>): Promise<CmdResult<'wall_list'>> => {
    await wait(160);
    const items = wallFor(nick);
    return { items: items.map((x) => ({ ...x })), total: items.length, more: false, canWrite: true, why: null };
  },
  wall_post: async ({ nick, text }: CmdArgs<'wall_post'>): Promise<CmdResult<'wall_post'>> => {
    await wait(200);
    const t = text.trim();
    if (!t) return { ok: false, message: 'Напиши комментарий.' };
    if (/https?:\/\//.test(t)) return { ok: false, message: 'Ссылки в комментариях нельзя — только на playvorda.ru.' };
    const c: WallComment = { id: 'c' + Date.now(), text: t.replace(/сука|бля/gi, (w) => '*'.repeat(w.length)), at: Date.now(), author: 'Tester', avatar: '/avatars/traveler.svg', mine: true, canDelete: true };
    wallFor(nick).unshift(c);
    return { ok: true, comment: c };
  },
  wall_delete: ({ nick, id }: CmdArgs<'wall_delete'>): void => {
    wall.set(nick, wallFor(nick).filter((x) => x.id !== id));
  },
  wall_report: async (): Promise<void> => {
    await wait(150);
  },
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
