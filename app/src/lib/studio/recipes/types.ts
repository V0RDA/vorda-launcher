// Студия: recipes — типы данных ядра (src-tauri/src/studio_recipes/*.rs, serde camelCase).

export interface Fmt {
  minecraft: string;
  recipeDir: string;
  lootDir: string;
  itemTagsDir: string;
  datapacks: boolean;
  resultId: boolean;
  plainIngredients: boolean;
  ores: boolean;
  spawns: boolean;
  trades: boolean;
}

export interface Ingredient {
  options: string[];
  count: number;
  fluid: boolean;
}
export interface Out {
  item: string;
  count: number;
  chance: number;
  fluid: boolean;
}

export type RecipeGroup = 'shaped' | 'shapeless' | 'smelting' | 'blasting' | 'smoking' | 'campfire' | 'stonecutting' | 'smithing' | 'machine' | 'special';

export interface Recipe {
  id: string;
  type: string;
  group: RecipeGroup;
  inputs: Ingredient[];
  outputs: Out[];
  station?: string;
  pattern?: string[];
  key?: Record<string, Ingredient>;
  source: string;
}

export interface LootEntry {
  pool: number;
  entry: number;
  kind: 'item' | 'tag' | 'empty' | 'nested';
  name: string;
  weight: number;
  min: number;
  max: number;
  player: boolean;
}
export interface Drop {
  item: string;
  chance: number;
  min: number;
  max: number;
  player: boolean;
}
export interface Loot {
  id: string;
  kind: string;
  drops: Drop[];
  entries: LootEntry[];
  rolls: [number, number][];
  source: string;
}

export interface Ore {
  id: string;
  blocks: string[];
  size: number;
  perChunk: number;
  minY: number;
  maxY: number;
  shape: string;
  dimension: string;
  biomes: number;
  known: boolean;
  source: string;
}

export interface SpawnRule {
  fileKind: 'biome' | 'modifier';
  file: string;
  category: string;
  weight: number;
  min: number;
  max: number;
}
export interface Spawn {
  entity: string;
  category: string;
  biomes: number;
  weightMin: number;
  weightMax: number;
  groupMin: number;
  groupMax: number;
  rules: SpawnRule[];
}

export interface Trade {
  id: string;
  profession: string;
  level: number;
  wants: [string, number][];
  gives: [string, number];
  maxUses: number;
  xp: number;
  complex: boolean;
  source: string;
}

export interface Conflict {
  key: string;
  group: string;
  recipes: string[];
  outputs: string[];
  sources: string[];
}

export interface Form {
  form: string;
  tags: string[];
  items: string[];
  main: string;
}
export interface Material {
  name: string;
  forms: Form[];
  mods: string[];
  recipes: number;
  ores: string[];
}

// ---------- правки автора (Spec)

export type RecipeKind =
  | 'shaped'
  | 'shapeless'
  | 'smelting'
  | 'blasting'
  | 'smoking'
  | 'campfire'
  | 'stonecutting'
  | 'smithing'
  | 'create:pressing'
  | 'create:crushing'
  | 'create:milling'
  | 'create:cutting'
  | 'create:splashing'
  | 'create:haunting'
  | 'create:mixing';

export interface NewRecipe {
  name: string;
  kind: RecipeKind;
  pattern: string[];
  key: Record<string, string>;
  ingredients: string[];
  result: string;
  count: number;
  experience: number;
  time: number;
  replaces: string | null;
}
export interface UnifyRule {
  material: string;
  main: Record<string, string>;
  others: string[];
  disableOres: string[];
}
export interface LootEntryEdit {
  pool: number;
  entry: number;
  weight: number | null;
  min: number | null;
  max: number | null;
  remove: boolean;
}
export interface LootAdd {
  pool: number;
  item: string;
  weight: number;
  min: number;
  max: number;
}
export interface LootEdit {
  table: string;
  entries: LootEntryEdit[];
  add: LootAdd[];
}
export interface OreEdit {
  feature: string;
  perChunk: number | null;
  minY: number | null;
  maxY: number | null;
  size: number | null;
  off: boolean;
}
export interface SpawnEdit {
  entity: string;
  weight: number | null;
  min: number | null;
  max: number | null;
  off: boolean;
}
export interface TradeEdit {
  id: string | null;
  profession: string;
  level: number;
  wants: string;
  wantsCount: number;
  gives: string;
  givesCount: number;
  maxUses: number;
  remove: boolean;
}

