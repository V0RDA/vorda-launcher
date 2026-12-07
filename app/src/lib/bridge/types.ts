// Типы моста UI ↔ Rust. Источник правды — docs/BRIDGE.md (сессия «Ядро Rust»).
// Пока контракт не готов, здесь — ожидания интерфейса; расхождения
// перечислены в docs/reports/ui.md. Имена команд — snake_case, аргументы — camelCase.

import type { LoaderVersion } from '../logic/loaderVersions';
import type { MemPlan } from '../logic/memory';
export type { LoaderVersion, MemPlan };
// Ворды, VORDA+, Мастерская, профиль, свой аватар — отдельный файл сессии «Мастерская и профиль»
import type { ShopCommands, ChallengeRunState } from './shop';
import type { WatchCommands } from './watch';
import type { MonetizeCommands } from './monetize';
import type { Quests2Commands, TrialRun } from './quests2';
import type { AtelierCommands } from './atelier';
import type { InviteLinkCommands } from './invite-links';
import type { GuideCommands } from './guide';
import type { ChatCommands } from './chat';
import type { HostingCommands } from './hosting';
import type { MigrateCommands } from './migrate';
import type { SelftestCommands } from './selftest';
import type { FilmingCommands } from './filming';
import type { CompanyCommands } from './company';
import type { GenesisCommands } from '../genesis/types';
export * from './migrate';
export * from './selftest';
export * from './filming';
export * from './company';
export * from './hosting';
export * from './shop';
export * from './watch';
export * from './monetize';
export * from './quests2';
export * from './atelier';
export * from './invite-links';
export * from './chat';

export type Effect = 'embers' | 'snow' | 'leaves' | 'sparks' | 'bubbles' | 'stars' | 'aurora' | 'none';
export type Loader = 'Forge' | 'NeoForge' | 'Fabric' | 'Quilt' | 'Vanilla';
export type Genre = 'rpg' | 'survival' | 'technology' | 'performance' | 'pokemon' | 'horror' | 'skyblock' | 'cozy' | 'other';
export type Fit = 'good' | 'maybe' | 'bad' | 'unknown';
export type Gfx = 'auto' | 'beauty' | 'balance' | 'low';
export type Accent = 'copper' | 'patina' | 'amethyst' | 'frost';
export type WindowSize = '1280x720' | '1366x768' | '1390x930' | '1440x900' | '1920x1080';

export interface SystemInfo {
  ramMb: number;
  cpuName: string;
  cpuThreads: number;
  gpuName: string | null;
  /** BRIDGE 1.7: ядро считает ПК слабым (RAM < 7,5 ГБ или меньше 4 потоков) */
  weak?: boolean;
  disks: { path: string; label: string; freeMb: number; totalMb: number }[];
  /** Linux-порт: ОС лаунчера (старое ядро не присылает — значит Windows) */
  platform?: 'windows' | 'linux';
  /** Где хранится вход: DPAPI, Secret Service (GNOME Keyring/KWallet) или зашифрованный файл */
  secretStorage?: 'dpapi' | 'secret-service' | 'encrypted-file' | 'unknown';
  /** Не null — показать игроку (на Linux без хранилища ключей вход лежит в зашифрованном файле) */
  secretWarning?: string | null;
  /** L12: все видеокарты (встроенная и дискретная) */
  gpus?: { name: string; vendor: string; vramMb: number; discrete: boolean }[];
  /** L12: видеокарта для игры при автовыборе мощной; hybrid — встроенная + дискретная (нужен переключатель) */
  gameGpu?: { name: string; discrete: boolean; hybrid: boolean; forced: boolean; note: string } | null;
}

export interface Preferences {
  // Игра
  storagePath: string;
  memoryMb: number;
  memoryAuto: boolean;
  javaPath: string | null;
  autoTune: boolean;
  lowPcGame: boolean;
  closeOnLaunch: boolean;
  // Интерфейс
  accent: Accent;
  gfx: Gfx;
  /** system — как в Windows; full — анимации всегда; reduced — всегда меньше движения */
  motion: 'system' | 'full' | 'reduced';
  keyHints: boolean;
  /** Масштаб интерфейса, % (28.11: 90–150, шаг 5 — logic/uiScale.ts) — хранится у лаунчера, не в ядре */
  uiScale?: number;
  /** Сезонная тема (зима 1.12–15.01): auto — по датам, on — всегда, off — выключена. Хранится у лаунчера. */
  season?: 'auto' | 'on' | 'off';
  windowSize: WindowSize;
  clock24: boolean;
  // Звук
  sfx: boolean;
  sfxVolume: number; // 0–100
  music: boolean;
  musicVolume: number; // 0–100
  // Поведение
  dnd: boolean;
  sleepEnabled: boolean;
  // Приватность
  shareActivity: boolean;
  usageStats: boolean;
  cardEffects: boolean;
  // Обновления
  betaChannel: boolean;
  // Первый запуск
  onboarded: boolean;
  likedGenres: Genre[];
  /** BRIDGE 1.5: окно игры — на весь экран или в окне заданного размера (у сборки можно переопределить) */
  gameFullscreen: boolean;
  gameWidth: number;
  gameHeight: number;
  /** BRIDGE 1.7: FPS-бустер во всех сборках (у сборки можно включить или выключить отдельно) */
  boost?: boolean;
  /** L12: запускать игру на мощной (дискретной) видеокарте — ядро пишет настройку Windows для javaw.exe (по умолчанию да) */
  discreteGpu?: boolean;
  /** Сверка с 1.x (29.11): были в «Настройках → Игра» 1.x; ядро читает (prefs.rs), переключателей не было */
  /** ставить мод VORDA Nexus в подходящие сборки (по умолчанию да) */
  vordaMod?: boolean;
  /** русский язык игры и модов при установке и запуске (по умолчанию да) */
  autoRussian?: boolean;
  /** открывать мир друзьям через VORDA Link сразу при входе в мир (по умолчанию нет) */
  autoOpenWorld?: boolean;
}

