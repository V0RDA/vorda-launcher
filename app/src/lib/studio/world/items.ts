// Студия: world — предметы стартового набора: русские названия, иконки, поиск и «недавние».
// Каталог, поиск (русский/английский/id/мод, с опечатками) и кэш иконок на диске сборки (.vorda/studio-icons) —
// общие в ядре Студии (studio_recipes::query через studio_quests_items/names/icons); здесь — только вызовы и память панели.

/** id без пространства имён — «minecraft:» */
export function fullId(id: string): string {
  const t = id.trim().toLowerCase();
  return t.includes(':') ? t : `minecraft:${t}`;
}

/** Мод предмета для подписи: «farmersdelight», у ванили — пусто */
export function modOf(id: string): string {
  const ns = fullId(id).split(':')[0];
  return ns === 'minecraft' ? '' : ns;
}

/** Аккуратное английское название из id, если русского нет: «flint_knife» → «Flint knife» */
export function plainName(id: string): string {
  const path = fullId(id).split(':')[1] ?? id;
  const last = path.split('/').pop() ?? path;
  const words = last.replace(/[_-]+/g, ' ').trim();
  return words ? words[0].toUpperCase() + words.slice(1) : id;
}

/** Недавние предметы: выбранный — первым, без повторов, не больше `max`. */
export function pushRecent(list: string[], id: string, max = 12): string[] {
  const f = fullId(id);
  return [f, ...list.filter((x) => x !== f)].slice(0, max);
}

/** Строки поиска: недавние, подходящие под запрос, — наверху, затем остальное в порядке ядра. */
export function withRecent(ids: string[], recent: string[]): string[] {
  const set = new Set(ids);
  const top = recent.filter((r) => set.has(r));
  const topSet = new Set(top);
  return [...top, ...ids.filter((i) => !topSet.has(i))];
}

const RECENT_KEY = (slug: string) => `vorda.studio.world.recent.${slug}`;

export function loadRecent(slug: string): string[] {
  try {
    const v = JSON.parse(localStorage.getItem(RECENT_KEY(slug)) ?? '[]');
    return Array.isArray(v) ? v.filter((x): x is string => typeof x === 'string').slice(0, 12) : [];
  } catch {
    return [];
  }
}

export function saveRecent(slug: string, list: string[]): void {
  try {
    localStorage.setItem(RECENT_KEY(slug), JSON.stringify(list.slice(0, 12)));
  } catch {
    /* приватный режим — без «недавних» */
  }
}
