// Друзья с сайта (lib/service.mjs, GET friends): разбор ответа и «в сети / играет». Чистые функции — friends.test.ts.
import type { Presence } from './types';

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