/** FPS-бустер (BRIDGE 1.7, ядро boost.rs): замер Nexus за первые 2 минуты в мире — медиана по запускам */
export interface BoostSide {
  avgFps: number;
  low1: number;
  runs: number;
}
export interface BoostReport {
  before: BoostSide | null;
  after: BoostSide | null;
  /** bench — честный замер (одна сцена, два запуска подряд); play — первые 2 минуты обычной игры */
  kind?: 'bench' | 'play';
  /** потолок кадров (лимит FPS или VSync), в который упёрлись — разница не видна; null — не упёрлись */
  capped?: number | null;
  /** не шум: честный замер или ≥ 2 запусков с каждой стороны */
  confident?: boolean;
  /** «было» есть, но при других настройках игры — нужен новый замер */
  mismatch?: boolean;
  /** честный замер: когда и в каком мире */
  at?: string;
  world?: string;
}
/** Профиль ПК для бустера (ядро boost_profile.rs) */
export interface BoostPc {
  tier: 'weak' | 'medium' | 'strong';
  gpuClass: 'unsupported' | 'integrated' | 'entry' | 'strong' | 'unknown';
  gpu: string;
  ramGb: number;
  threads: number;
  laptop: boolean;
  gameOnIntegrated: boolean;
  /** «Слабый ПК: встроенная Intel UHD Graphics 620, 8 ГБ памяти, 4 потока» */
  summary: string;
}
/** Что бустер поменял — по-русски */
export interface BoostChange {
  kind: 'mod' | 'option' | 'jvm';
  title: string;
  text: string;
}
/** Пульс сборки (docs/features/pulse.md, ядро pulse.rs): какой мод тормозил игру и что с этим сделать */
export interface PulseModShare {
  id: string;
  jar: string;
  /** доля времени кадра и тика сервера во время лагов, 0…1 */
  frame: number;
  tick: number;
  kind: string;
}
export interface PulseCulprit {
  id: string;
  name: string;
  file: string | null;
  share: number;
  percent: number;
  /** frame — время кадра, tick — время тика сервера */
  where: 'frame' | 'tick';
  kind: string;
  kindLabel: string;
  /** mod — обычный; engine — рендер/оптимизация; library — библиотека; vorda — VORDA Nexus */
  role: 'mod' | 'engine' | 'library' | 'vorda';
  /** от него зависят — выключать нельзя */
  requiredBy: string[];
  clientOnly: boolean;
}
export interface PulseAction {
  id: 'disable' | 'replace' | 'boost' | 'memory';
  title: string;
  detail: string;
  primary: boolean;
  file?: string;
  to?: { modrinth: string; name: string; modId: string; versionId: string; version: string; why: string };
  memoryMb?: number;
  /** выключение мода, который может добавлять блоки в миры (лаунчер сохранит снимок мира) */
  worldRisk?: boolean;
}
export interface PulseAdvice {
  laggy: boolean;
  enoughData: boolean;
  lagSeconds: number;
  fpsLagSeconds: number;
  tpsLagSeconds: number;
  avgFps: number;
  normalFps: number;
  minFps: number;
  worstMspt: number;
  gcShare: number;
  gpuShare: number;
  culprit: PulseCulprit | null;
  actions: PulseAction[];
  explain: string;
  aiPrompt: string;
}
export interface PulseSession {
  at: string;
  minutes: number;
  avgFps: number;
  normalFps: number;
  minFps: number;
  avgMspt: number;
  fpsLagSeconds: number;
  tpsLagSeconds: number;
  laggy: boolean;
  top: PulseModShare | null;
  kinds: Record<string, number>;
  applied: PulseAction['id'] | null;
}
export interface PulseStatus {
  report: { updatedAt: string; sessionSeconds: number; overheadPct: number; samples: { render: number; server: number }; modVersion: string } | null;
  advice: PulseAdvice | null;
  history: PulseSession[];
  /** карточка после игры ждёт игрока */
  card: boolean;
  canUndo: boolean;
}
export interface PulseApplied {
  ok: boolean;
  message: string;
  snapshotId: string;
  verdict?: string;
}
/** Событие после игры с лагами */
export interface PulseEvent {
  slug: string;
  lagSeconds: number;
  top: PulseModShare | null;
}

export interface BoostStatus {
  global: boolean;
  /** у сборки: on | off | inherit (как в общих) */
  pack: 'on' | 'off' | 'inherit';
  enabled: boolean;
  /** off — выключен; ready — включится при запуске; measuring — меряем «до»; active — работает; disabled — выключили сами */
  state: 'off' | 'ready' | 'measuring' | 'active' | 'disabled';
  /** почему выключили сами: slower — стало медленнее, crash — игра вылетела */
  reason: 'slower' | 'crash' | 'stuck' | null;
  mods: string[];
  skipped: string[];
  report: BoostReport;
  pc?: BoostPc;
  changes?: BoostChange[];
  /** что бустер сделает на этом ПК (пока выключен) */
  preview?: string[];
  /** советы под этот ПК — только подсказки, систему лаунчер не меняет */
  advice?: { id: string; text: string }[];
  /** идёт честный замер: какой запуск следующий и в какой мир */
  bench?: { phase: 'before' | 'after'; world: string; seconds: number } | null;
  /** можно запустить честный замер (Nexus в сборке уже мерил FPS и умеет это) */
  benchAvailable?: boolean;
  latestWorld?: string | null;
}

/** Испытания VORDA на серверах VORDA (docs/quests/CHALLENGES.md, сайт: GET challenges) */
export interface ChallengeItem {
  id: string;
  kind: string;
  title: string;
  text: string;
  rank: string;
  limitMinutes: number;
  players: number;
  reward: number;
  /** сколько ещё дадут на этой неделе (раз в неделю за испытание) */
  rewardThisWeek: number;
  /** твой лучший результат и рекорд недели: время в мс или очки */
  best: { timeMs?: number; score?: number } | null;
  record: { timeMs?: number; score?: number; nickname?: string } | null;
}
export interface ChallengesBoard {
  enabled: boolean;
  server: string | null;
  week: string;
  items: ChallengeItem[];
  caps: { weekly: number; left: number } | null;
}

/* ---------- Аккаунты ---------- */
export interface VordaAccount {
  id: string;
  nick: string;
  email: string;
  avatar: AvatarId;
  level: number;
  plus: boolean;
}
export type AvatarId = 'traveler' | 'knight' | 'mage' | 'fox' | 'creeper' | 'ender';

export type GameAccountKind = 'microsoft' | 'elyby' | 'offline';
export interface GameAccount {
  id: string;
  kind: GameAccountKind;
  name: string;
  uuid: string;
  skinUrl: string | null;
  /** Скин «Алекс» (тонкие руки). */
  slim: boolean;
  capeUrl: string | null;
  active: boolean;
  /** Вход устарел — нужно войти заново. */
  stale: boolean;
}
/** Код ошибки входа игрового аккаунта (BRIDGE §12). Кнопки-действия — в lib/logic/gameAuth.ts. */
export type GameAuthFailureCode =
  | 'config'
  | 'not-approved'
  | 'no-xbox'
  | 'child'
  | 'age-check'
  | 'region'
  | 'no-license'
  | 'no-profile'
  | 'declined'
  | 'expired'
  | 'invalid'
  | 'totp'
  | 'banned'
  | 'rate-limit'
  | 'network'
  | 'server'
  /** Окно входа Microsoft не дошло до конца (таймаут) — предложить вход кодом устройства. */
  | 'window';
export interface GameAuthStatus {
  /** false — client id Microsoft не задан в сборке: «Вход Microsoft скоро». */
  microsoftReady: boolean;
  elybyReady: boolean;
}
export type MsPoll =
  | { state: 'pending' }
  | { state: 'expired' }
  | { state: 'failed'; error: string; code: GameAuthFailureCode }
  | { state: 'done'; account: GameAccount };
export type ElyLoginResult = { ok: true; account: GameAccount } | { ok: false; error: string; code: GameAuthFailureCode };

/** Код ошибки входа. Тексты и кнопки-действия — в lib/logic/auth.ts. */
export type AuthErrorCode =
  | 'bad_credentials'
  | 'email_not_found'
  | 'email_taken'
  | 'email_invalid'
  | 'code_invalid'
  | 'code_expired'
  | 'link_already_used'
  | 'nick_taken'
  | 'nick_invalid'
  | 'password_weak'
  | 'rate_limited'
  | 'offline'
  | 'server';

/** message — готовый текст ядра на русском (BRIDGE: ошибки уже человеческие); если есть, показываем его */
export type AuthResult = { ok: true; account: VordaAccount } | { ok: false; code: AuthErrorCode; retryAfter?: number; message?: string };
export type StepResult = { ok: true } | { ok: false; code: AuthErrorCode; retryAfter?: number; message?: string };
export interface DeviceCode {
  userCode: string;
  verifyUrl: string;
  expiresIn: number;
  interval: number;
  /** Вход Microsoft без своего client id (L20): ядро открыло окно login.live.com, кода и ссылки нет. */
  window?: boolean;
}
export type DevicePoll = { state: 'pending' } | { state: 'expired' } | { state: 'done'; account: VordaAccount };

