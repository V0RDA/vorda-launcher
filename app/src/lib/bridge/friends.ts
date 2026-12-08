// Друзья с сайта (lib/service.mjs, GET friends): разбор ответа и «в сети / играет». Чистые функции — friends.test.ts.
import type { FeedItem, FeedKind, FeedPage, FeedReaction, FriendCardInfo, FriendProfile, SkinRef, Invite, InviteAsk, Lobby, LobbyRoom, Presence, WallComment, WallPage, WornItem } from './types';
import { rememberAvatar } from '../state/avatars.svelte';

/** Загруженная аватарка из строки сайта (avatarUrl / avatar_url / fromAvatarUrl) → полная ссылка или null */
export function siteAvatarUrl(v: unknown): string | null {
  return typeof v === 'string' && /^\/api\/avatars\/[0-9a-f]{32}\.png$/.test(v) ? 'https://playvorda.ru' + v : null;
}
const memberAvatar = (m: Record<string, unknown>) => siteAvatarUrl(m.avatarUrl ?? m.avatar_url);

const ts = (iso: string | null | undefined) => (iso ? Date.parse(iso) || null : null);
/** Список из ответа GET friends: {items} (сайт сейчас), массив или {friends} (старые ответы). */
export function friendItems(r: { status?: number; data: unknown } | null): Record<string, unknown>[] {
  const d = r?.data as { items?: unknown; friends?: unknown } | unknown[] | null;
  const list = Array.isArray(d) ? d : Array.isArray(d?.items) ? d.items : Array.isArray(d?.friends) ? d.friends : [];
  return list.filter((x): x is Record<string, unknown> => !!x && typeof x === 'object');
}
/** Служебный экран лаунчера из presence_set (library, catalog, settings…), кроме «playing». */
const isScreen = (a: unknown) => typeof a === 'string' && a !== 'playing' && /^[a-z_:-]+$/.test(a.trim());
const SCREEN_RU: Record<string, string> = { home: 'На главной', settings: 'В настройках', packs: 'Выбирает сборку', catalog: 'Выбирает сборку', library: 'В библиотеке', friends: 'В друзьях', workshop: 'В Мастерской', wardrobe: 'В Мастерской', profile: 'В профиле', create: 'Создаёт мод в Genesis', worlds: 'Смотрит миры', servers: 'Смотрит серверы VORDA', server: 'На сервере 24/7', myserver: 'На сервере 24/7', instance: 'Настраивает сборку', museum: 'В Музее', discover: 'Ищет, во что поиграть', configurator: 'Собирает сборку', party: 'Ищет пати', studio: 'В Студии' };
/** 08.12: чем занят друг — по-русски для всех экранов (сайт отдаёт как прислал лаунчер: «library», «playing»…). */
export function activityLabel(a: unknown): string | null {
  if (typeof a !== 'string' || !a.trim() || a.trim() === 'playing') return null;
  const t = a.trim();
  return isScreen(t) ? (SCREEN_RU[t.split(/[:_-]/)[0]] ?? 'В лаунчере') : t;
}
/** В сети / играет: сайт даёт activity+activityAt (в игре) и lastSeen (последний запрос лаунчера); presence — если отдаст сам. */
export function presenceOf(f: Record<string, unknown>, now = Date.now()): Presence {
  if (['online', 'playing', 'away', 'offline'].includes(String(f.presence))) return f.presence as Presence;
  const act = ts(f.activityAt as string), seen = ts(f.lastSeen as string);
  // экран лаунчера (library, catalog…) — друг в сети, а не в игре; «playing» и «Играет в X» — в игре
  const screen = isScreen(f.activity);
  if (f.activity && act && now - act < 5 * 60_000) return screen ? 'online' : 'playing';
  if (seen && now - seen < 3 * 60_000) return 'online';
  return 'offline';
}

