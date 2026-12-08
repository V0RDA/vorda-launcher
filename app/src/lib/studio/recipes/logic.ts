// Студия: recipes — чистая логика панели (без Svelte): сетка верстака ↔ раскладка, правки в черновике, конфликты.
import type { StatEdit, StatEditInfo, Conflict, LootEdit, LootEntryEdit, Material, NewRecipe, OreEdit, Recipe, RecipeKind, Spec, SpawnEdit, Target, Targets, UnifyRule } from './types';

export function emptySpec(): Spec {
  return { schema: 1, target: 'auto', recipes: [], removed: [], unify: [], loot: [], ores: [], spawns: [], trades: [], auPriorities: [], stats: [] };
}

/** Черновик из ядра может быть старым или неполным — дополняем значения по умолчанию. */
export function normalize(s: Partial<Spec> | null | undefined): Spec {
  return { ...emptySpec(), ...(s ?? {}) };
}

export function changeCount(s: Spec): number {
  return s.recipes.length + s.removed.length + s.unify.length + s.loot.length + s.ores.length + s.spawns.length + s.trades.length + (s.auPriorities.length ? 1 : 0) + (s.stats?.length ?? 0);
}

/** Иконки у предмета правда нет — силуэт по его виду (кирка, меч, броня, блок…); '' — тогда буква. */
export function silhouette(id: string): 'pickaxe' | 'sword' | 'wrench' | 'shield' | 'pet' | 'cube' | 'heart' | 'sparkles' | 'flag' | '' {
  const p = (id.split(':').pop() ?? '').toLowerCase();
  const has = (re: RegExp) => re.test(p);
  if (has(/spawn_egg|(^|_)egg(_|$)/)) return 'pet';
  if (has(/pickaxe|paxel|drill/)) return 'pickaxe';
  if (has(/sword|dagger|katana|scythe|blade|sabre|saber|rapier|lance|spear|trident/)) return 'sword';
  if (has(/(^|_)(axe|shovel|hoe|hammer|sickle|shears|wrench|tool)(_|$)/)) return 'wrench';
  if (has(/helmet|chestplate|leggings|boots|(^|_)armou?r(_|$)|(^|_)(cap|tunic|pants|hood|robe)(_|$)/)) return 'shield';
  if (has(/(^|_)heart(_|$)/)) return 'heart';
  if (has(/crystal|(^|_)(gem|shard|dust|pearl)(_|$)/)) return 'sparkles';
  if (has(/(^|_)(hanging_)?sign(_|$)|banner/)) return 'flag';
  if (has(/bricks?|planks|(^|_)(log|wood|stairs|slab|wall|fence|fence_gate|block|stone|ore|pressure_plate|button|door|trapdoor|bookshelf|stool|chair|table|pillar|tiles?)(_|$)/)) return 'cube';
  return '';
}

/** Ключи списков черновика — как в договоре «Студии вдвоём» (docs/handoff/studio-duo.md). */
const LIST_KEYS: Partial<Record<keyof Spec, string>> = { recipes: 'name', unify: 'material', loot: 'table', ores: 'feature', spawns: 'entity', trades: 'id' };
const same = (a: unknown, b: unknown) => JSON.stringify(a) === JSON.stringify(b);

/** «Студия вдвоём»: друг поменял черновик (theirs — уже на диске), а у меня неотправленная правка (mine) поверх base.
 *  По полям и по элементам списков: где менял только один — его значение; где оба — моё (хозяин покажет конфликт). */
export function rebase(base: Spec, mine: Spec, theirs: Spec): Spec {
  const out: Spec = { ...theirs };
  for (const f of Object.keys(mine) as (keyof Spec)[]) {
    const [b, m, t] = [base[f], mine[f], theirs[f]];
    if (same(m, b)) continue;
    const kf = LIST_KEYS[f];
    if (f === 'removed' && Array.isArray(b) && Array.isArray(m) && Array.isArray(t)) {
      // убранные — множество id, как в ядре (path::SELF_KEY): мои «убрал/вернул» поверх того, что сделал друг
      const [bs, ms] = [new Set(b as string[]), new Set(m as string[])];
      out.removed = [...(t as string[]).filter((id) => !(bs.has(id) && !ms.has(id))), ...(m as string[]).filter((id) => !bs.has(id) && !(t as string[]).includes(id))];
      continue;
    }
    (out as unknown as Record<string, unknown>)[f] = kf && Array.isArray(b) && Array.isArray(m) && Array.isArray(t) ? mergeList(b, m, t, kf) : m;
  }
  return out;
}

