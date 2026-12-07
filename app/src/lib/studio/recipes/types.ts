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
}

export interface Change {
  area: 'recipe' | 'remove' | 'unify' | 'loot' | 'ore' | 'spawn' | 'trade';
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
}

export type QueryWhat = 'recipes' | 'loot' | 'ores' | 'spawns' | 'trades' | 'items' | 'stop';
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