const AVATAR_IDS = ['traveler', 'knight', 'mage', 'fox', 'creeper', 'ender'];
/**
 * Лобби «Поиска пати» с сайта (GET lobbies → items): {ownerId, pack:{name,projectId,…}, size, members:[{id,nickname,avatar}]}.
 * Экран ждёт host/packName/slots и число members — без разбора первое же лобби (например, созданное в 1.x) роняло вкладку.
 */
/** Комната пати с сайта (lobbies/<id>) → вид экрана. */
export function lobbyRoomOf(x: Record<string, unknown>): LobbyRoom {
  const pack = (x.pack && typeof x.pack === 'object' ? x.pack : {}) as Record<string, unknown>;
  const s = (v: unknown) => (typeof v === 'string' ? v : v == null ? '' : String(v));
  return {
    id: s(x.id), title: s(x.title) || 'Пати', ownerId: s(x.ownerId), mine: !!x.mine, joined: !!x.joined,
    pack: { name: s(pack.name) || 'Сборка', minecraft: s(pack.minecraft), loader: s(pack.loader), logo: s(pack.logo), source: s(pack.source), projectId: s(pack.projectId), mods: Number(pack.mods) || 0 },
    mode: s(x.mode), size: Math.max(2, Number(x.size) || 4), tags: Array.isArray(x.tags) ? x.tags.map(s) : [], note: s(x.note), voice: !!x.voice,
    members: (Array.isArray(x.members) ? x.members : []).map((m: Record<string, unknown>) => (rememberAvatar(s(m.id), memberAvatar(m)), { id: s(m.id), nick: s(m.nickname ?? m.nick) || 'Игрок', avatar: AVATAR_IDS.includes(s(m.avatar)) ? s(m.avatar) : 'traveler', friend: !!m.friend })),
    messages: (Array.isArray(x.messages) ? x.messages : []).map((m: Record<string, unknown>) => ({ id: s(m.id), userId: s(m.userId ?? m.user_id), nick: s(m.nickname) || 'Игрок', text: s(m.text), at: s(m.createdAt ?? m.created_at) })),
  };
}

export function lobbyOf(x: Record<string, unknown>): Lobby | null {
  if (!x || typeof x !== 'object' || x.id == null) return null;
  if (x.host && typeof x.host === 'object' && typeof x.members === 'number') return x as unknown as Lobby; // уже в форме экрана
  const list = (Array.isArray(x.members) ? x.members : []).filter((m): m is Record<string, unknown> => !!m && typeof m === 'object');
  for (const m of list) rememberAvatar(String(m.id ?? ''), memberAvatar(m));
  const owner = list.find((m) => String(m.id) === String(x.ownerId)) ?? list[0] ?? {};
  const pack = (x.pack && typeof x.pack === 'object' ? x.pack : {}) as Record<string, unknown>;
  const slots = Math.max(2, Math.floor(Number(x.size ?? x.slots) || 4));
  return {
    id: String(x.id),
    title: String(x.title ?? 'Пати'),
    packId: String(pack.projectId ?? x.packId ?? ''),
    packName: String(pack.name ?? x.packName ?? 'Сборка'),
    host: {
      id: String(owner.id ?? x.ownerId ?? ''),
      nick: String(owner.nickname ?? owner.nick ?? 'Игрок'),
      avatar: (AVATAR_IDS.includes(String(owner.avatar)) ? owner.avatar : 'traveler') as Lobby['host']['avatar'],
    },
    slots,
    members: list.length,
    lang: 'any',
    voice: !!x.voice,
    note: typeof x.note === 'string' ? x.note : '',
  };
}

const firstSeen = new Map<string, number>();
const INVITE_POLL_MS = 8_000;
/**
 * Входящие приглашения из GET invites ({incoming:[…]}, строки сайта): только живые (pending, срок не вышел).
 * packId — catalogId из отпечатка сборки (как у сборок в библиотеке), иначе id проекта CurseForge.
 */
