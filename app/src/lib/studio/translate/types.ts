// Студия: translate — типы ответов ядра (src-tauri/src/studio_translate.rs) и сайта (site lib/studio-translate.mjs).

/** Откуда перевод строки: в самом моде, в ресурспаке автора, словарь игры, без букв, общий кэш VORDA, VORDA AI, вручную */
export type Origin = 'mod' | 'pack' | 'game' | 'same' | 'cache' | 'ai' | 'manual' | 'none';
export type LineKind = 'lang' | 'quest' | 'book';
export type RowFilter = 'all' | 'none' | 'ai' | 'manual' | 'unreviewed' | 'problems';

export interface Counts {
  total: number;
  mod: number;
  pack: number;
  game: number;
  same: number;
  cache: number;
  ai: number;
  manual: number;
  none: number;
  reviewed: number;
  problems: number;
}

export interface SourceRow {
  /** mod:<файл>, kubejs, quests, book:<ns>/<книга> */
  id: string;
  title: string;
  kind: LineKind;
  version: string | null;
  counts: Counts;
  note: string | null;
}

export interface Estimate {
  lines: number;
  unique: number;
  chars: number;
  minutes: number;
}

export interface Applied {
  at: string;
  snapshotId: string;
  lines: number;
  changed: string[];
}

export interface Report {
  minecraft: string;
  counts: Counts;
  sources: SourceRow[];
  quests: 'none' | 'lang' | 'inline';
  books: number;
  dataBooks: number;
  scriptLines: number;
  gameTerms: number;
  estimate: Estimate;
  applied: Applied | null;
}

export interface Summary {
  total: number;
  english: number;
  percentEnglish: number;
  applied: boolean;
  minutes: number;
}

export interface RowQuery {
  source?: string | null;
  filter: RowFilter;
  search: string;
  offset: number;
  limit: number;
}

export interface Row {
  id: string;
  source: string;
  kind: LineKind;
  key: string;
  en: string;
  ru: string | null;
  origin: Origin;
  ok: boolean;
  problem: string | null;
}

export interface RowPage {
  rows: Row[];
  total: number;
  filters: Record<RowFilter, number>;
}

export interface Edit {
  id: string;
  /** null — не менять текст (только отметка), '' — убрать свою правку */
  ru: string | null;
  ok?: boolean | null;
}

export interface RunOptions {
  ai: boolean;
  ids?: string[];
  sources?: string[];
  fresh?: boolean;
}

export interface RunStatus {
  running: boolean;
  phase: '' | 'lookup' | 'ai' | 'done';
  done: number;
  total: number;
  cache: number;
  ai: number;
  failed: number;
  stopped: string | null;
  error: string | null;
  remaining: number | null;
  finishedAt: string | null;
}

export interface ApplyReport {
  snapshotId: string;
  lines: number;
  changed: string[];
  pack: string;
}

/** Лимит VORDA AI на перевод (сайт: GET studio/translate/quota) */
export interface Quota {
  enabled: boolean;
  signedIn: boolean;
  plus: boolean;
  /** новых строк в сутки (готовое из кэша — без лимита) */
  daily: number;
  used: number;
  remaining: number;
  resetsAt: string;
  /** цена для игрока: пока бесплатно в пределах лимита */
  price: { free: boolean; text: string };
  plusDaily: number;
}
