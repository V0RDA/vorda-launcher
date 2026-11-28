// Друзья с сайта (lib/service.mjs, GET friends): разбор ответа и «в сети / играет». Чистые функции — friends.test.ts.
import type { Invite, Lobby, Presence } from './types';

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
export function lobbyOf(x: Record<string, unknown>): Lobby | null {
  if (!x || typeof x !== 'object' || x.id == null) return null;
  if (x.host && typeof x.host === 'object' && typeof x.members === 'number') return x as unknown as Lobby; // уже в форме экрана
  const list = (Array.isArray(x.members) ? x.members : []).filter((m): m is Record<string, unknown> => !!m && typeof m === 'object');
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
    });
  }
  return out;
}