export function invitesOf(r: { data: unknown } | null, now = Date.now()): Invite[] {
  const d = r?.data as { incoming?: unknown; ttl?: unknown } | null;
  const list = (Array.isArray(d?.incoming) ? d.incoming : []).filter((x): x is Record<string, unknown> => !!x && typeof x === 'object');
  // 06.12 (пати, каталог ошибок): срок приглашения — 30 с по часам сайта. Сверка с часами ПК теряла приглашения целиком:
  // часы спешат на полминуты — карточки нет вовсе, отстают — карточка висит лишнее. Сайт с `ttl` сам отдаёт только живые,
  // поэтому срок считаем от момента, когда приглашение впервые пришло (минус опрос 8 с), если часы ПК явно расходятся с сайтом.
  const ttl = typeof d?.ttl === 'number' && d.ttl > 0 && d.ttl <= 600_000 ? d.ttl : 0;
  for (const [id, at] of firstSeen) if (now - at > 600_000) firstSeen.delete(id);
  const out: Invite[] = [];
  for (const x of list) {
    if (x.id == null || x.status !== 'pending') continue;
    let expiresAt = Date.parse(String(x.expiresAt ?? '')) || 0;
    if (ttl) {
      const id = String(x.id);
      if (!firstSeen.has(id)) firstSeen.set(id, now);
      const left = expiresAt - now;
      if (!(left > 0 && left <= ttl + 2_000)) expiresAt = firstSeen.get(id)! + Math.max(5_000, ttl - INVITE_POLL_MS);
    }
    if (expiresAt <= now) continue;
    rememberAvatar(String(x.fromUser ?? x.from_user ?? ''), siteAvatarUrl(x.fromAvatarUrl ?? x.from_avatar_url));
    const ident = (x.packIdentity && typeof x.packIdentity === 'object' ? x.packIdentity : {}) as Record<string, unknown>;
    out.push({
      id: String(x.id),
      from: {
        id: String(x.fromUser ?? x.from_user ?? ''),
        nick: String(x.fromName ?? x.from_name ?? 'Друг').slice(0, 40),
        avatar: (AVATAR_IDS.includes(String(x.fromAvatar ?? x.from_avatar)) ? (x.fromAvatar ?? x.from_avatar) : 'traveler') as Invite['from']['avatar'],
      },
      packId: String(ident.catalogId ?? x.packProject ?? ''),
      packName: String(x.packName ?? ident.name ?? 'сборку'),
      world: null,
      expiresAt,
      identity: x.packIdentity && typeof x.packIdentity === 'object' ? (x.packIdentity as Record<string, unknown>) : null,
      recipe: x.packRecipe && typeof x.packRecipe === 'object' ? (x.packRecipe as Record<string, unknown>) : null,
      address: typeof x.address === 'string' && /^[a-z0-9.-]{1,120}:\d{2,5}$/i.test(x.address) ? x.address : null,
    });
  }
  return out;
}