function mergeList(base: unknown[], mine: unknown[], theirs: unknown[], kf: string): unknown[] {
  const key = (x: unknown) => (x as Record<string, unknown> | null)?.[kf];
  // элемент без ключа (старая новая сделка) — список целиком, мой
  if ([...base, ...mine, ...theirs].some((x) => key(x) == null || key(x) === '')) return mine;
  const by = (l: unknown[]) => new Map(l.map((x) => [String(key(x)), x]));
  const [b, m, t] = [by(base), by(mine), by(theirs)];
  const out: unknown[] = [];
  for (const k of new Set([...t.keys(), ...m.keys()])) {
    const [bk, mk, tk] = [b.get(k), m.get(k), t.get(k)];
    if (mk === undefined) {
      if (bk === undefined && tk !== undefined) out.push(tk); // друг добавил
      // иначе я убрал
    } else if (tk === undefined) {
      if (bk === undefined || !same(mk, bk)) out.push(mk); // я добавил или правил то, что друг убрал
    } else out.push(same(mk, bk) ? tk : mk);
  }
  return out;
}

export const KINDS: { kind: RecipeKind; title: string; station: string; slots: number; create?: boolean }[] = [
  { kind: 'shaped', title: 'Верстак · по форме', station: 'minecraft:crafting_table', slots: 9 },
  { kind: 'shapeless', title: 'Без формы', station: 'minecraft:crafting_table', slots: 9 },
  { kind: 'smelting', title: 'Печь', station: 'minecraft:furnace', slots: 1 },
  { kind: 'blasting', title: 'Плавильня', station: 'minecraft:blast_furnace', slots: 1 },
  { kind: 'smoking', title: 'Коптильня', station: 'minecraft:smoker', slots: 1 },
  { kind: 'campfire', title: 'Костёр', station: 'minecraft:campfire', slots: 1 },
  { kind: 'stonecutting', title: 'Камнерез', station: 'minecraft:stonecutter', slots: 1 },
  { kind: 'smithing', title: 'Кузнечный стол', station: 'minecraft:smithing_table', slots: 3 },
  { kind: 'create:pressing', title: 'Create: пресс', station: 'create:mechanical_press', slots: 1, create: true },
  { kind: 'create:crushing', title: 'Create: дробилка', station: 'create:crushing_wheel', slots: 1, create: true },
  { kind: 'create:milling', title: 'Create: жернов', station: 'create:millstone', slots: 1, create: true },
  { kind: 'create:cutting', title: 'Create: пила', station: 'create:mechanical_saw', slots: 1, create: true },
  { kind: 'create:splashing', title: 'Create: промывка', station: 'create:encased_fan', slots: 1, create: true },
  { kind: 'create:mixing', title: 'Create: смешивание', station: 'create:mechanical_mixer', slots: 4, create: true },
];

export function kindInfo(k: RecipeKind) {
  return KINDS.find((x) => x.kind === k) ?? KINDS[0];
}

/** Группа рецепта сборки → вид конструктора (для «Заменить чужой»); машины, кроме простых Create, — null. */
export function kindOf(r: Recipe): RecipeKind | null {
  if (r.group === 'campfire') return 'campfire';
  if (['shaped', 'shapeless', 'smelting', 'blasting', 'smoking', 'stonecutting', 'smithing'].includes(r.group)) return r.group as RecipeKind;
  return KINDS.some((k) => k.kind === r.type) ? (r.type as RecipeKind) : null;
}

export function newRecipe(kind: RecipeKind = 'shaped'): NewRecipe {
  return { name: '', kind, pattern: [], key: {}, ingredients: [], result: '', count: 1, experience: 0.1, time: 0, replaces: null };
}

const LETTERS = 'ABCDEFGHI';

/** Сетка 3×3 (null — пусто) → раскладка: одинаковые предметы — одна буква. */
export function gridToPattern(grid: (string | null)[]): { pattern: string[]; key: Record<string, string> } {
  const key: Record<string, string> = {};
  const letterOf = new Map<string, string>();
  const rows: string[] = [];
  for (let y = 0; y < 3; y++) {
    let row = '';
    for (let x = 0; x < 3; x++) {
      const v = grid[y * 3 + x];
      if (!v) {
        row += ' ';
        continue;
      }
      let l = letterOf.get(v);
      if (!l) {
        l = LETTERS[letterOf.size];
        letterOf.set(v, l);
        key[l] = v;
      }
      row += l;
    }
    rows.push(row);
  }
  return { pattern: rows, key };
}

