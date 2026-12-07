// Студия: recipes — недавно выбранные предметы (на сборку): наверху выбора предмета. Переиспользуется квестами.
const KEY = 'vorda.studio.recent-items.';
const MAX = 24;

type Store = Pick<Storage, 'getItem' | 'setItem'>;

function store(): Store | null {
  try {
    return globalThis.localStorage ?? null;
  } catch {
    return null;
  }
}

export function recentItems(slug: string, s: Store | null = store()): string[] {
  try {
    const v = JSON.parse(s?.getItem(KEY + slug) ?? '[]');
    return Array.isArray(v) ? v.filter((x): x is string => typeof x === 'string').slice(0, MAX) : [];
  } catch {
    return [];
  }
}

export function rememberItem(slug: string, id: string, s: Store | null = store()): string[] {
  const next = [id, ...recentItems(slug, s).filter((x) => x !== id)].slice(0, MAX);
  try {
    s?.setItem(KEY + slug, JSON.stringify(next));
  } catch {
    /* хранилище недоступно — просто без памяти */
  }
  return next;
}

/** Недавние — первыми, остальной порядок (по очкам поиска) не меняется. */
export function recentFirst<T>(rows: T[], idOf: (t: T) => string, recent: string[]): T[] {
  const rank = new Map(recent.map((id, i) => [id, i]));
  const top = rows.filter((r) => rank.has(idOf(r))).sort((a, b) => (rank.get(idOf(a)) ?? 0) - (rank.get(idOf(b)) ?? 0));
  return [...top, ...rows.filter((r) => !rank.has(idOf(r)))];
}
