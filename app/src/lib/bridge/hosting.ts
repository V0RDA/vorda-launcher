// «Сервер 24/7» — свой сервер в облаке (site/lib/hosting.mjs, site/lib/hosting/console.mjs, docs site/docs/HOSTING.md).
// Отдельный файл, как shop.ts: Commands в types.ts расширяет HostingCommands.
// Деньги в лаунчере — целые ворды (сайт считает в копейках, адаптер делит на 100). Часы сервера оплачиваются вордами
// с общего баланса (WalletSheet), отдельной оплаты у раздела нет.

export type HostState = 'creating' | 'starting' | 'running' | 'stopping' | 'sleeping' | 'error';
/** Этап стройки (site stageOf): фундамент → стены → башни → ворота → флаг; problem — агент сообщил о беде, failed — стройка отменена */
export type HostStage = 'vm' | 'boot' | 'install' | 'launch' | 'ready' | 'problem' | 'failed' | null;
export type HostAccess = 'friends' | 'everyone';

export interface HostPlan {
  id: string;
  name: string;
  ram: number;
  players: number;
  /** ворд в час без VORDA+ и с ней */
  perHour: number;
  perHourPlus: number;
}
export interface HostServer {
  id: string;
  name: string;
  state: HostState;
  stage: HostStage;
  error: string | null;
  /** первая стройка ещё не закончена */
  building: boolean;
  plan: HostPlan;
  /** ставка сейчас (с VORDA+ — со скидкой), ворд/ч */
  perHour: number;
  /** сколько минут игры хватит: бесплатные пробные + баланс по ставке */
  playMinutes: number;
  /** пока работает: на сколько минут хватит баланса; null — не работает */
  minutesLeft: number | null;
  freeMinutes: number;
  /** не списано за текущий сеанс, ворды */
  unbilled: number;
  address: string | null;
  players: number;
  agentOnline: boolean;
  access: HostAccess;
  minecraft: string | null;
  core: string | null;
  packName: string | null;
  suspended: boolean;
  storageUntil: string | null;
  storageDays: number;
  lastStartedAt: string | null;
  createdAt: string;
  /** Пакеты часов (22.11): купленные часы в запасе (спишутся, когда начнутся) */
  hoursLeft: number;
  /** уже оплаченные, но не сыгранные минуты начатого часа (ждут во сне) */
  paidMinutes: number;
  /** автопродление: когда запас кончился — добавить renewHours (по умолчанию выключено) */
  autoRenew: boolean;
  renewHours: number;
  /** спящий сервер хранится столько часов после сна, потом удаляется с миром (если мир не сохранён в хранилище) */
  sleepKeepHours: number;
  /** Мир вне машины (26.11): когда последняя копия сохранена в хранилище VORDA; null — копии нет */
  world: { savedAt: string; size: number } | null;
  /** машина удалена, мир в хранилище: разбудить = новая машина + восстановление мира (несколько минут) */
  archived: boolean;
  /** новая машина восстанавливает мир из копии */
  restoring: boolean;
}
/** Бесплатный пробный сервер (28.11): можно ли взять и почему нет */
export interface HostTrial {
  ok: boolean;
  /** account | device | computer | license | address | email (нужна подтверждённая почта) | null */
  why: string | null;
  /** сколько бесплатных часов */
  hours: number;
}
export interface HostList {
  /** false — сервер 24/7 для этого аккаунта ещё закрыт (сайт ответил 404) */
  enabled: boolean;
  items: HostServer[];
  balance: number;
  plus: boolean;
  /** пробник: null — сайт старый и не сказал */
  trial?: HostTrial | null;
}
export interface ConsoleLine {
  seq: number;
  at: string;
  text: string;
}
export interface ConsolePage {
  lines: ConsoleLine[];
  last: number;
  state: HostState;
  agentOnline: boolean;
}
export type JobKind = 'cmd' | 'ls' | 'read' | 'write' | 'world';
export interface FileEntry {
  name: string;
  dir: boolean;
  size: number;
  mtime: number | null;
}
export interface HostJob {
  id: string;
  kind: JobKind;
  state: 'queued' | 'taken' | 'done' | 'failed';
  error: string | null;
  path: string | null;
  command: string | null;
  result: { entries?: FileEntry[]; content?: string; size?: number; truncated?: boolean; binary?: boolean } | null;
}
export interface WorldUpload {
  id: string;
  name: string;
  size: number;
  chunks: number;
  chunk: number;
  received: number;
  state: 'open' | 'ready' | 'done' | 'failed' | 'canceled' | 'expired';
  jobId: string | null;
}
/** Мир из сборки, упакованный ядром в .zip (hosting_world_pack); token — только номер упаковки */
export interface PackedWorld {
  token: string;
  name: string;
  size: number;
  sha256: string;
  chunks: number;
}
export type HostResult<T = HostServer> = { ok: true; value: T } | { ok: false; message: string; code?: 'short' | 'busy' | 'off' | 'error' };