export type Target = 'auto' | 'worlds' | 'global' | 'kubejs';

export interface Spec {
  schema: number;
  target: Target;
  recipes: NewRecipe[];
  removed: string[];
  unify: UnifyRule[];
  loot: LootEdit[];
  ores: OreEdit[];
  spawns: SpawnEdit[];
  trades: TradeEdit[];
  auPriorities: string[];
  /** «Характеристики»: правки чисел → патч агента VORDA Balance */
  stats: StatEdit[];
}

/** Правка одного числа предмета (или моба) — как у агента: param `attr:<атрибут>@<слот>` / `max_damage`; from/to — сырые значения (без базы игрока). */
export interface StatEdit {
  kind: 'item' | 'entity';
  id: string;
  param: string;
  from: number | null;
  to: number;
}

export interface Change {
  area: 'recipe' | 'remove' | 'unify' | 'loot' | 'ore' | 'spawn' | 'trade' | 'stat';
  id: string;
  title: string;
  was: string;
  now: string;
  works: string;
  icon?: string;
}

export interface Targets {
  worlds: string[];
  global: { name: string; folder: string } | null;
  kubejs: string | null;
  recommended: Exclude<Target, 'auto'>;
}
export interface AuInfo {
  file: string;
  modPriorities: string[];
  priorityOverrides: Record<string, string>;
}

export interface Overview {
  minecraft: string;
  loader: string;
  fmt: Fmt;
  counts: Record<'recipes' | 'loot' | 'tags' | 'ores' | 'spawns' | 'trades' | 'items' | 'mods', number>;
  readMs: number;
  read: ReadInfo;
  /** Сборка ещё читается (данные — по уже прочитанным модам или пустые) */
  loading?: Progress;
  /** Конфликты и одинаковые материалы ещё считаются в фоне (списки пустые) */
  analyzing?: boolean;
  skipped: number;
  targets: Targets;
  au: AuInfo | null;
  create: boolean;
  conflicts: Conflict[];
  materials: Material[];
  names: Record<string, string>;
  mods: [string, string][];
  applied: Spec;
  appliedTarget: string;
  appliedAt: string;
  draft: Spec;
  changes: Change[];
  canUndo: boolean;
}

/** Как прочиталась сборка */
export interface ReadInfo {
  ms: number;
  roots: number;
  /** Сколько модов взято из кэша разбора на диске (.vorda) */
  cached: number;
  extractMs: number;
  buildMs: number;
  threads: number;
}
/** Ход чтения сборки: «прочитано 34 из 120 модов · BetterEnd» */
export interface Progress {
  done: number;
  total: number;
  current: string;
  cached: number;
  ms: number;
  /** Уже есть список по прочитанным модам */
  partial: boolean;
  /** Этап: list — список модов (total — JAR в папке), mods — разбор модов (done из total), build — сборка тегов,
   *  рецептов, добычи, генерации мира */
  stage?: 'list' | 'mods' | 'build' | '';
}

