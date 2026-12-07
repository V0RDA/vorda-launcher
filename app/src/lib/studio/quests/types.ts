// Студия: quests — модель книги FTB Quests, как её отдаёт ядро (src-tauri/src/studio_quests/book.rs → model()).
// Id квестов/глав/задач — 16 hex в верхнем регистре; новые объекты интерфейс помечает `new:…`, ядро выдаёт им id.

export interface ItemRef {
  id: string;
  count: number;
  /** У предмета есть NBT/компоненты — ядро их сохранит, если предмет не меняли */
  nbt?: boolean;
  /** Своя картинка: текстура `vorda_studio:textures/studio/….png` (предмет ftbquests:custom_icon) */
  texture?: string;
}

export type TaskType = 'item' | 'kill' | 'advancement' | 'dimension' | 'checkmark' | 'structure' | 'biome' | 'xp' | 'observation' | 'location' | 'stat' | string;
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
  /** observation: 0 — блок, 1 — тег блоков, 5 — существо; timer — сколько тиков смотреть */
  observe?: number;
  timer?: number;
  /** location: угол области и её размер (x, y, z), измерение — в target */
  pos?: number[];
  size?: number[];
  ignoreDim?: boolean;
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
  /** только при сохранении: как квест подписан в интерфейсе — для сводки «Квест «…» изменён» */
  label?: string;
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

/** Картинка на холсте главы (ChapterImage FTB Quests): декор, логотип, плашка. Координаты — в клетках квестов. */
export interface ChapterImage {
  /** номер в файле (-1 — новая): ядро берёт старый узел и сохраняет чужие поля */
  k: number;
  /** центр (или левый верхний угол, если corner) */
  x: number;
  y: number;
  width: number;
  height: number;
  /** градусы, по часовой */
  rotation: number;
  /** `ns:textures/….png` или спрайт `ns:item/…` */
  image: string;
  /** подсказка при наведении, строки */
  hover: string[];
  click: string;
  /** RGB без прозрачности, белый — без окраски */
  color: number;
  /** 0–255 */
  alpha: number;
  /** слой: больше — выше */
  order: number;
  /** показывать, когда открыт этот квест (id) */
  dependency: string;
  corner: boolean;
  /** видно только в режиме редактора FTB */
  dev: boolean;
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
  /** скрыть линии зависимостей у всех квестов главы */
  hideLines?: boolean;
  images?: ChapterImage[];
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
  /** только при сохранении: тема FTB Quests (фон, линии, рамки) — ключ темы → значение, пусто = как у мода */
  theme?: { values: Record<string, string> };
}

export interface ThemeState {
  /** куда пишется: kubejs/assets | resourcepacks/vorda_studio_icons */
  place: string;
  values: Record<string, string>;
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
  icon: { id: string; count?: number; texture?: string } | null;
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
  icon: { id: string; count?: number; texture?: string } | null;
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
  /** нет в старых версиях лаунчера */
  theme?: ThemeState;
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
  item: 'Предмет',
  kill: 'Убить',
  advancement: 'Получить достижение',
  dimension: 'Попасть в измерение',
  checkmark: 'Галочка',
  structure: 'Найти постройку',
  biome: 'Побывать в биоме',
  xp: 'Набрать опыт',
  observation: 'Построить или поставить механизм',
  location: 'Дойти до места',
  stat: 'Статистика',
  // задачи FTB, которые Студия показывает, но не правит
  fluid: 'Жидкость',
  forge_energy: 'Энергия (FE)',
  energy: 'Энергия',
  tr_energy: 'Энергия (Tech Reborn)',
  gamestage: 'Стадия игры',
  custom: 'Своя проверка (скрипт)',
};

/** Виды задач для «+ Задача»: что делает игрок, пример. */
export const TASK_KINDS: { type: string; name: string; hint: string; example: string }[] = [
  { type: 'item', name: 'Предмет', hint: 'Принести или собрать предметы — можно не забирать их у игрока.', example: '16 пшеницы' },
  { type: 'kill', name: 'Убить', hint: 'Победить мобов из списка сборки.', example: '10 зомби' },
  { type: 'observation', name: 'Построить или поставить механизм', hint: 'Игрок смотрит на поставленный блок — так засчитывается постройка.', example: 'Механический пресс Create' },
  { type: 'advancement', name: 'Получить достижение', hint: 'Засчитывается, когда игрок получил достижение игры, мода или своё.', example: '«Каменный век»' },
  { type: 'structure', name: 'Найти постройку', hint: 'Зайти внутрь постройки мира.', example: 'Деревня, крепость Незера' },
  { type: 'biome', name: 'Побывать в биоме', hint: 'Оказаться в биоме или любом из группы.', example: 'Любые джунгли' },
  { type: 'dimension', name: 'Попасть в измерение', hint: 'Перейти в другое измерение.', example: 'Незер' },
  { type: 'location', name: 'Дойти до места', hint: 'Прийти в область с координатами.', example: 'Спавн: 0 64 0, 16×8×16' },
  { type: 'stat', name: 'Статистика', hint: 'Счётчик игры: пройти, прыгнуть, поймать рыбу.', example: 'Пройти 1000 м' },
  { type: 'checkmark', name: 'Галочка', hint: 'Игрок сам отмечает, что прочитал или сделал.', example: '«Прочитал правила»' },
];

export const REWARD_NAMES: Record<string, string> = {
  item: 'Предмет',
  xp: 'Опыт',
  xp_levels: 'Уровни опыта',
  command: 'Команда',
  random: 'Случайное из таблицы',
  loot: 'Сундук из таблицы',
  choice: 'Выбор из таблицы',
  all_table: 'Всё из таблицы',
  advancement: 'Достижение',
  toast: 'Сообщение',
  custom: 'Своя награда (скрипт)',
  gamestage: 'Стадия игры',
  stage: 'Стадия игры',
};

// ---------- справочник сборки (studio_quests_registry) ----------

export interface RegEntry {
  id: string;
  /** по-русски, иначе по-английски */
  name: string;
  en: string;
  /** пространство имён — мод */
  mod: string;
  /** предмет-иконка (яйцо призыва, иконка достижения) */
  icon?: string;
  desc?: string;
  /** вкладка достижения */
  tab?: string;
  frame?: string;
  criteria?: string[];
  tag?: boolean;
  /** статистика: cm | ticks | '' */
  unit?: string;
}

export interface Registry {
  version: number;
  /** [id, русское, английское] */
  items: [string, string, string][];
  entities: RegEntry[];
  advancements: RegEntry[];
  biomes: RegEntry[];
  structures: RegEntry[];
  dimensions: RegEntry[];
  stats: RegEntry[];
  /** пространство имён → название мода */
  mods: Record<string, string>;
}

export type RegKind = 'entities' | 'advancements' | 'biomes' | 'structures' | 'dimensions' | 'stats';