/* ---------- Каталог ---------- */
export interface PackSummary {
  id: string;
  name: string;
  phrase: string; // одна фраза до 90 знаков
  genres: Genre[];
  loader: Loader;
  version: string;
  versions: string[];
  modCount: number | null;
  ru: boolean;
  cover: string | null;
  author: string;
  downloads: number | null;
  effect: Effect;
  minRamMb: number | null;
  installable: boolean;
  friendsPlaying: FriendRef[];
  /** Оценка ядра «потянет ли ПК»; если нет — считаем сами (logic/filters fitFor) */
  fit?: Fit;
}
export interface FriendRef {
  id: string;
  nick: string;
  avatar: AvatarId;
  /** свой аватар друга (https://playvorda.ru/api/avatars/<hash>.png); нет — встроенный */
  avatarUrl?: string | null;
}
export type Sort = 'popular' | 'new' | 'name' | 'fit';
export interface CatalogFilters {
  genres: Genre[];
  version: string | null;
  loader: Loader | null;
  fitsMyPc: boolean;
  withFriends: boolean;
}
export interface CatalogQuery {
  text: string;
  filters: CatalogFilters;
  sort: Sort;
  offset: number;
  limit: number; // 48
}
export interface CatalogPage {
  items: PackSummary[];
  total: number;
  offset: number;
}
export interface PackDetail extends PackSummary {
  description: string;
  gallery: string[];
  doList: string[]; // «что делать в сборке» — только если есть в данных
  mods: string[];
  modsVerified: boolean;
  sizeMb: number | null;
}
export interface AiPick {
  pack: PackSummary;
  reason: string;
  /** L25: значки «почему» — иконка и 1–2 слова (вместо абзаца) */
  badges?: { icon: string; label: string }[];
}
/** L25: ответы карточками «Подобрать с VORDA AI» — без ввода текста; note — необязательное «Хочешь уточнить?» */
export interface AiPickAnswers {
  play: ('magic' | 'tech' | 'adventure' | 'bosses' | 'survival' | 'cozy' | 'horror' | 'space' | 'skyblock' | 'pokemon')[];
  with: 'solo' | 'duo' | 'group';
  difficulty: 'calm' | 'medium' | 'hard';
  size: 'light' | 'big';
  note?: string;
}

/* ---------- Библиотека ---------- */
export interface BlockedFile {
  name: string;
  fileName: string;
  website: string | null;
  /** mods | resourcepacks | shaderpacks | saves */
  folder: string;
}
export type InstanceState = 'ready' | 'installing' | 'update' | 'error' | 'running';
export interface Instance {
  slug: string;
  packId: string | null;
  name: string;
  phrase: string;
  loader: Loader;
  version: string;
  /** Версия загрузчика (null — ванильная или неизвестна) */
  loaderVersion: string | null;
  modCount: number | null;
  cover: string | null;
  effect: Effect;
  state: InstanceState;
  progress: number | null; // 0–1 при установке
  error: string | null;
  /** Файлы, которые автор запретил раздавать, а замены на Modrinth нет: скачать вручную (жалоба игрока, 22.11).
   * Ядро убирает файл из списка, как только он лежит в своей папке. */
  blocked?: BlockedFile[];
  playMinutes: number;
  lastPlayed: number | null; // мс
  worlds: WorldSave[];
  memoryMb: number | null; // null — авто
  favorite: boolean;
  /** Сводка последней проверки совместимости от ядра (null — ещё не проверялась) */
  verify?: { level: 'ok' | 'warning' | 'fatal'; fatal: number; warnings: number } | null;
  /** Предупреждение при создании: «не удалось проверить версию загрузчика (нет сети)» */
  warning?: string | null;
}
export interface WorldSave {
  id: string;
  name: string;
  lastPlayed: number | null;
  mode: string;
}
export type ContentKind = 'mod' | 'shader' | 'resourcepack';
export interface ContentItem {
  id: string;
  /** id мода из jar (для зависимостей и дублей) */
  modId?: string | null;
  kind: ContentKind;
  name: string;
  file: string;
  enabled: boolean;
  requires: string[];
  conflicts: string[];
}
/* ---------- Совместимость сборки (вердикт) ---------- */
export type Severity = 'fatal' | 'warning' | 'info';
export type IssueFix =
  | { kind: 'install_mod'; label: string; modId: string }
  | { kind: 'disable_mod'; label: string; file: string }
  | { kind: 'remove_file'; label: string; file: string }
  | { kind: 'loader_settings'; label: string }
  | { kind: 'repair'; label: string };
export interface Issue {
  id: string;
  severity: Severity;
  kind: 'missing' | 'conflict' | 'duplicate' | 'wrong_loader' | 'loader' | 'memory' | 'other';
  title: string; // «Не хватает мода EMI»
  detail: string; // что сломается и что сделать
  mods: string[];
  fix: IssueFix | null;
}
/** ok — «Готова к запуску», warning — «Может не запуститься», fatal — «Не запустится» (только по ядру) */
export interface Verdict {
  level: 'ok' | 'warning' | 'fatal';
  issues: Issue[];
  checkedAt: number;
}
/** Сырой отчёт ядра о содержимом (BRIDGE content_check) */
export interface ContentIssues {
  missing: { modId: string; requiredBy: string[] }[];
  /** severity — с ядра 1.3: мягкий конфликт Fabric (conflicts) — warning, жёсткий (breaks) — fatal */
  conflicts: { a: string; b: string; reason: string; severity?: 'fatal' | 'warning' }[];
  duplicates: { modId: string; files: string[] }[];
  wrongLoader?: { file: string; name: string; loader: string }[];
}
export interface ModHit {
  source: { kind: 'modrinth'; projectId: string } | { kind: 'curseforge'; projectId: number };
  name: string;
  summary: string;
  icon: string | null;
  downloads: number | null;
}
export interface ModInstallResult {
  ok: boolean;
  added: string[];
  skipped: string[];
  missing: string[];
  wrongLoader: string[];
  conflicts: string[];
  message: string;
  /** Проблемы совместимости: при fatal ядро откатило всё добавленное */
  issues?: Issue[];
}

export type ToggleResult =
  | { ok: true; changed: string[] }
  | { ok: false; reason: 'requires'; missing: string[] }
  | { ok: false; reason: 'required_by'; dependents: string[] }
  | { ok: false; reason: 'conflict'; with: string[] };
export interface Snapshot {
  id: string;
  label: string;
  kind: 'auto' | 'manual' | 'safe';
  createdAt: number;
  sizeMb: number;
}
export interface InstanceSettings {
  memoryMb: number | null;
  javaPath: string | null;
  jvmArgs: string;
  autoTune: boolean;
  lowPc: boolean;
  link: boolean;
  effect: Effect;
  /** Волна 3: полный экран у этой сборки; default — как в общих настройках */
  fullscreen: 'default' | 'on' | 'off';
  /** 0 — как в общих настройках */
  gameWidth: number;
  gameHeight: number;
}
export type Folder = 'root' | 'mods' | 'saves' | 'logs' | 'screenshots' | 'config';
export interface InstallProgress {
  id: string;
  name: string;
  progress: number; // 0–1
  speedKbs: number | null;
  stage: string;
  paused: boolean;
  done: boolean;
  error: string | null;
  /** Тихая строка статуса: «Качаем через зеркало VORDA…». Кнопок «Повторить» нет — ядро повторяет само */
  note: string | null;
  /** Проверка совместимости сразу после установки: fatal не отменяет установку, но запуск заблокирован */
  verdict?: Verdict | null;
  /** 29.11: задание ядра и папка сборки — чтобы запустить игру сразу после установки по ссылке друга */
  jobId?: string;
  slug?: string | null;
}

/* ---------- Игра ---------- */
export type GameState =
  | { state: 'idle' }
  /** L13: phase — этап ядра (GameEvent.phase), done/total — счётчик внутри этапа; bytes/bytesTotal — если ядро их пришлёт (скорость в МБ/с) */
  | { state: 'preparing'; slug: string; stage: string; progress: number; launchId?: string; phase?: string; done?: number; total?: number; bytes?: number; bytesTotal?: number }
  | { state: 'running'; slug: string; startedAt: number; launchId?: string; notice?: string | null }
  | { state: 'crashed'; slug: string; summary: string; reason?: 'mods' | 'java' | 'opengl' | 'download' | 'other'; verdict?: Verdict; launchId?: string };

/* ---------- Миры ---------- */
export interface World {
  id: string;
  name: string;
  kind: 'vorda' | 'cloud' | 'local';
  phrase: string;
  address: string | null;
  packId: string | null;
  cover: string | null;
  online: number | null; // null — нет API, не показываем
  maxOnline: number | null;
  since: string | null; // «с какого года идёт история»
}