/* ---------- Лента друзей и «Попросить приглашение» (site/lib/friends-feed.mjs, 04.12) ---------- */
const FEED_KINDS: FeedKind[] = ['clip', 'item', 'rec', 'world'];
const REACTIONS: FeedReaction[] = ['fire', 'wow', 'gg'];
const str = (v: unknown, max = 120) => (typeof v === 'string' ? v.slice(0, max) : '');
const num = (v: unknown) => (typeof v === 'number' && Number.isFinite(v) ? v : null);
/** Подписанная ссылка Музея (/api/museum/media/<id>/file|poster?e&s) → полная; чужие адреса не берём */
export function siteMediaUrl(v: unknown): string | null {
  return typeof v === 'string' && /^\/api\/museum\/media\/[A-Za-z0-9_-]{22}\/(file|poster)\?[A-Za-z0-9=&_.-]{1,300}$/.test(v) ? 'https://playvorda.ru' + v : null;
}
export function reactionsOf(v: unknown): Partial<Record<FeedReaction, number>> {
  const o = v && typeof v === 'object' ? (v as Record<string, unknown>) : {};
  const out: Partial<Record<FeedReaction, number>> = {};
  for (const k of REACTIONS) if (typeof o[k] === 'number' && (o[k] as number) > 0) out[k] = Math.floor(o[k] as number);
  return out;
}
export const mineOf = (v: unknown): FeedReaction[] => (Array.isArray(v) ? REACTIONS.filter((k) => v.includes(k)) : []);
/** Ответ GET feed → страница ленты; битые записи отбрасываются, а не роняют колонку */
export function feedOf(r: { data: unknown } | null): FeedPage {
  const d = (r?.data ?? {}) as { items?: unknown; next?: unknown };
  const items: FeedItem[] = [];
  for (const x of Array.isArray(d.items) ? d.items : []) {
    if (!x || typeof x !== 'object') continue;
    const o = x as Record<string, unknown>;
    const kind = o.kind as FeedKind;
    const at = Date.parse(String(o.at ?? ''));
    const u = (o.user && typeof o.user === 'object' ? o.user : {}) as Record<string, unknown>;
    if (!FEED_KINDS.includes(kind) || !str(o.id, 300) || !at || !str(u.id)) continue;
    const avatarUrl = siteAvatarUrl(u.avatarUrl);
    rememberAvatar(str(u.id), avatarUrl);
    const it: FeedItem = {
      id: str(o.id, 300), kind, at,
      user: { id: str(u.id), nick: str(u.nickname ?? u.nick, 40) || 'Игрок', avatar: (AVATAR_IDS.includes(str(u.avatar)) ? str(u.avatar) : 'traveler') as FeedItem['user']['avatar'], avatarUrl },
      reactions: reactionsOf(o.reactions), mine: mineOf(o.mine),
    };
    const c = o.clip as Record<string, unknown> | undefined, i = o.item as Record<string, unknown> | undefined;
    const rec = o.record as Record<string, unknown> | undefined, w = o.world as Record<string, unknown> | undefined;
    if (kind === 'clip' && c) it.clip = { id: str(c.id, 40), title: str(c.title, 120) || 'Клип', durationMs: num(c.durationMs), views: num(c.views) ?? 0, pack: str(c.pack, 80) || null, url: siteMediaUrl(c.url), poster: siteMediaUrl(c.poster) };
    else if (kind === 'item' && i) it.item = { key: str(i.key, 80), slot: str(i.slot, 20), id: str(i.id, 60), name: str(i.name, 80) || 'Вещь', rarity: str(i.rarity, 20) || 'rare', source: str(i.source, 20) };
    else if (kind === 'rec' && rec) {
      const me = rec.me && typeof rec.me === 'object' ? (rec.me as Record<string, unknown>) : null;
      it.record = { challengeId: str(rec.challengeId, 60), title: str(rec.title, 80) || 'Испытание', rank: str(rec.rank, 10) || 'time', timeMs: num(rec.timeMs), score: num(rec.score), me: me ? { timeMs: num(me.timeMs), score: num(me.score) } : null };
    } else if (kind === 'world' && w) it.world = { pack: str(w.pack, 80) || 'Сборка', minecraft: str(w.minecraft, 20), loader: str(w.loader, 20), guests: w.guests === 'licensed' ? 'licensed' : 'any' };
    else continue;
    items.push(it);
  }
  return { items, next: typeof d.next === 'string' && d.next.length <= 400 ? d.next : null };
}
/** GET invites → asks: кто просит позвать его в мой мир (живые, не истёкшие) */
export function asksOf(r: { data: unknown } | null, now = Date.now()): InviteAsk[] {
  const d = r?.data as { asks?: unknown } | null;
  const out: InviteAsk[] = [];
  for (const x of Array.isArray(d?.asks) ? d.asks : []) {
    if (!x || typeof x !== 'object') continue;
    const o = x as Record<string, unknown>;
    const id = str(o.fromUser ?? o.from_user), at = Date.parse(String(o.createdAt ?? '')), expiresAt = Date.parse(String(o.expiresAt ?? ''));
    if (!id || !at || !(expiresAt > now)) continue;
    const avatarUrl = siteAvatarUrl(o.fromAvatarUrl);
    rememberAvatar(id, avatarUrl);
    out.push({ from: { id, nick: str(o.fromName, 40) || 'Друг', avatar: (AVATAR_IDS.includes(str(o.fromAvatar)) ? str(o.fromAvatar) : 'traveler') as InviteAsk['from']['avatar'], avatarUrl }, at, expiresAt });
  }
  return out;
}

