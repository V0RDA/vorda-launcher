// Студия: quests — модель книги FTB Quests, как её отдаёт ядро (src-tauri/src/studio_quests/book.rs → model()).
// Id квестов/глав/задач — 16 hex в верхнем регистре; новые объекты интерфейс помечает `new:…`, ядро выдаёт им id.

export interface ItemRef {
  id: string;
  count: number;
  /** У предмета есть NBT/компоненты — ядро их сохранит, если предмет не меняли */
  nbt?: boolean;
}

export type TaskType = 'item' | 'kill' | 'advancement' | 'dimension' | 'checkmark' | 'structure' | 'biome' | 'xp' | string;
export type RewardType = 'item' | 'xp' | 'xp_levels' | 'command' | 'random' | 'loot' | 'choice' | 'all_table' | string;

export interface Task {
  id: string;
  type: TaskType;
  /** false — тип задачи из другого мода: правим только название, остальное ядро не трогает */
  known?: boolean;
  item: ItemRef | null;
  count: number;
  /** сущность / измерение / достижение / структура / биом */
  target: string;
  criterion?: string;
  consume?: boolean;
  title: string;
  /** 1.12: ещё столько предметов в задаче — Студия меняет только первый */
  more?: number;
}

export interface Reward {
  id: string;
  type: RewardType;
  known?: boolean;
  item: ItemRef | null;
  /** штук / очков опыта / уровней */
  count: number;
  command: string;
  /** id лут-таблицы (hex) для random | loot | choice | all_table */
  table: string;
  title: string;
  /** Пояснение, почему награда не правится (таблицы наград 1.12) */
  note?: string;
}

export interface Quest {
  id: string;
  x: number;
  y: number;
  size: number;
  shape: string;
  title: string;
  /** Как название покажет игра (если в книге ключ перевода `{…}`) */
  shown?: string | null;
  subtitle: string;
  description: string[];
  deps: string[];
  icon: ItemRef | null;
  optional: boolean;
  hideLines: boolean;
  tasks: Task[];
  rewards: Reward[];
  /** Сколько полей из других модов/версий у квеста (ядро сохранит их как есть) */
  extra?: number;
}

export interface QuestLink {
  id: string;
  linked: string;
  x: number;
  y: number;
}

export interface Chapter {
  id: string;
  file?: string;
  filename: string;
  title: string;
  shown?: string | null;
  subtitle: string[];
  group: string;
  icon: ItemRef | null;
  order: number;
  defaultShape: string;
  images?: number;
  links?: QuestLink[];
  quests: Quest[];
}

export interface Group {
  id: string;
  title: string;
  shown?: string | null;
}

export interface Table {
  id: string;
  title: string;
  shown?: string | null;
  file: string;
  size: number;
  items: ItemRef[];
}

export interface Book {
  /** legacy112 | folder116 | snbt | json5 */
  format: string;
  /** Почему править нельзя (старые форматы) — или null */
  readOnly: string | null;
  version: number;
  langMode: 'inline' | 'single' | 'split';
  lang: string;
  languages: string[];
  itemStyle: 'plain' | 'legacy' | 'modern';
  title: string;
  defaultShape: string;
  groups: Group[];
  chapters: Chapter[];
  tables: Table[];
  revs: Record<string, string>;
  problems: { file: string; error: string }[];
  /** Что в этом формате Студия не правит (1.12) — показывается автору */
  limits?: string[];
}

// ---------- достижения ----------

export type AdvFrame = 'task' | 'goal' | 'challenge';

export interface AdvCriterion {
  type: 'item' | 'kill' | 'dimension' | 'tick' | 'impossible';
  item?: string;
  count?: number;
  entity?: string;
  dimension?: string;
}

export interface Advancement {
  id: string;
  /** '' — корень вкладки, id соседа или полный `ns:path` */
  parent: string;
  title: string;
  description: string;
  icon: { id: string; count?: number } | null;
  frame: AdvFrame;
  hidden?: boolean;
  toast?: boolean;
  chat?: boolean;
  /** all — нужны все условия, any — любое */
  mode?: 'all' | 'any';
  criteria: AdvCriterion[];
  rewards: { xp?: number; loot?: string[]; function?: string };
  /** Положение в дереве на экране (игра раскладывает сама) */
  x?: number;
  y?: number;
}

export interface AdvTab {
  id: string;
  title: string;
  description: string;
  icon: { id: string; count?: number } | null;
  background: string;
  criteria?: AdvCriterion[];
  advs: Advancement[];
}

export interface AdvModel {
  tabs: AdvTab[];
}

export interface AdvState {
  model: AdvModel;
  /** куда поставлено в прошлый раз: kubejs | global | worlds | '' */
  target: string;
  folder: string;
  supported: boolean;
  kubejs: boolean;
  global: string | null;
  worlds: string[];
  files: string[];
}

export interface ModInfo {
  id: string;
  name: string;
}

export interface LoadResult {
  minecraft: string;
  loader: string;
  ftbInstalled: boolean;
  namespaces: string[];
  mods: ModInfo[];
  canUndo: boolean;
  undoAt: string;
  book: Book | null;
  bookError: string;
  adv: AdvState;
}

export interface SaveResult {
  files: string[];
  changes: string[];
  /** временный id интерфейса → id в книге */
  ids: Record<string, string>;
  snapshotId: string;
}

export interface AdvSaveResult {
  target: string;
  written: string[];
  removed: string[];
  snapshotId: string;
}

export interface ItemPage {
  total: number;
  rows: { id: string; tagSize?: number; items?: string[] }[];
  names: Record<string, string>;
}

export interface DraftOptions {
  namespace: string;
  title: string;
  size: number;
  rewards: 0 | 1 | 2;
  russian: boolean;
}

export const SHAPES = ['circle', 'square', 'hexagon', 'diamond', 'rsquare', 'pentagon', 'octagon', 'heart', 'gear'] as const;

export const SHAPE_NAMES: Record<string, string> = {
  '': 'как в главе',
  circle: 'круг',
  square: 'квадрат',
  hexagon: 'шестиугольник',
  diamond: 'ромб',
  rsquare: 'скруглённый',
  pentagon: 'пятиугольник',
  octagon: 'восьмиугольник',
  heart: 'сердце',
  gear: 'шестерня',
};

export const TASK_NAMES: Record<string, string> = {
  item: 'Принести предмет',
  kill: 'Убить',
  advancement: 'Достижение',
  dimension: 'Попасть в измерение',
  checkmark: 'Галочка',
  structure: 'Найти структуру',
  biome: 'Найти биом',
  xp: 'Набрать опыт',
};

export const REWARD_NAMES: Record<string, string> = {
  item: 'Предмет',
  xp: 'Опыт',
  xp_levels: 'Уровни опыта',
  command: 'Команда',
  random: 'Случайное из таблицы',
  loot: 'Сундук из таблицы',
  choice: 'Выбор из таблицы',
  all_table: 'Всё из таблицы',
};
