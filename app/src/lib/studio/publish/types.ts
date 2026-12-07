// Студия: publish — типы ядра (app/src-tauri/src/studio_publish*.rs, serde camelCase).

export type Severity = 'fatal' | 'warning' | 'info';
export type Preset = '' | 'weak' | 'normal' | 'pretty' | 'mine';
export type Target = 'modrinth' | 'curseforge';
export type Decision = 'link' | 'embed' | 'blocked' | 'skip';
export type LicenseClass = 'open' | 'closed' | 'unknown';
export type Badge = 'verified' | 'stale' | 'none';

export interface Server {
  name: string;
  address: string;
}

export interface Book {
  title: string;
  author: string;
  pages: string[];
}

export interface FirstRun {
  preset: Preset;
  authorKeys: boolean;
  overrides: Record<string, string>;
  servers: Server[];
  book: Book | null;
  menu: { panorama: boolean; music: boolean; logo: boolean };
}

export interface Trial {
  at: string;
  launcher: string;
  fingerprint: string;
  /** author — запуск автора; bench — стенд команды */
  kind: 'author' | 'bench';
  reachedMenu: boolean;
  secondsToMenu: number | null;
  crashed: boolean;
  crashTitle: string | null;
  mods: number;
  renderer: string | null;
}

export interface Release {
  version: string;
  at: string;
  changelog: string;
  fingerprint: string;
  mods: number;
  snapshotId: string | null;
}

export interface PublishState {
  name: string;
  summary: string;
  description: string;
  author: string;
  versionDraft: string;
  changelogDraft: string;
  firstRun: FirstRun;
  ownMods: string[];
  releases: Release[];
  trials: Trial[];
}

export type Patch = Partial<Pick<PublishState, 'name' | 'summary' | 'description' | 'author' | 'versionDraft' | 'changelogDraft' | 'firstRun' | 'ownMods'>>;

export interface ModChange {
  name: string;
  from: string | null;
  to: string | null;
}

export interface Changes {
  added: ModChange[];
  removed: ModChange[];
  updated: ModChange[];
  filesAdded: string[];
  filesRemoved: string[];
  filesChanged: string[];
  base: string | null;
}

export interface VersionHint {
  patch: string;
  minor: string;
  major: string;
  suggest: 'patch' | 'minor' | 'major';
  why: string;
}

export interface Verified {
  at: string;
  launcher: string;
  fingerprint: string;
  version: string | null;
  bench: string;
}

export interface FirstRunStatus {
  kubejs: boolean;
  menuMod: string | null;
  panoramaFaces: number;
  music: boolean;
  logo: boolean;
  /** своя иконка сборки и иконка стартовой книги */
  icon: boolean;
  bookIcon: boolean;
  /** настройки автора без клавиш и личного: [ключ options.txt, значение] */
  authorOptions: [string, string][];
  authorKeys: [string, string][];
  keyConflicts: [string, string[]][];
  /** Клавиши, которые стоит назначить новичку: [ключ, значение, зачем] — например, книга FTB Quests */
  suggestKeys: [string, string, string][];
  ships: string[];
  notes: string[];
}

export interface Overview {
  state: PublishState;
  minecraft: string;
  loader: string;
  loaderVersion: string;
  fingerprint: string;
  mods: number;
  modsBytes: number;
  files: number;
  filesBytes: number;
  badge: Badge;
  verified: Verified | null;
  lastRelease: Release | null;
  changes: Changes;
  hint: VersionHint;
  changelogSuggestion: string;
  firstRun: FirstRunStatus;
  launcher: string;
  /** lang-ключ → название из ru_ru игры и модов (английское, если русского нет) */
  names: Record<string, string>;
  /** клавиша мода → название мода */
  keyMods: Record<string, string>;
}

export interface Finding {
  severity: Severity;
  kind: string;
  title: string;
  detail: string;
  mods: string[];
  /** mods — вкладка «Моды»; export — таблица прав; none */
  action: 'mods' | 'export' | 'none';
}

export interface Diagnosis {
  findings: Finding[];
  verdict: 'ok' | 'warning' | 'fatal';
  checkedAt: string;
  fingerprint: string;
  mods: number;
  elapsedMs: number;
}

export interface PlanFile {
  file: string;
  name: string;
  version: string | null;
  size: number;
  license: string | null;
  licenseClass: LicenseClass;
  foundOn: 'modrinth' | 'curseforge' | 'both' | 'none';
  decision: Decision;
  reason: string;
}

export interface Plan {
  target: Target;
  files: PlanFile[];
  links: number;
  embedded: number;
  blocked: number;
  online: boolean;
}

export interface ExportResult {
  path: string;
  bytes: number;
  plan: Plan;
  /** своя иконка рядом с архивом — для страницы на площадке */
  icon: string | null;
}

export interface PageDraft {
  markdown: string;
  screenshots: string[];
}

export interface Stats {
  available: boolean;
  catalogId: string | null;
  reason?: string;
  /** Когда появятся на сайте: суммы за период; null — меньше порога (10), не показываем */
  days?: number;
  installs?: number | null;
  launches?: number | null;
  menuRate?: number | null;
  crashRate?: number | null;
  daily?: { installs: number[]; crashes: number[] };
  byVersion?: {
    version: string;
    launches: number | null;
    menuRate: number | null;
    crashRate: number | null;
  }[];
  crashGroups?: { title: string; share: number; hint: string }[];
}

/** «Глазами игрока»: что получит новичок (studio_publish_first_run_preview). */
export interface FirstRunPreview {
  optionsTxt: string;
  book: string | null;
  status: FirstRunStatus;
  /** data: URL; стороны 0–3 — кольцо панорамы вокруг игрока; null — картинки нет или она больше 3 МБ */
  menu: { panorama: (string | null)[]; logo: string | null; icon: string | null; bookIcon: string | null };
}

export type MenuKind = 'panorama_0' | 'panorama_1' | 'panorama_2' | 'panorama_3' | 'panorama_4' | 'panorama_5' | 'music' | 'logo' | 'icon' | 'book_icon';