/* ---------- Друзья ---------- */
/** Лента друзей (site/lib/friends-feed.mjs, 04.12): клипы Музея, редкие вещи, рекорды испытаний, открытый мир */
export type FeedKind = 'clip' | 'item' | 'rec' | 'world';
export type FeedReaction = 'fire' | 'wow' | 'gg';
export interface FeedItem {
  id: string;
  kind: FeedKind;
  at: number;
  user: FriendRef;
  reactions: Partial<Record<FeedReaction, number>>;
  mine: FeedReaction[];
  clip?: { id: string; title: string; durationMs: number | null; views: number; pack: string | null; url: string | null; poster: string | null };
  item?: { key: string; slot: string; id: string; name: string; rarity: string; source: string };
  record?: { challengeId: string; title: string; rank: string; timeMs: number | null; score: number | null; me: { timeMs: number | null; score: number | null } | null };
  /** Друг открыл мир: адреса нет — войти только по его приглашению («Попросить приглашение») */
  world?: { pack: string; minecraft: string; loader: string; guests: 'any' | 'licensed' };
}
export interface FeedPage {
  items: FeedItem[];
  /** курсор следующей страницы или null — дальше пусто */
  next: string | null;
}
/* ---------- Карточки и профиль друга (site/lib/friend-card.mjs, 06.12) ---------- */
/** Актуальный скин игрока (site/lib/skins.mjs): ключ кэша голов — хеш текстуры, адрес — по хешу, Skin+ — выбор */
export interface SkinRef {
  key: string;
  url: string;
  slim: boolean;
  skinplus: Record<string, unknown> | null;
}
export interface WornItem {
  slot: string;
  id: string;
  name: string;
  rarity: string;
}
/** Данные карточки друга (сверх Friend): уровень Тропы, надетое, значки, любимая сборка */
export interface FriendCardInfo {
  id: string;
  level: number | null;
  worn: WornItem[];
  badges: { id: string; tier?: number; rarity: string }[];
  fav: { name: string; hours: number } | null;
  /** актуальный скин; null — скин по умолчанию */
  skin?: SkinRef | null;
}
export interface FriendProfile {
  self: boolean;
  user: { id: string; nick: string; avatar: AvatarId; avatarUrl: string | null; mcName: string | null; mcType: string | null; since: number | null };
  level: { level: number; levels: number; season: string } | null;
  worn: WornItem[];
  /** сколько вещей в Мастерской; null — игрок скрыл витрину */
  owned: number | null;
  badges: { showcase: string[]; items: { id: string; tier?: number; rarity: string }[] };
  packs: { id: string; name: string; hours: number }[];
  totalHours: number;
  challenges: { id: string; title: string; rank: string; timeMs: number | null; score: number | null; me: { timeMs: number | null; score: number | null } | null }[];
  challengesDone: number;
  together: { games: number; last: number | null; pack: string | null } | null;
  wall: { canWrite: boolean; why: string | null };
  skin?: SkinRef | null;
}
export interface WallComment {
  id: string;
  text: string;
  at: number;
  author: string;
  /** картинка автора: свой аватар или встроенный */
  avatar: string;
  mine: boolean;
  canDelete: boolean;
}
export interface WallPage {
  items: WallComment[];
  total: number;
  more: boolean;
  canWrite: boolean;
  why: string | null;
}
/** Друг просит позвать его в мой мир (POST invites/ask у него → GET invites → asks у меня) */
export interface InviteAsk {
  from: FriendRef;
  at: number;
  expiresAt: number;
}
export type Presence = 'online' | 'playing' | 'away' | 'offline';
export interface Friend extends FriendRef {
  presence: Presence;
  activity: string | null; // «Играет в Immortal»
  packId: string | null;
  joinable: boolean;
  lastSeen: number | null;
  /** Кого пускает его открытый мир: 'licensed' — только с лицензией (в сборке нет VORDA Nexus); null — не знаем */
  linkGuests?: 'any' | 'licensed' | null;
  /** Чем друг заходит в Minecraft (сайт: mcType/mcName у принятых друзей); null — не знаем */
  playingAs?: { kind: 'microsoft' | 'elyby' | 'vorda'; name: string } | null;
}
/** Подсказка поиска друга: friendship — уже друзья или висит заявка (requestedByMe — моя). */
export interface FriendHit extends FriendRef {
  byMinecraft: boolean;
  friendship: 'accepted' | 'pending' | null;
  requestedByMe: boolean;
}
export interface FriendRequest extends FriendRef {
  incoming: boolean;
  sentAt: number;
}
export interface Lobby {
  id: string;
  title: string;
  packId: string;
  packName: string;
  host: FriendRef;
  slots: number;
  members: number;
  lang: 'ru' | 'any';
  voice: boolean;
  note: string;
}
/** Комната пати из «Поиска пати» (сайт lobbies/<id>): участники, сборка, чат, голос — владелец 29.11 */
export interface LobbyRoom {
  id: string;
  title: string;
  ownerId: string;
  mine: boolean;
  joined: boolean;
  pack: { name: string; minecraft: string; loader: string; logo: string; source: string; projectId: string; mods: number };
  mode: string;
  size: number;
  tags: string[];
  note: string;
  voice: boolean;
  members: { id: string; nick: string; avatar: string; friend: boolean }[];
  messages: { id: string; userId: string; nick: string; text: string; at: string }[];
}
/** Новое лобби «Поиска пати» из своего пати (site/lib/service.mjs, POST lobbies) */
export interface LobbyCreate {
  title: string;
  pack: { name: string; minecraft: string; loader: string; source: string; projectId: string; mods: number; logo: string };
  mode: 'gather';
  size: number;
  tags: string[];
  note: string;
  voice: boolean;
}
/** Участник лобби для пати (ядро: lib.rs party_add_members) */
export interface LobbyMemberIn {
  id: string;
  nick: string;
  avatar: string;
  gameNick?: string;
}
export interface Invite {
  id: string;
  from: FriendRef;
  packId: string;
  packName: string;
  world: string | null;
  expiresAt: number;
  /** «Паспорт» сборки хозяина и её рецепт (29.11): по рецепту гость без сборки собирает такую же и сразу заходит */
  identity?: Record<string, unknown> | null;
  recipe?: Record<string, unknown> | null;
  /** 30.11 (как в 1.x): адрес мира хозяина из самого приглашения — вход не зависит от его «присутствия» на сайте */
  address?: string | null;
  /** Своя копия сборки друга, которую лаунчер только что собрал или досинхронизировал: запускать её, а не искать заново */
  trust?: string | null;
  /** Своя копия этого друга есть, но моды разошлись — досинхронизировать её (а не собирать новую) */
  slug?: string | null;
}