export type QueryWhat = 'recipes' | 'loot' | 'ores' | 'spawns' | 'trades' | 'items' | 'statmods' | 'stats' | 'statsnap' | 'statpool' | 'stop';
export interface Query {
  what: QueryWhat;
  text?: string;
  filter?: string;
  offset?: number;
  limit?: number;
}
export interface ItemRow {
  id: string;
  tagSize: number;
  items: string[];
}
export interface Page<T> {
  total: number;
  rows: T[];
  /** Русские названия предметов и `#тегов` */
  names: Record<string, string>;
  /** Русские названия остального: ключ `вид:id` — `loot:…`, `entity:…`, `feature:…`, `dimension:…`, `profession:…` */
  titles?: Record<string, string>;
  /** Сборка ещё читается: строки — по уже прочитанным модам */
  loading?: Progress;
}

export interface PlannedFile {
  path: string;
  status: 'new' | 'changed' | 'removed';
  bytes: number;
  preview: string;
}
export interface DraftReport {
  changes: Change[];
  conflicts: Conflict[];
  warnings: string[];
  error: string | null;
  /** Ошибка про «куда записать» (нет миров, нет KubeJS…) — это решает хозяин, гостю «Студии вдвоём» не показываем */
  errorWhere?: boolean;
  target: string;
  files: PlannedFile[];
}
export interface ApplyReport {
  target: string;
  written: string[];
  removed: string[];
  snapshotId: string;
  warnings: string[];
}

// «Характеристики»: оружие, броня, инструменты, магия модов и их настройки баланса в конфигах
export type StatGroup = 'weapon' | 'armor' | 'tool' | 'magic';
export interface StatMod {
  id: string;
  name: string;
  groups: Partial<Record<StatGroup, number>>;
  /** Настроек, похожих на характеристики (урон, прочность, мана…) */
  statSettings: number;
  settings: number;
}
export interface StatItem {
  kind: 'item';
  id: string;
  group: StatGroup;
  /** damage, speed, durability, armor, toughness, knockback, mining */
  stats: Record<string, number>;
  /** Во сколько раз больше медианы группы по сборке */
  vs: Record<string, number>;
  /** Откуда числа: snapshot — снимок из игры, vanilla — таблица ванили; пусто — не удалось прочитать */
  src: 'vanilla' | 'snapshot' | '';
  /** Как править (только из снимка): параметр → {param агента, from — сырое без патча, base — прибавка для показа} */
  edit?: Record<string, StatEditInfo>;
  /** Предмет уже под патчем: значения до него (для показа) */
  was?: Record<string, number>;
}
export interface StatEditInfo {
  param: string;
  from: number;
  base: number;
}
/** Снимок агента: можно ли, идёт ли, свежий ли, итог патча из игры */
export interface StatSnap {
  state: 'unsupported' | 'none' | 'running' | 'ready' | 'stale' | 'error';
  reason?: string;
  elapsedMs?: number | null;
  error?: string | null;
  at?: string | null;
  ms?: number | null;
  items?: number | null;
  agentInPack?: string | null;
  patches?: StatPatchState[];
  /** строк в применённом патче */
  applied?: number;
  draft?: number;
}
export interface StatPatchState {
  file: string;
  index: number;
  kind: string;
  id: string;
  param: string;
  from?: number;
  to?: number;
  now?: number;
  state: 'applied' | 'stale' | 'missing' | 'unsupported' | 'invalid';
  reason?: string;
}
/** Все значения параметра по группе во всей сборке (по убыванию) — «место в сборке» */
export interface StatPool {
  group: StatGroup;
  stat: string;
  values: number[];
}
export interface StatPlace {
  /** config — config/, defaults — defaultconfigs/ (для новых миров), world — serverconfig мира */
  scope: 'config' | 'defaults' | 'world';
  world: string;
  rel: string;
  raw: string;
}
export interface StatSetting {
  kind: 'config';
  mod: string;
  file: string;
  key: string;
  value: number | boolean;
  int: boolean;
  range: [number | null, number | null] | null;
  comment: string;
  /** Что за параметр по словам ключа: damage, durability, mana, cooldown… или пусто */
  stat: string;
  places: StatPlace[];
  /** Копии в config, defaultconfigs и мирах расходятся */
  differs: boolean;
}