/** Раскладка → сетка 3×3. */
export function patternToGrid(pattern: string[], key: Record<string, string>): (string | null)[] {
  const g: (string | null)[] = Array(9).fill(null);
  pattern.slice(0, 3).forEach((row, y) => {
    [...row].slice(0, 3).forEach((c, x) => {
      if (c !== ' ' && key[c]) g[y * 3 + x] = key[c];
    });
  });
  return g;
}

/**
 * Клетки рецепта автора для показа в списке, как у рецептов сборки: верстак по форме — сетка 3×3 (пустые — ''),
 * остальное — ингредиенты по порядку. `wide` — рисовать сеткой в три колонки.
 */
export function ownCells(r: NewRecipe): { cells: string[]; wide: boolean } {
  if (r.kind === 'shaped') {
    const g = patternToGrid(r.pattern, r.key).map((x) => x ?? '');
    const w = Math.max(0, ...r.pattern.slice(0, 3).map((p) => p.trimEnd().length));
    const h = r.pattern.slice(0, 3).filter((p) => p.trim()).length;
    // 1×1 и 1×N рисуем столбиком, как сборка рисует узкие рецепты
    if (w <= 1) return { cells: g.filter((_, i) => i % 3 === 0).slice(0, Math.max(1, h)), wide: false };
    return { cells: g, wide: true };
  }
  const cells = r.ingredients.filter(Boolean).slice(0, 9);
  return { cells: cells.length ? cells : [''], wide: cells.length > 1 };
}