/* ---------- Профиль ---------- */
export interface Achievement {
  id: string;
  title: string;
  text: string;
  done: boolean;
  progress: number | null;
}
export interface Profile {
  account: VordaAccount;
  streakDays: number; // «Костёр»
  streakBest: number;
  achievements: Achievement[];
  wordBalance: number; // ворды, 1 = 1 ₽
}
export type QuestTier = 'common' | 'rare' | 'epic' | 'legendary' | 'mythic';
/** Правила мира задания (docs/quests/README.md): их проверяет сервер по файлам мира */
export interface QuestRules {
  hardcore?: boolean;
  difficulty?: 'normal' | 'hard';
  deaths?: number;
  maxMinutes?: number;
  forbid?: string[];
  flags?: string[];
  preset?: 'amplified' | 'large_biomes' | 'superflat';
  players?: number;
}
export interface Quest {
  id: string;
  title: string;
  progress: number;
  goal: number;
  reward: number;
  claimed: boolean;
  /** Каталог заданий (docs/quests): уровень, подсказка, сборка, правила, совместное, шаг цепочки, испытание недели */
  tier?: QuestTier;
  text?: string | null;
  category?: string | null;
  pack?: { id: string; name: string } | null;
  rules?: QuestRules | null;
  coop?: boolean;
  chain?: { id?: string; title: string; step: number; of: number } | null;
  /** Сколько даёт уровень; reward — сколько даст сейчас (меньше — упёрлись в недельный лимит вордов за задания) */
  tierReward?: number | null;
  /** Недельный лимит вордов за все задания недели — одиночные миры и социальные (15 в неделю на аккаунт, аудит R2-5).
   *  Имя поля у сайта прежнее — solo. */
  solo?: { cap: number; paid: number; left: number } | null;
  challenge?: boolean;
  /** расстояние: прогресс в единицах статистики, показывать делённым на show с подписью unit */
  unit?: string | null;
  show?: number | null;
  /** 24.11 (docs/QUESTS-PLAN.md): world — мир задания на ПК (лаунчер поднимает сервер заданий), social — друзья/«Костёр» */
  kind?: 'world' | 'social' | null;
  /** номер задания недели у сайта — его ждёт quest_start */
  slot?: number | null;
  /** режим мира: light | vanilla | hardcore, подпись и пояснение от сайта */
  mode?: string | null;
  modeName?: string | null;
  modeText?: string | null;
  /** мир этого задания (если уже создан): статус, причина паузы, можно ли создать заново */
  world?: QuestWorld | null;
  /** 26.11: своя закреплённая сборка задания — лаунчер ставит её сам отдельным экземпляром */
  build?: { name: string; version: string; minecraft: string; loader: string; size: number } | null;
  /** этапы модового задания: что сделать, подсказка, сколько сделано (по проверенному отчёту мира) */
  stages?: QuestStage[] | null;
  /** чем готовиться */
  prep?: string | null;
  /** 27.11: подсказка «где искать, что делать» (сайт, lib/quest-curation.mjs) */
  hint?: string | null;
  /** стартовый набор, который выдаст сервер мира при первом входе */
  starter?: { item: string; count: number }[] | null;
}
export interface QuestStage {
  title: string;
  hint: string;
  goal: number;
  value: number;
  done: boolean;
  current: boolean;
}
export interface QuestWorld {
  status: string;
  pauseReason: string | null;
  canRestart: boolean;
}
/** Ход «Играть задание» (ядро quest_start / событие vorda:quest, docs/QUESTS-PLAN.md) */
export interface QuestRun {
  slot: number;
  title: string;
  mode: string;
  /** preparing | server | playing | finished | failed */
  phase: string;
  step: string;
  progress?: { progress?: number; goal?: number; done?: boolean; status?: string; pauseReason?: string | null } | null;
  error?: string;
  needEula?: boolean;
}
export interface CosmeticItem {
  id: string;
  slot: 'skin' | 'cape' | 'wings' | 'head' | 'aura' | 'pet' | 'emote';
  name: string;
  price: number;
  owned: boolean;
  preview: string | null;
}

/* ---------- VORDA AI ---------- */
export interface AiAction {
  id: string;
  kind: 'set_memory' | 'repair' | 'disable_mod' | 'open_folder' | 'install' | 'open_page';
  title: string; // «Поставить 8 ГБ»
  detail: string; // что именно изменится
  undoable: boolean;
  payload: Record<string, unknown>;
}
/** Что VORDA AI знает о лаунчере для подбора «во что поиграть» (OWNER 04.12): ПК, установленные сборки, друзья
 *  в сети — без ников, только сколько и во что играют. Сайт: lib/assistant-picks.mjs (pickState). */
export interface AiHints {
  pc?: { ramMb: number; threads?: number; gpu?: string | null; weak?: boolean; integrated?: boolean };
  library?: { name: string; packId: string | null; minecraft?: string | null; loader?: string | null }[];
  friends?: { online: number; packs: { id: string; name: string; count: number }[] };
}
export interface AiReply {
  /** Ответ текстом (показ, если ui нет или ui.v≠1) */
  text: string;
  /** Действия ядра с подтверждением и откатом (память, починка, выключить мод, папка логов) */
  actions: AiAction[];
  /** Ответ блоками, схема v1 (ai/BLOCKS.md) — как пришёл; проверка и показ — logic/aiBlocks.ts */
  ui?: unknown;
}
export interface ApplyResult {
  ok: boolean;
  message: string;
  undoToken: string | null;
}
export interface CrashReport {
  slug: string;
  packName: string;
  /** Причина одной строкой: «Не хватило памяти» */
  title: string;
  at: number;
  summary: string;
  cause: string;
  fixes: AiAction[];
}

/* ---------- Уведомления ---------- */
export interface AppNotification {
  id: string;
  kind: 'system' | 'friend' | 'install' | 'update' | 'quest';
  title: string;
  text: string;
  at: number;
  read: boolean;
  action?: { label: string; route: string };
}

/* ---------- Карта команд ---------- */
/* ---------- Волна 3: оптимизация, «Исправить с VORDA AI», пати ---------- */
export type OptimizeLevel = 'light' | 'balanced' | 'max';
/** BRIDGE 1.5 OptimizeReport: что поставлено, что пропущено (несовместимо), что выключено, какие настройки игры и JVM */
export interface OptimizeReport {
  level: OptimizeLevel;
  added: string[];
  skipped: string[];
  disabled: string[];
  options: Record<string, string>;
  configs: string[];
  jvm: string | null;
  verdict: Verdict | null;
  message: string;
}
/** Последняя оптимизация сборки (помнит интерфейс: ядро хранит только снимок для отката) */
export interface OptimizeState {
  applied: OptimizeLevel | null;
  at: number | null;
  report: OptimizeReport | null;
}
/** Прогресс долгой операции над сборкой (BRIDGE vorda:job kind optimize/fix) */
export interface PackJob {
  slug: string;
  kind: 'optimize' | 'fix';
  step: string | null;
  done: number;
  total: number;
  finished: boolean;
}

export type FixPhase = 'analyze' | 'plan' | 'apply' | 'verify' | 'done' | 'failed';
export interface FixStep {
  id: string;
  title: string;
  why: string;
}
export interface FixPlan {
  planId: string;
  /** fixable — всё чиним; partial — часть; nothing — нечего чинить; unknown — причина не найдена */
  outcome: 'fixable' | 'partial' | 'nothing' | 'unknown';
  title: string;
  explain: string;
  steps: FixStep[];
  /** Шаги вне лаунчера: «обнови драйвер видеокарты» */
  manual: string[];
  /** L11: шаги VORDA AI, которые ядро не выполнит (сухой прогон): что, почему и что сделать вместо */
  skipped?: { title: string; why: string; next: string }[];
}
export interface FixProgress {
  planId: string;
  stepId: string;
  state: 'running' | 'done' | 'failed' | 'skipped';
  message?: string;
}
export interface FixResult {
  ok: boolean;
  undoId: string | null;
  verdict: Verdict | null;
  message: string;
  /** Шаги, которые ядро не смогло выполнить (ok:false), и запасной вариант сайта для них (обычно «выключить мод») */
  failed?: { stepId: string; message: string; fallback: { title: string; why: string } | null }[];
}

export type PartyTarget =
  | { kind: 'pack'; slug: string; name: string }
  | { kind: 'world'; slug: string; name: string; worldId: string; worldName: string }
  | { kind: 'new_world'; slug: string; name: string; worldName: string };
export interface PartyMember extends FriendRef {
  state: 'host' | 'invited' | 'joined' | 'ready' | 'stuck' | 'declined';
}
export interface Party {
  id: string;
  target: PartyTarget;
  members: PartyMember[];
  state: 'gathering' | 'starting' | 'started';
}

/** «Открыть мир друзьям» (BRIDGE §13 link_open_world). retry — один клик сейчас не сработал:
 * игрок открывает мир сам (Esc → «Открыть для сети»), ядро опубликует его друзьям. askLink — Link выключен у сборки */