/* ---------- Карточки, профиль друга, стена (site/lib/friend-card.mjs, profile-social.mjs; 06.12) ---------- */
const wornOf = (v: unknown): WornItem[] =>
  (Array.isArray(v) ? v : [])
    .filter((x): x is Record<string, unknown> => !!x && typeof x === 'object' && typeof x.slot === 'string' && typeof x.id === 'string')
    .slice(0, 12)
    .map((x) => ({ slot: str(x.slot, 20), id: str(x.id, 60), name: str(x.name, 60) || 'Вещь', rarity: str(x.rarity, 20) || 'common' }));
const badgesOf = (v: unknown) =>
  (Array.isArray(v) ? v : [])
    .filter((x): x is Record<string, unknown> => !!x && typeof x === 'object' && typeof x.id === 'string' && /^[a-z0-9]{2,20}$/.test(x.id as string))
    .slice(0, 12)
    .map((x) => ({ id: x.id as string, ...(typeof x.tier === 'number' ? { tier: x.tier } : {}), rarity: str(x.rarity, 20) || 'common' }));
/** Скин с сайта {hash, slim, skinplus} → ссылка на текстуру по хешу (CORS разрешён) */
export function skinRefOf(v: unknown): SkinRef | null {
  if (!v || typeof v !== 'object') return null;
  const o = v as Record<string, unknown>;
  if (typeof o.hash !== 'string' || !/^[0-9a-f]{64}$/.test(o.hash)) return null;
  const sp = o.skinplus && typeof o.skinplus === 'object' && !Array.isArray(o.skinplus) ? (o.skinplus as Record<string, unknown>) : null;
  return { key: o.hash, url: `https://playvorda.ru/api/skins/${o.hash}.png`, slim: !!o.slim, skinplus: sp };
}
/** GET friends/cards → карточки (по id друга) */
export function cardsOf(r: { data: unknown } | null): FriendCardInfo[] {
  const d = r?.data as { items?: unknown } | null;
  return (Array.isArray(d?.items) ? d.items : [])
    .filter((x): x is Record<string, unknown> => !!x && typeof x === 'object' && typeof x.id === 'string')
    .map((x) => {
      const fav = x.fav && typeof x.fav === 'object' ? (x.fav as Record<string, unknown>) : null;
      return { id: str(x.id), level: num(x.level), worn: wornOf(x.worn).slice(0, 4), badges: badgesOf(x.badges).slice(0, 3), fav: fav && str(fav.name) ? { name: str(fav.name, 80), hours: num(fav.hours) ?? 0 } : null, skin: skinRefOf(x.skin) };
    });
}
/** GET profile/card/<id> → профиль друга */
export function friendProfileOf(r: { data: unknown } | null): FriendProfile | null {
  const d = r?.data as Record<string, unknown> | null;
  const u = (d?.user && typeof d.user === 'object' ? d.user : null) as Record<string, unknown> | null;
  if (!d || !u || !str(u.id)) return null;
  const lv = d.level && typeof d.level === 'object' ? (d.level as Record<string, unknown>) : null;
  const b = (d.badges && typeof d.badges === 'object' ? d.badges : {}) as Record<string, unknown>;
  const tg = d.together && typeof d.together === 'object' ? (d.together as Record<string, unknown>) : null;
  const w = (d.wall && typeof d.wall === 'object' ? d.wall : {}) as Record<string, unknown>;
  const avatarUrl = siteAvatarUrl(u.avatarUrl);
  rememberAvatar(str(u.id), avatarUrl);
  return {
    self: !!d.self,
    user: { id: str(u.id), nick: str(u.nickname, 40) || 'Игрок', avatar: (AVATAR_IDS.includes(str(u.avatar)) ? str(u.avatar) : 'traveler') as FriendProfile['user']['avatar'], avatarUrl, mcName: /^[A-Za-z0-9_]{3,16}$/.test(str(u.mcName)) ? str(u.mcName) : null, mcType: str(u.mcType, 20) || null, since: Date.parse(str(u.since, 40)) || null },
    level: lv && num(lv.level) != null ? { level: num(lv.level)!, levels: num(lv.levels) ?? 30, season: str(lv.season, 40) || 'Сезон' } : null,
    worn: wornOf(d.worn),
    owned: num(d.owned),
    badges: { showcase: (Array.isArray(b.showcase) ? b.showcase : []).filter((x): x is string => typeof x === 'string').slice(0, 5), items: badgesOf(b.items) },
    packs: (Array.isArray(d.packs) ? d.packs : []).filter((x): x is Record<string, unknown> => !!x && typeof x === 'object').slice(0, 3).map((x) => ({ id: str(x.id, 80), name: str(x.name, 80) || 'Сборка', hours: num(x.hours) ?? 0 })),
    totalHours: num(d.totalHours) ?? 0,
    challenges: (Array.isArray(d.challenges) ? d.challenges : []).filter((x): x is Record<string, unknown> => !!x && typeof x === 'object').slice(0, 5).map((x) => {
      const me = x.me && typeof x.me === 'object' ? (x.me as Record<string, unknown>) : null;
      return { id: str(x.id, 60), title: str(x.title, 80) || 'Испытание', rank: str(x.rank, 10) || 'time', timeMs: num(x.timeMs), score: num(x.score), me: me ? { timeMs: num(me.timeMs), score: num(me.score) } : null };
    }),
    challengesDone: num(d.challengesDone) ?? 0,
    together: tg ? { games: num(tg.games) ?? 0, last: Date.parse(str(tg.last, 40)) || null, pack: str(tg.pack, 80) || null } : null,
    wall: { canWrite: !!w.canWrite, why: str(w.why, 20) || null },
    skin: skinRefOf(d.skin),
  };
}
/** Картинка автора комментария: загруженный аватар сайта или встроенный /avatars/<id>.svg */
function wallAvatar(v: unknown): string {
  const s = str(v, 120);
  return siteAvatarUrl(s) ?? (/^\/avatars\/(traveler|knight|mage|fox|creeper|ender)\.svg$/.test(s) ? s : '/avatars/traveler.svg');
}
export function wallCommentOf(x: Record<string, unknown>, me = ''): WallComment {
  return { id: str(x.id, 60), text: str(x.text, 400), at: Date.parse(str(x.at, 40)) || 0, author: str(x.author, 40) || me || 'Игрок', avatar: wallAvatar(x.avatar), mine: !!x.mine, canDelete: !!x.canDelete };
}
/** GET profile/comments/<ник> → страница стены */
export function wallOf(r: { data: unknown } | null): WallPage {
  const d = (r?.data ?? {}) as Record<string, unknown>;
  return {
    items: (Array.isArray(d.items) ? d.items : []).filter((x): x is Record<string, unknown> => !!x && typeof x === 'object' && typeof x.id === 'string').map((x) => wallCommentOf(x)),
    total: num(d.total) ?? 0,
    more: !!d.more,
    canWrite: !!d.canWrite,
    why: str(d.why, 20) || null,
  };
}
