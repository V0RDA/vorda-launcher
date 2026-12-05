// «Напомнить, когда откроет» (docs/handoff/play-link.md): приглашённый поставил сборку, а мир друга закрыт или друг
// не в игре. Лаунчер помнит, кого ждём (localStorage, до суток), и раз в минуту смотрит, открыт ли мир; открыт — тост
// «Мир Пети открыт · Зайти». Сайт знает об ожидании (invite-links/<код>/wait) — зовущий видит «ждут: N».
// Здесь только чистая логика списка: что хранить, что выбросить, кого проверять.

export interface Reminder {
  /** код ссылки-приглашения (для DELETE …/wait) */
  code: string;
  hostId: string;
  nick: string;
  /** своя копия сборки друга — заходить в неё */
  slug: string | null;
  worldName: string | null;
  /** паспорт и рецепт сборки — для входа (friend_join сверяет сборку) */
  identity: Record<string, unknown> | null;
  recipe: unknown;
  /** до какого времени ждём (мс) */
  until: number;
}

export const REMIND_MS = 24 * 3600e3;
export const REMIND_MAX = 10;
const ID = /^[\w-]{1,80}$/;

/** Новое ожидание: один друг — одна запись (свежая заменяет старую), просроченные — вон, не больше 10. */
export function addReminder(list: Reminder[], r: Omit<Reminder, 'until'>, now = Date.now()): Reminder[] {
  const next = { ...r, until: now + REMIND_MS };
  return [next, ...liveReminders(list, now).filter((x) => x.hostId !== r.hostId)].slice(0, REMIND_MAX);
}
export const liveReminders = (list: Reminder[], now = Date.now()) => list.filter((r) => r.until > now);
export const dropReminder = (list: Reminder[], hostId: string) => list.filter((r) => r.hostId !== hostId);

/** Из localStorage: только целые записи (испорченное или подменённое — молча выбросить). */
export function parseReminders(raw: string | null, now = Date.now()): Reminder[] {
  let data: unknown;
  try {
    data = JSON.parse(raw || '[]');
  } catch {
    return [];
  }
  if (!Array.isArray(data)) return [];
  const out: Reminder[] = [];
  for (const x of data.slice(0, REMIND_MAX)) {
    if (!x || typeof x !== 'object') continue;
    const r = x as Record<string, unknown>;
    if (typeof r.code !== 'string' || typeof r.hostId !== 'string' || !ID.test(r.hostId) || typeof r.nick !== 'string' || typeof r.until !== 'number') continue;
    out.push({
      code: r.code,
      hostId: r.hostId,
      nick: r.nick.slice(0, 32),
      slug: typeof r.slug === 'string' ? r.slug : null,
      worldName: typeof r.worldName === 'string' ? r.worldName.slice(0, 40) : null,
      identity: r.identity && typeof r.identity === 'object' && !Array.isArray(r.identity) ? (r.identity as Record<string, unknown>) : null,
      recipe: r.recipe ?? null,
      until: r.until,
    });
  }
  return liveReminders(out, now);
}

/** «Мир Пети «Остров» открыт» */
export const openedTitle = (r: Pick<Reminder, 'nick' | 'worldName'>) => `Мир ${r.nick}${r.worldName ? ` «${r.worldName}»` : ''} открыт`;