/** Кто может зайти в твой Link-мир (BRIDGE 1.6): друзья без лицензии — только если в сборке есть VORDA Nexus */
export interface LinkGuests {
  guests: 'any' | 'licensed';
  /** Nexus в сборке нет, но подходит — показать «Добавить VORDA Nexus» */
  nexusOffer: boolean;
  slug: string | null;
  /** Кроссплей: адрес для друзей с Bedrock («playvorda.ru:19132»), когда мир открыт и для них (ванилла версии Geyser) */
  bedrock?: string | null;
}
export type OpenWorldReply = { ok: true; address: string } | { ok: false; error: string; retry: boolean; askLink: boolean };
/** Опознание сборки (ядро link/identity.rs): cf-<id>/mr-<id> — CurseForge/Modrinth, local-… — своя, иначе каталог VORDA */
export interface PackIdentity {
  catalogId: string;
  releaseId: string;
  name: string;
  minecraft: string;
  loader: string;
}
/** VORDA Nexus в сборке (BRIDGE 1.14, 22.11): выбор игрока и нужно ли спросить перед запуском */
export type NexusMode = 'ask' | 'on' | 'off';
/** Версия OptiFine (optifine.rs): id «1.20.1_HD_U_I6», title «HD U I6», forge — «Forge 47.2.18» для модов Forge. */
export interface OptiFineVersion {
  id: string;
  title: string;
  preview: boolean;
  forge: string | null;
}
/** OptiFine в сборке: mod — Forge, optifabric — Fabric через OptiFabric, standalone — «Minecraft + OptiFine», unsupported — NeoForge/Quilt. */
export interface OptiFineInfo {
  mode: 'mod' | 'optifabric' | 'standalone' | 'unsupported';
  enabled: boolean;
  /** включён, но игрок выключил jar во вкладке «Содержимое» */
  offInContent: boolean;
  installed: OptiFineVersion | null;
  available: OptiFineVersion | null;
  /** почему нельзя / что мешает (пусто — можно) */
  reason: string;
  note: string;
  conflicts: { file: string; name: string }[];
  disabled: string[];
}
export interface NexusChoice {
  mode: NexusMode;
  /** для версии Minecraft и загрузчика сборки Nexus есть */
  fits: boolean;
  installed: boolean;
  /** показать окно «Ставить VORDA Nexus?» до запуска */
  ask: boolean;
}

/* ---------- Ссылки на сборки (docs/ideas/pack-links.md) ---------- */
/** Ссылка, с которой открыли лаунчер (vorda://…). Игрок её не видит: делится https-ссылкой playvorda.ru */
/** 05.12: как идёт игра с другом. guest — я в мире друга; host — друзья в моём мире напрямую (остальные — через сервер). */
export type LinkDirectStatus = {
  guest: { path: 'direct' | 'relay'; ms: number | null; relay_ms: number | null; handshake_ms?: number; lost?: boolean } | null;
  host: { nick: string | null; path: 'direct'; ms: number }[];
};
export type DeepLink = { kind: 'pack'; id: string } | { kind: 'invite'; code: string } | { kind: 'join'; server: string } | { kind: 'link'; code: string } | { kind: 'share'; code: string } | { kind: 'selftest'; guest: boolean } | { kind: 'filming'; friend: boolean } | { kind: 'ref'; code: string } | { kind: 'gift'; tab: 'friends' | 'creators' } | { kind: 'museum'; id: string };
export interface ShareResult {
  url: string;
  /** Моды, добавленные файлом: в ссылку не попали — друг поставит их сам */
  manual: string[];
}
export interface SharedPack {
  code: string;
  name: string;
  /** пусто — сборка целиком (catalog/catalogId): версию знает сама сборка */
  minecraft: string;
  loader: Loader | null;
  /** сборка из каталога VORDA */
  catalogId: string | null;
  /** 29.11: сборка CurseForge/Modrinth целиком (тот же файл, если известен) */
  catalog: { source: 'curseforge' | 'modrinth'; projectId: string; fileId: string | null } | null;
  items: { name: string; kind: ContentKind; source: 'modrinth' | 'curseforge'; projectId: string }[];
  /** моды файлом без проекта (ссылки старого лаунчера) — друг поставит их сам */
  manual: number;
}

export interface Commands extends ShopCommands, MonetizeCommands, Quests2Commands, AtelierCommands, WatchCommands, InviteLinkCommands, GuideCommands, ChatCommands, HostingCommands, MigrateCommands, GenesisCommands, SelftestCommands, FilmingCommands, CompanyCommands {
  system_info: [void, SystemInfo];
  read_preferences: [void, Preferences];
  save_preferences: [{ prefs: Preferences }, Preferences];

  auth_session: [void, VordaAccount | null];
  auth_last_nick: [void, string | null];
  auth_login: [{ email: string; password: string }, AuthResult];
  /** Отправляет почту, ник, пароль и согласие — сайт присылает код */
  auth_register_start: [{ email: string; nick: string; password: string; consent: boolean }, StepResult];
  auth_register_resend: [{ email: string }, StepResult];
  auth_register_confirm: [{ email: string; code: string }, AuthResult];
  auth_device_start: [void, DeviceCode];
  auth_device_poll: [void, DevicePoll];
  auth_sign_out: [void, void];
  auth_reset_link: [void, string];

  game_accounts: [void, GameAccount[]];
  game_account_add_offline: [{ name: string }, GameAccount];
  /** mode 'code' — вход кодом устройства (microsoft.com/link), даже если ядро по умолчанию открывает окно. */
  game_account_microsoft_start: [{ mode?: 'window' | 'code' } | void, DeviceCode];
  game_account_microsoft_poll: [void, MsPoll];
  game_account_microsoft_cancel: [void, void];
  game_account_status: [void, GameAuthStatus];
  game_account_elyby_login: [{ login: string; password: string; totp?: string }, ElyLoginResult];
  game_account_select: [{ id: string }, GameAccount[]];
  game_account_remove: [{ id: string }, GameAccount[]];

  catalog_query: [{ query: CatalogQuery }, CatalogPage];
  catalog_pack: [{ id: string }, PackDetail | null];
  catalog_recommend: [{ limit: number }, PackSummary[]];
  catalog_ai_pick: [{ prompt: string; answers?: AiPickAnswers }, AiPick[]];
  catalog_versions: [void, string[]];