/** Имя файла рецепта из результата: `minecraft:iron_pickaxe` → `iron_pickaxe`, без повторов. */
export function nameFor(result: string, taken: string[]): string {
  const base = (result.split(':')[1] ?? result).replace(/[^a-z0-9_/]/g, '_').replace(/\//g, '_') || 'recipe';
  let n = base;
  for (let i = 2; taken.includes(n); i++) n = `${base}_${i}`;
  return n;
}

/** Чужой рецепт → в конструктор (первый вариант каждого ингредиента), с пометкой «заменяет». */
export function fromRecipe(r: Recipe): NewRecipe | null {
  const kind = kindOf(r);
  if (!kind) return null;
  const out = r.outputs[0];
  const n: NewRecipe = { ...newRecipe(kind), result: out?.item ?? '', count: out?.count ?? 1, replaces: r.id };
  if (kind === 'shaped' && r.pattern && r.key) {
    const key: Record<string, string> = {};
    for (const [c, ing] of Object.entries(r.key)) key[c] = ing.options[0];
    const g = patternToGrid(r.pattern, key);
    Object.assign(n, gridToPattern(g));
  } else {
    n.ingredients = r.inputs.filter((i) => !i.fluid).flatMap((i) => Array(Math.min(9, i.count)).fill(i.options[0]));
    if (kind !== 'shapeless' && kind !== 'create:mixing') n.ingredients = n.ingredients.slice(0, kindInfo(kind).slots);
  }
  return n;
}

/** Готов ли рецепт к добавлению; текст — что не так. */
export function recipeProblem(r: NewRecipe): string | null {
  if (!r.result) return 'Выбери, что даёт рецепт.';
  if (r.kind === 'shaped') {
    if (!r.pattern.some((row) => row.trim())) return 'Положи предметы в сетку.';
  } else if (r.kind === 'smithing') {
    if (r.ingredients.filter(Boolean).length !== 3) return 'Нужны шаблон, предмет и материал.';
  } else if (!r.ingredients.filter(Boolean).length) return 'Положи ингредиент.';
  if (r.count < 1 || r.count > 64) return 'Количество — от 1 до 64.';
  return null;
}

/** Добавить или заменить рецепт автора (по имени). */
export function upsertRecipe(s: Spec, r: NewRecipe): Spec {
  const name = r.name || nameFor(r.result, s.recipes.map((x) => x.name));
  const rec = { ...r, name, ingredients: r.ingredients.filter(Boolean) };
  const i = s.recipes.findIndex((x) => x.name === name);
  const recipes = i >= 0 ? s.recipes.map((x, k) => (k === i ? rec : x)) : [...s.recipes, rec];
  return { ...s, recipes };
}

export function toggleRemoved(s: Spec, id: string): Spec {
  if (id.startsWith('vorda_studio:')) {
    const name = id.slice('vorda_studio:'.length);
    return { ...s, recipes: s.recipes.filter((r) => r.name !== name) };
  }
  return { ...s, removed: s.removed.includes(id) ? s.removed.filter((x) => x !== id) : [...s.removed, id] };
}

/** Конфликт: оставить один рецепт, остальные убрать (свои — из черновика, чужие — в «убрать»). */
export function resolveConflict(s: Spec, c: Conflict, keep: string): Spec {
  let out = s;
  for (const id of c.recipes) {
    if (id === keep) continue;
    if (id.startsWith('vorda_studio:') || !out.removed.includes(id)) out = toggleRemoved(out, id);
  }
  return out;
}

/** Правило объединения материала: главный каждой формы, остальные ведут к нему; руды не главных модов — выключить. */
export function unifyRule(m: Material, mains: Record<string, string> = {}, disableOres = true): UnifyRule {
  const main: Record<string, string> = {};
  const others: string[] = [];
  for (const f of m.forms) {
    main[f.form] = mains[f.form] ?? f.main;
    others.push(...f.items.filter((i) => i !== main[f.form]));
  }
  return { material: m.name, main, others, disableOres: disableOres ? m.ores : [] };
}

export function setUnify(s: Spec, rule: UnifyRule | null, material: string): Spec {
  const rest = s.unify.filter((u) => u.material !== material);
  return { ...s, unify: rule ? [...rest, rule] : rest };
}

function isNoopEntry(e: LootEntryEdit) {
  return !e.remove && e.weight == null && e.min == null && e.max == null;
}

/** Правка элемента таблицы добычи; пустая правка убирает запись. */
export function setLootEntry(s: Spec, table: string, edit: LootEntryEdit): Spec {
  const cur: LootEdit = s.loot.find((l) => l.table === table) ?? { table, entries: [], add: [] };
  const entries = cur.entries.filter((e) => !(e.pool === edit.pool && e.entry === edit.entry));
  if (!isNoopEntry(edit)) entries.push(edit);
  return putLoot(s, { ...cur, entries });
}

export function putLoot(s: Spec, edit: LootEdit): Spec {
  const rest = s.loot.filter((l) => l.table !== edit.table);
  return { ...s, loot: edit.entries.length || edit.add.length ? [...rest, edit] : rest };
}

export function setOre(s: Spec, e: OreEdit): Spec {
  const rest = s.ores.filter((o) => o.feature !== e.feature);
  const noop = !e.off && e.perChunk == null && e.minY == null && e.maxY == null && e.size == null;
  return { ...s, ores: noop ? rest : [...rest, e] };
}

export function setSpawn(s: Spec, e: SpawnEdit): Spec {
  const rest = s.spawns.filter((o) => o.entity !== e.entity);
  const noop = !e.off && e.weight == null && e.min == null && e.max == null;
  return { ...s, spawns: noop ? rest : [...rest, e] };
}

// ---------- тексты

export function pct(x: number): string {
  if (x >= 0.995) return '100 %';
  if (x > 0 && x < 0.01) return '<1 %';
  return `${Math.round(x * 100)} %`;
}

export function freq(x: number): string {
  if (x <= 0) return 'выключена';
  if (x >= 1) return `~${Math.round(x * 10) / 10} на чанк`;
  return `раз в ${Math.round(1 / x)} чанков`;
}

/** Шанс предмета в пуле после правки веса (для живого предпросмотра до ответа ядра). */
export function poolChance(weights: number[], i: number, rolls: number): number {
  const total = weights.reduce((a, b) => a + Math.max(0, b), 0);
  if (total <= 0) return 0;
  const p = Math.max(0, weights[i]) / total;
  return 1 - Math.pow(1 - Math.min(1, p), Math.max(0, rolls));
}

export const DIMENSIONS: Record<string, string> = {
  'minecraft:overworld': 'Верхний мир',
  'minecraft:the_nether': 'Незер',
  'minecraft:the_end': 'Энд',
};

export const LOOT_KINDS: Record<string, string> = {
  chest: 'Сундуки',
  entity: 'Мобы',
  block: 'Блоки',
  fishing: 'Рыбалка',
  archaeology: 'Археология',
  gameplay: 'Прочее в игре',
  other: 'Другое',
};

export const SPAWN_CATEGORIES: Record<string, string> = {
  monster: 'Враждебные',
  creature: 'Животные',
  ambient: 'Летучие мыши',
  water_creature: 'Водные',
  underground_water_creature: 'Пещерные водные',
  water_ambient: 'Рыбы',
  axolotls: 'Аксолотли',
  misc: 'Прочие',
};

/** Чем отличаются способы записи — объяснение автору. */
export function targetInfo(t: Exclude<Target, 'auto'>, targets: Targets): { title: string; text: string; available: boolean; badge: string } {
  switch (t) {
    case 'worlds':
      return {
        title: 'Датапак в мирах',
        text: 'Только в уже созданных мирах сборки. Новые миры игроков его не получат — годится для своей карты (раздел «Мир и спавн»).',
        available: targets.worlds.length > 0,
        badge: targets.worlds.length ? `${targets.worlds.length} ${plural(targets.worlds.length, 'мир', 'мира', 'миров')}` : 'миров нет',
      };
    case 'global':
      return {
        title: 'Глобально',
        text: targets.global
          ? `Во всех мирах у всех игроков — датапак ляжет в ${targets.global.folder} (${targets.global.name}).`
          : 'Во всех мирах — нужен загрузчик глобальных датапаков: Global Packs, Paxi или Open Loader.',
        available: !!targets.global,
        badge: targets.global ? 'стоит' : 'нет мода',
      };
    case 'kubejs':
      return {
        title: 'Скрипт KubeJS',
        text: 'Во всех мирах у всех игроков. Рецепты — скриптом, правится командой /reload без перезахода. Добыча, руды и спавн — в kubejs/data.',
        available: !!targets.kubejs,
        badge: targets.kubejs ? 'стоит' : 'нет мода',
      };
  }
}

export function plural(n: number, one: string, few: string, many: string): string {
  const a = n % 10;
  const b = n % 100;
  if (a === 1 && b !== 11) return one;
  if (a >= 2 && a <= 4 && (b < 10 || b >= 20)) return few;
  return many;
}

export function modOf(id: string): string {
  return id.replace(/^#/, '').split(':')[0] ?? '';
}

/** Название предмета: из ответа ядра, иначе из id. */
export function nameOf(id: string, names: Record<string, string>): string {
  if (id.startsWith('#')) return `любой «${id.slice(1)}»`;
  return names[id] ?? prettyId(id);
}

export function prettyId(id: string): string {
  const p = (id.split(':')[1] ?? id).split('/').pop() ?? id;
  const s = p.replace(/_/g, ' ');
  return s.charAt(0).toUpperCase() + s.slice(1);
}

/** Порядок модов «чей предмет главнее», как в ядре (analyze::DEFAULT_PRIORITY). */
export const DEFAULT_PRIORITY = ['minecraft', 'create', 'thermal', 'mekanism', 'immersiveengineering', 'modern_industrialization', 'techreborn', 'ae2', 'alltheores', 'indrev', 'tconstruct', 'occultism'];

/** Какой рецепт конфликта оставить по умолчанию: свой, иначе мода повыше в списке приоритета. */
export function pickKeep(c: Conflict, priority: string[]): string {
  const own = c.recipes.find((r) => r.startsWith('vorda_studio:'));
  if (own) return own;
  const rank = (id: string) => {
    const i = priority.indexOf(modOf(id));
    return i < 0 ? priority.length : i;
  };
  return [...c.recipes].sort((a, b) => rank(a) - rank(b) || a.localeCompare(b))[0];
}

/** Какой рецепт конфликта остаётся после правок (null — ещё не решён). */
export function keptOf(s: Spec, c: Conflict): string | null {
  const replaced = new Set(s.recipes.map((r) => r.replaces).filter(Boolean));
  const ownNames = new Set(s.recipes.map((r) => `vorda_studio:${r.name}`));
  const alive = c.recipes.filter((id) => (id.startsWith('vorda_studio:') ? ownNames.has(id) : !s.removed.includes(id) && !replaced.has(id)));
  return alive.length === 1 ? alive[0] : null;
}

// ---------------------------------------------------------------------------------------------
// «Характеристики»
// ---------------------------------------------------------------------------------------------

export const STAT_GROUPS: Record<string, string> = { weapon: 'Оружие', armor: 'Броня', tool: 'Инструменты', magic: 'Магия и украшения' };

export const STAT_LABELS: Record<string, string> = {
  damage: 'Урон',
  speed: 'Скорость атаки',
  durability: 'Прочность',
  armor: 'Защита',
  toughness: 'Твёрдость',
  knockback: 'Сопр. отбрасыванию',
  mining: 'Скорость копания',
  mana: 'Мана',
  cooldown: 'Перезарядка',
  health: 'Здоровье',
  power: 'Сила / множитель',
  chance: 'Шанс',
  range: 'Дальность',
  enchant: 'Зачаровываемость',
};

/** Ключ конфига по-человечески: `dragonsteel.dragonsteelBaseDamage` → «dragonsteel base damage» */
export function humanKey(key: string): string {
  const last = key.split('.').pop() ?? key;
  return last
    .replace(/([a-z0-9])([A-Z])/g, '$1 $2')
    .replace(/[_-]+/g, ' ')
    .trim()
    .toLowerCase();
}

/** Раздел конфига (всё до последней точки) */
export function keySection(key: string): string {
  const i = key.lastIndexOf('.');
  return i > 0 ? key.slice(0, i) : '';
}

/** «в 3 раза сильнее среднего» — только заметные отличия (меньше 0,67 или больше 1,5 медианы группы) */
export function vsText(ratio: number | undefined): string {
  if (!ratio || !isFinite(ratio)) return '';
  const r = (x: number) => x.toLocaleString('ru-RU', { maximumFractionDigits: 1 });
  if (ratio >= 1.5) return `в ${r(ratio)} раза выше среднего`;
  if (ratio <= 0.67) return `в ${r(1 / ratio)} раза ниже среднего`;
  return '';
}

export function fmtNum(n: number): string {
  return n.toLocaleString('ru-RU', { maximumFractionDigits: 3 });
}

// ── «Характеристики»: правка чисел и место в сборке ──────────────────────────────────────────────────────

/** Место значения среди всех предметов группы по сборке (1 — самое большое). */
export function placeOf(values: number[], v: number): number {
  return 1 + values.filter((x) => x > v + 1e-9).length;
}

/** Место после правки: своё прежнее значение убираем из списка, новое ставим. */
export function placeAfter(values: number[], old: number, next: number): { place: number; total: number } {
  const rest = [...values];
  const i = rest.findIndex((x) => Math.abs(x - old) < 1e-9);
  if (i >= 0) rest.splice(i, 1);
  return { place: placeOf(rest, next), total: rest.length + 1 };
}

/** Правка из черновика для предмета и параметра (по param агента). */
export function statDraft(s: Spec, id: string, param: string): StatEdit | undefined {
  return (s.stats ?? []).find((e) => e.kind === 'item' && e.id === id && e.param === param);
}

/**
 * Поставить в черновик значение «для показа» (как в подсказке игры): агенту уходит сырое (минус база игрока).
 * Вернули исходное — правка убирается.
 */
export function setStat(s: Spec, id: string, info: StatEditInfo, shown: number): Spec {
  const rest = (s.stats ?? []).filter((e) => !(e.kind === 'item' && e.id === id && e.param === info.param));
  const raw = Math.round((shown - info.base) * 1000) / 1000;
  if (!Number.isFinite(shown) || Math.abs(raw - info.from) < 1e-9) return { ...s, stats: rest };
  return { ...s, stats: [...rest, { kind: 'item', id, param: info.param, from: info.from, to: raw }] };
}

/** Подпись параметра: известные — по-русски, атрибуты модов — по последнему слову id. */
export function statLabel(k: string): string {
  if (STAT_LABELS[k]) return STAT_LABELS[k];
  const tail = k.split(/[:.]/).pop() ?? k;
  const t = tail.replace(/_/g, ' ');
  return t.charAt(0).toUpperCase() + t.slice(1);
}

const ATTR_STAT: Record<string, [string, number]> = {
  'minecraft:generic.attack_damage': ['damage', 1],
  'minecraft:generic.attack_speed': ['speed', 4],
  'minecraft:generic.armor': ['armor', 0],
  'minecraft:generic.armor_toughness': ['toughness', 0],
  'minecraft:generic.knockback_resistance': ['knockback', 0],
};

/**
 * Параметр агента («attr:minecraft:generic.attack_damage@mainhand», «max_damage») → ключ характеристики
 * и база игрока: агент хранит сырое число, а показываем как в подсказке игры (урон +1, скорость +4).
 */
export function paramStat(param: string): { key: string; base: number } {
  if (param === 'max_damage') return { key: 'durability', base: 0 };
  if (param === 'max_stack_size') return { key: 'stack', base: 0 };
  const attr = param.replace(/^attr:/, '').replace(/@.*$/, '');
  const [key, base] = ATTR_STAT[attr] ?? [attr, 0];
  return { key, base };
}

/** Целое ли это число по смыслу (прочность, стопка). */
export function statInt(k: string): boolean {
  return k === 'durability';
}