export interface HostCreate {
  name: string;
  /** trial — «Пробный»: самый слабый, 2 часа бесплатно, один раз */
  plan: 'trial' | 'start' | 'company' | 'big';
  /** сколько часов сразу положить в запас (1…500); у пробного не нужно */
  hours?: number;
  autoRenew?: boolean;
  renewHours?: number;
  minecraft: string;
  /** vanilla, plugins (Paper), custom — моды на ядре core, modpack — сборка pack (site/lib/hosting/spec.mjs) */
  kind: 'vanilla' | 'plugins' | 'custom' | 'modpack';
  /** ядро модового сервера (custom, modpack) */
  core?: 'fabric' | 'forge' | 'neoforge';
  /** моды (custom) или плагины (plugins) — Modrinth/CurseForge */
  items?: { source: 'modrinth' | 'curseforge'; projectId: string; name: string }[];
  /** сборка (modpack): из каталога VORDA или Modrinth/CurseForge — друзья получат её же */
  pack?: { source: 'vorda'; catalogId: string; releaseId: string; name: string } | { source: 'modrinth' | 'curseforge'; projectId: string; fileId: string | null; name: string };
  /** игрок принял EULA Minecraft — без этого сайт не создаёт сервер */
  eula: true;
  requestId: string;
}
/** Тарифы для формы создания (цены — с сайта, site/public/shared/prices.mjs; это только подписи) */
/** «Пробный»: самый слабый сервер, 2 часа бесплатно, один раз на человека (сайт: plans.mjs TRIAL_PLAN) */
export const TRIAL_PLAN = { id: 'trial' as const, name: 'Пробный', ram: 2, players: 4, perHour: 8, fits: '2 часа бесплатно: ванилла и лёгкие плагины' };
export const HOST_PLANS: { id: HostCreate['plan']; name: string; ram: number; players: number; perHour: number; fits: string }[] = [
  { id: 'start', name: 'Старт', ram: 4, players: 6, perHour: 14, fits: 'ванильный мир, плагины, лёгкие сборки' },
  { id: 'company', name: 'Компания', ram: 8, players: 12, perHour: 24, fits: 'большинство сборок модов' },
  { id: 'big', name: 'Большая', ram: 12, players: 20, perHour: 36, fits: 'тяжёлые модпаки на сотни модов' },
];

export interface HostingCommands {
  hosting_list: [void, HostList];
  hosting_create: [HostCreate, HostResult];
  hosting_get: [{ id: string }, HostServer];
  hosting_start: [{ id: string }, HostResult];
  hosting_stop: [{ id: string }, HostResult];
  hosting_access: [{ id: string; access: HostAccess }, HostResult];
  /** купить часы в запас: деньги спишутся по часу, когда сервер играет (сайт: POST …/hours) */
  hosting_hours: [{ id: string; hours: number }, HostResult];
  /** автопродление (сайт: PUT …/renew) */
  hosting_renew: [{ id: string; on: boolean; hours?: number }, HostResult];
  /** L15: удалить сервер и мир (сайт: DELETE hosting/servers/<id> {confirm:true}; ядро пускает маршрут — account.rs) */
  hosting_delete: [{ id: string }, HostResult<true>];
  hosting_console: [{ id: string; after: number }, ConsolePage];
  hosting_command: [{ id: string; command: string }, HostResult<HostJob>];
  hosting_files: [{ id: string; op: 'ls' | 'read'; path: string } | { id: string; op: 'write'; path: string; content: string }, HostResult<HostJob>];
  hosting_job: [{ id: string; job: string }, HostJob];
  hosting_world_last: [{ id: string }, WorldUpload | null];
  hosting_world_begin: [{ id: string; name: string; size: number; sha256: string }, HostResult<WorldUpload>];
  hosting_world_part: [{ id: string; upload: string; n: number; data: string }, HostResult<WorldUpload>];
  hosting_world_done: [{ id: string; upload: string }, HostResult<{ upload: WorldUpload; job: HostJob }>];
  hosting_world_cancel: [{ id: string; upload: string }, void];
  /** Ядро: упаковать мир сборки в .zip (только в Tauri; в браузере — мок) */
  hosting_world_pack: [{ slug: string; world: string; name: string }, PackedWorld];
  /** Часть упаковки n (256 КБ) в base64 */
  hosting_world_chunk: [{ token: string; n: number }, string];
  hosting_world_drop: [{ token: string }, void];
}

export const WORLD_CHUNK = 256 * 1024;
export const WORLD_MAX = 300 * 1024 * 1024;
export const FILE_MAX = 64 * 1024;
/** Какие файлы можно менять (сайт пускает только текстовые настройки) */
export const EDITABLE = /\.(properties|json|json5|toml|ya?ml|txt|cfg|conf|ini|mcmeta|snbt)$/i;