  library_list: [void, Instance[]];
  instance_content: [{ slug: string }, ContentItem[]];
  instance_toggle_content: [{ slug: string; id: string; on: boolean }, ToggleResult];
  /** сверка с 1.x (29.11): удалить мод, ресурспак или шейдер из сборки (ядро content_remove) */
  instance_remove_content: [{ slug: string; id: string }, void];
  instance_verify: [{ slug: string }, Verdict];
  instance_fix: [{ slug: string; fix: IssueFix }, { ok: boolean; message: string }];
  instance_add_files: [{ slug: string; kind: ContentKind; paths: string[] }, { ok: boolean; added: string[]; message: string }];
  mod_search: [{ slug: string; query: string }, ModHit[]];
  instance_install_mod: [{ slug: string; source: ModHit['source'] }, ModInstallResult];
  instance_snapshots: [{ slug: string }, Snapshot[]];
  instance_snapshot_create: [{ slug: string; label: string }, Snapshot];
  instance_snapshot_restore: [{ slug: string; id: string }, void];
  /** сверка с 1.x (29.11): удалить снимок (ядро snapshot_delete) и копия сборки — «песочница» (ядро pack_duplicate) */
  instance_snapshot_delete: [{ slug: string; id: string }, void];
  instance_duplicate: [{ slug: string }, { name: string }];
  instance_settings: [{ slug: string }, InstanceSettings];
  link_pack_get: [{ slug: string }, 'inherit' | 'on' | 'off'];
  link_pack_set: [{ slug: string; on: boolean }, void];
  instance_settings_save: [{ slug: string; settings: InstanceSettings }, InstanceSettings];
  instance_repair: [{ slug: string }, void];
  instance_update: [{ slug: string }, void];
  instance_russify: [{ slug: string }, void];
  instance_share: [{ slug: string }, ShareResult];
  deep_link_pending: [void, DeepLink | null];
  /** «Приведи друга»: код друга от установщика (pending-ref.json), один раз; null — нет */
  referral_pending: [void, string | null];
  /** 05.12: VORDA Link «напрямую» — путь и пинг игры с другом (ядро link/direct.rs) */
  link_direct_status: [void, LinkDirectStatus];
  world_open_friends: [void, OpenWorldReply];
  link_guests: [void, LinkGuests | null];
  /** Статус для друзей (POST presence): занятие из списка сайта и кого пускает открытый мир */
  presence_set: [{ activity: string | null; linkGuests?: 'any' | 'licensed' | null; world?: { server: string; slug: string } | null }, void];
  nexus_enable: [{ slug: string }, { ok: boolean; installed: boolean; restart: boolean; message: string }];
  /** без mode — прочитать выбор; с mode — записать (окно перед запуском, «Настройки сборки») */
  nexus_choice: [{ slug: string; mode?: NexusMode }, NexusChoice];
  /** OptiFine (03.12): версии для Minecraft, состояние в сборке, включить/выключить (disableConflicts — выключить Embeddium/Oculus…) */
  optifine_versions: [{ minecraft: string }, OptiFineVersion[]];
  optifine_info: [{ slug: string }, OptiFineInfo];
  optifine_set: [{ slug: string; on: boolean; disableConflicts?: boolean }, OptiFineInfo];
  /** Что за сборка (как у «Войти к другу»): id каталога и выпуска, версия, загрузчик; null — не опознать */
  pack_identity: [{ slug: string }, PackIdentity | null];
  boost_status: [{ slug: string }, BoostStatus];
  /** без slug — общий переключатель (ответ {global}); со slug — сборка: true / false / null «как в общих» */
  boost_set: [{ slug?: string | null; on?: boolean | null }, BoostStatus | { global: boolean }];
  boost_report: [{ slug: string }, BoostReport];
  boost_undo: [{ slug: string }, { status: BoostStatus; restored: string[] }];
  boost_bench: [{ slug: string; world?: string | null }, { id: string; world: string; phase: 'before' }];
  boost_bench_cancel: [{ slug: string }, void];
  /** Внутренние флаги ядра: pulse — Пульс сборки (по умолчанию выключен, %APPDATA%/ru.playvorda.launcher/labs.json) */
  labs_get: [void, { pulse: boolean }];
  pulse_status: [{ slug: string }, PulseStatus];
  /** action — id из advice.actions; ядро само решает, что менять */
  pulse_apply: [{ slug: string; action: PulseAction['id'] }, PulseApplied];
  pulse_undo: [{ slug: string }, string];
  pulse_dismiss: [{ slug: string }, void];
  shared_pack_get: [{ code: string }, SharedPack];
  /** 29.11: jobId — установка идёт в фоне (install_pack или catalog_build); slug известен сразу только у своей сборки */
  shared_pack_install: [{ code: string }, { slug: string | null; jobId: string; via: 'install' | 'build' }];
  instance_open_folder: [{ slug: string; folder: Folder }, void];
  instance_delete: [{ slug: string }, void];
  instance_create_vanilla: [{ version: string; loader: Loader; loaderVersion: string | null }, Instance];
  minecraft_versions: [void, string[]];
  /** Новейшая стабильная версия каждого загрузчика под версию Minecraft (null — загрузчика нет) */
  /** Версии загрузчика для версии Minecraft: рекомендуемая, последняя, бета (BRIDGE loader_version_list) */
  loader_version_list: [{ minecraft: string; loader: Exclude<Loader, 'Vanilla'> }, LoaderVersion[]];
  /** Сменить версию загрузчика своей сборки; при fatal-вердикте ядра не применяется */
  /** unlink — «отвязать от каталога»: нужно, чтобы сменить загрузчик у сборки из каталога (BRIDGE 1.4) */
  instance_set_loader: [{ slug: string; loaderVersion: string; unlink?: boolean }, { ok: boolean; message: string; verdict: Verdict | null }];
  /** План памяти для настроек без конкретной сборки и для карточки каталога */
  memory_preview: [{ modCount: number; catalogId?: string }, MemPlan];
  /** План памяти ядра: сколько реально уйдёт в -Xmx */
  instance_memory_plan: [{ slug: string }, MemPlan];
  /** configured=false — канал обновлений ещё не опубликован: показываем «Проверка обновлений появится позже» */
  app_check_update: [void, AppUpdate];
  /** Обновление скачано — запустить установщик (дождётся выхода и откроет новую версию) и выйти */
  app_update_restart: [void, void];
  /** Итог прошлого тихого обновления (update-result.json), один раз */
  app_update_result: [void, { ok: boolean; version: string; error: string | null; current: string } | null];
  storage_move: [{ drive: string }, { ok: boolean; root: string; message: string }];
  instance_add_server: [{ address: string; version: string; loader: Loader; loaderVersion: string | null }, Instance];
  instance_import: [{ path: string }, Instance];

  install_pack: [{ id: string }, void];
  install_cancel: [{ id: string }, void];
  install_pause: [{ id: string; paused: boolean }, void];
  installs: [void, InstallProgress[]];

  /** force — «Запустить всё равно» при вердикте «Не запустится» */
  launch: [{ slug: string; world: string | null; force?: boolean; newWorld?: boolean }, void];
  game_state: [void, GameState];
  game_stop: [void, void];

  worlds_list: [void, World[]];

  friends_list: [void, Friend[]];
  friend_requests: [void, FriendRequest[]];
  // 29.11: ответ сайта проверяется — 409/401 больше не выглядят как «теперь в друзьях»
  friend_request_answer: [{ id: string; accept: boolean }, { ok: true } | { ok: false; message: string }];
  // accepted — встречная заявка: сайт сразу сделал дружбу
  friend_add: [{ nick: string }, ({ ok: true; accepted?: boolean }) | Exclude<StepResult, { ok: true }>];
  // Подсказки при вводе ника: начало логина VORDA или точный ник Minecraft (site: GET friends/search)
  friend_search: [{ q: string }, FriendHit[]];
  friend_invite: [{ friendId: string; slug: string }, void];
  /** live — вошли в уже идущую игру без перезапуска (мод VORDA Link 1.0.4+); отказ с code 'game_running' — игру нужно закрыть и позвать снова */
  friend_join: [{ friendId: string; invite?: { address?: string | null; identity?: Record<string, unknown> | null; recipe?: Record<string, unknown> | null; trust?: string | null } | null }, { slug: string | null; live?: boolean }];
  /** Сборка друга из приглашения: каталог VORDA, CurseForge/Modrinth или своя — по рецепту (29.11) */
  invite_pack_install: [{ packId: string; recipe: Record<string, unknown> | null; name: string; identity: Record<string, unknown> | null; slug?: string | null }, { jobId: string | null; slug: string | null }];
  friend_report: [{ friendId: string; reason: string }, void];
  /** сверка с 1.x: «Удалить из друзей» (DELETE friends) и «Заблокировать» (POST safety/blocks) */
  friend_remove: [{ friendId: string }, void];
  friend_block: [{ friendId: string }, void];
  invite_answer: [{ id: string; accept: boolean }, void];
  /** «Не смог зайти» — хозяин видит это у своего приглашения (как в 1.x) */
  invite_fail: [{ id: string }, void];
  /** Мои приглашения за последние минуты: кому и что с ними (ждёт, принял, не смог зайти…) — для окна «Позвать» */
  /** Ники друзей, которые сейчас в моём мире (по журналу игры) */
  world_guests: [void, string[]];
  /** Лента друзей: страница (before — курсор прошлой страницы) */
  friends_feed: [{ before?: string | null; kind?: FeedKind | 'all'; limit?: number }, FeedPage];
  feed_react: [{ id: string; kind: FeedReaction; on: boolean }, { reactions: Partial<Record<FeedReaction, number>>; mine: FeedReaction[] }];
  /** «Попросить приглашение» (правило владельца 04.12: к другу в мир — только по приглашению) */
  invite_ask: [{ friendId: string }, { ok: true } | { ok: false; message: string }];
  /** Хозяин убрал запрос («Не сейчас») */
  invite_ask_dismiss: [{ friendId: string }, void];
  /** Свой надетый скин — на сайт, чтобы друзья видели его на карточках (png: скин VORDA/свой, url: Mojang/Ely.by; null — по умолчанию) */
  skin_publish: [{ png?: string; url?: string; slim: boolean; skinplus: Record<string, unknown> | null } | null, { hash: string } | null];
  /** Карточки друзей: уровень, надетое, значки, любимая сборка — всем сразу */
  friends_cards: [void, FriendCardInfo[]];
  /** Профиль друга (или свой) для лаунчера */
  friend_profile: [{ id: string }, FriendProfile];
  /** Стена профиля: пишут только взаимные друзья, мат приходит уже звёздочками */
  wall_list: [{ nick: string; before?: string | null }, WallPage];
  wall_post: [{ nick: string; text: string }, { ok: true; comment: WallComment } | { ok: false; message: string }];
  wall_delete: [{ nick: string; id: string }, void];
  /** Жалоба на комментарий: автора сайт находит по commentId сам */
  wall_report: [{ commentId: string; reason: 'insult' | 'spam' | 'nsfw' | 'other' }, void];
  invites_outgoing: [void, { to: string; status: 'pending' | 'accepted' | 'declined' | 'expired' | 'failed'; at: number }[]];
  party_lobbies: [void, Lobby[]];
  party_join: [{ id: string }, void];
  /** id лобби, в котором я сейчас (или null) */
  party_lobby_mine: [void, string | null];
  party_lobby_get: [{ id: string }, LobbyRoom];
  party_lobby_say: [{ id: string; text: string }, LobbyRoom];
  party_lobby_leave: [{ id: string }, void];

