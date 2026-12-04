// Друзья с сайта (lib/service.mjs, GET friends): разбор ответа и «в сети / играет». Чистые функции — friends.test.ts.
import type { FeedItem, FeedKind, FeedPage, FeedReaction, Invite, InviteAsk, Lobby, LobbyRoom, Presence } from './types';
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
/** В сети / играет: сайт даёт activity+activityAt (в игре) и lastSeen (последний запрос лаунчера); presence — если отдаст сам. */
export function presenceOf(f: Record<string, unknown>, now = Date.now()): Presence {
  if (['online', 'playing', 'away', 'offline'].includes(String(f.presence))) return f.presence as Presence;
  const act = ts(f.activityAt as string), seen = ts(f.lastSeen as string);
  if (f.activity && act && now - act < 5 * 60_000) return 'playing';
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

/**
 * Входящие приглашения из GET invites ({incoming:[…]}, строки сайта): только живые (pending, срок не вышел).
 * packId — catalogId из отпечатка сборки (как у сборок в библиотеке), иначе id проекта CurseForge.
 */
export function invitesOf(r: { data: unknown } | null, now = Date.now()): Invite[] {
  const d = r?.data as { incoming?: unknown } | null;
  const list = (Array.isArray(d?.incoming) ? d.incoming : []).filter((x): x is Record<string, unknown> => !!x && typeof x === 'object');
  const out: Invite[] = [];
  for (const x of list) {
    if (x.id == null || x.status !== 'pending') continue;
    const expiresAt = Date.parse(String(x.expiresAt ?? '')) || 0;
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