  profile_get: [void, Profile];
  profile_set_avatar: [{ avatar: AvatarId }, Profile];
  quests_week: [void, Quest[]];
  cosmetics: [void, CosmeticItem[]];
  cosmetics_equip: [{ id: string }, void];

  ai_ask: [{ message: string; slug: string | null; history?: { role: 'user' | 'assistant'; text: string }[]; mode?: 'chat' | 'crash'; hints?: AiHints }, AiReply];
  /** «Полная сборка» по жанрам (OWNER 23.11): находки VORDA AI сверх основы лаунчера (сайт: режим build, <pick full>) */
  ai_full_pack: [{ request: string }, { mods: { name: string; slug: string; why: string }[] }];
  ai_apply: [{ action: AiAction }, ApplyResult];
  ai_undo: [{ token: string }, ApplyResult];
  ai_fix_plan: [{ slug: string; fromCrash: boolean }, FixPlan];
  ai_fix_apply: [{ slug: string; planId: string }, FixResult];
  ai_fix_undo: [{ slug: string; undoId: string }, { ok: boolean; message: string }];
  /** Применить запасные варианты сайта для не прошедших шагов */
  ai_fix_fallback: [{ slug: string; planId: string; stepIds: string[] }, FixResult];

  pack_optimize_state: [{ slug: string }, OptimizeState];
  pack_optimize: [{ slug: string; level: OptimizeLevel; disableHeavy: boolean }, OptimizeReport];
  pack_optimize_undo: [{ slug: string }, { ok: boolean; message: string }];

  party_current: [void, Party | null];
  party_create: [{ target: PartyTarget }, Party];
  party_invite: [{ partyId: string; friendIds: string[] }, Party];
  /** 01.12: участники лобби «Поиска пати» (не обязательно друзья) — в пати; мир уже открыт — ядро зовёт их сразу */
  party_add_members: [{ partyId: string; members: LobbyMemberIn[] }, Party];
  /** 01.12: пати уже запускали, а игра хоста закрыта — ядро сбрасывает приглашения и запускает заново («Запустить всем снова») */
  party_start: [{ partyId: string }, void];
  /** 01.12: опубликовать пати в «Поиске пати» (POST lobbies) — лобби сайта живёт, пока идёт пульс */
  lobby_create: [LobbyCreate, LobbyRoom];
  /** Пульс лобби раз в минуту (POST lobbies/:id/beat); null — лобби уже закрыто (сайт забыл его без пульса 5 минут) */
  lobby_beat: [{ id: string; status: 'open' | 'playing' }, LobbyRoom | null];
  /** Закрыть своё лобби (POST lobbies/:id/leave — у хоста это закрытие) */
  lobby_close: [{ id: string }, void];
  party_leave: [{ partyId: string }, void];

  window_fullscreen: [{ on: boolean }, boolean];
  crash_last: [{ slug?: string } | void, CrashReport | null];
  /** Паспорт сборки без отпечатка файлов (быстро): каталог, релиз, версия, загрузчик */
  pack_ref: [{ slug: string }, { catalogId: string; releaseId: string; name: string; minecraft: string; loader: string } | null];
  /** «Отправить команде»: отчёт о вылете в поддержку и «Сбои лаунчера» (ядро собирает, сайт хранит) */
  crash_report_send: [{ slug: string }, { id: string; queued: boolean }];
  support_ticket: [{ subject: string; text: string; attachLogs: boolean; slug: string | null }, { id: string }];

  notifications_list: [void, AppNotification[]];
  notifications_read: [{ ids: string[] }, void];

  window_action: [{ action: 'minimize' | 'maximize' | 'close' }, void];
  set_window_size: [{ size: Preferences['windowSize'] }, void];
  set_sleep: [{ sleeping: boolean }, void];
  open_url: [{ url: string }, void];
}

export interface Events {
  'install-progress': InstallProgress;
  'game-state': GameState;
  'invite': Invite;
  /** Друг просит приглашение в мой мир (тот же опрос GET invites) */
  'invite-ask': InviteAsk;
  'notification': AppNotification;
  'library-changed': Instance[];
  'account-changed': VordaAccount | null;
  /** Игровые аккаунты поменялись в фоне: вход Microsoft завершён, вход устарел, обновился скин. */
  'game-accounts': GameAccount[];
  'fix-progress': FixProgress;
  'pack-job': PackJob;
  'party': Party | null;
  'deep-link': DeepLink;
  /** Баланс вордов поменялся на сайте (оплата, награда, покупка с другого ПК): ядро vorda:wallet.
   *  balance — новый баланс, null — перечитать wallet_get */
  'wallet': { balance: number | null };
  /** Испытание: подготовка, игра, итог (ядро vorda:challenge, BRIDGE 1.9) */
  'challenge': ChallengeRunState;
  /** Задание недели в своём мире: подготовка, сервер, игра, итог (ядро vorda:quest) */
  'quest': QuestRun;
  /** Испытание сезона: подготовка, игра, сверка, итог (ядро vorda:trial, trial.rs) */
  'trial': TrialRun;
  /** Пульс сборки: игра закрылась, были заметные лаги */
  'pulse': PulseEvent;
  /** Новая версия лаунчера скачана и проверена (ядро vorda:update, updater.rs) */
  'update': AppUpdate;
}

/** Автообновление лаунчера (updater.rs, решение владельца 27.11) */
export interface AppUpdate {
  current: string;
  latest: string | null;
  /** страница скачивания — запасной путь */
  url: string | null;
  configured: boolean;
  /** idle | checking | downloading | ready | unsigned | error | installing; старое ядро не присылает */
  state?: string;
  ready?: boolean;
  error?: string | null;
}

export type CmdName = keyof Commands;
export type CmdArgs<K extends CmdName> = Commands[K][0];
export type CmdResult<K extends CmdName> = Commands[K][1];
