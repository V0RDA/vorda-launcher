// «Переезд» из других лаунчеров: мост к ядру (app/src-tauri/src/migrate, журнал docs/handoff/migrate.md).
// Ядро ищет Prism/ElyPrism/MultiMC/PolyMC, ATLauncher, GDLauncher, Modrinth App, CurseForge, официальный лаунчер,
// TLauncher, Legacy Launcher, SKLauncher; переносит параллельно, с отменой и продолжением. Прогресс — опросом
// migrate_status (дёшево: ядро отдаёт счётчики из памяти).

export type MigrateLoader = 'vanilla' | 'fabric' | 'forge' | 'neoforge' | 'quilt';

export interface MigrateSizes {
  core: number;
  worlds: number;
  packs: number;
  screenshots: number;
  files: number;
}

export interface MigratePack {
  id: string;
  name: string;
  gameDir: string;
  minecraft: string | null;
  loader: MigrateLoader;
  loaderVersion: string | null;
  memoryMb: number | null;
  /** data: URL иконки из лаунчера или https-обложка CurseForge */
  icon: string | null;
  project: { platform: 'curseforge' | 'modrinth'; projectId: string; fileId: string | null } | null;
  mods: number;
  worlds: number;
  sizes: MigrateSizes;
  notes: string[];
  /** Версию/загрузчик угадали по модам */
  guessed: boolean;
  /** Уже перенесена отсюда (slug сборки VORDA) */
  migrated: string | null;
  /** В Библиотеке есть сборка с таким же названием */
  nameTaken: boolean;
}

export interface MigrateLauncher {
  id: string;
  brand: string;
  title: string;
  root: string;
  packs: MigratePack[];
}

export interface MigratePending {
  slug: string;
  name: string;
  launcher: string;
  source: string;
  sourceExists: boolean;
}

export interface MigrateScan {
  launchers: MigrateLauncher[];
  pending: MigratePending[];
  elapsedMs: number;
}

export interface MigrateParts {
  worlds: boolean;
  packs: boolean;
  screenshots: boolean;
}

export interface MigrateItem {
  /** id сборки из поиска или `resume:<slug>` для незаконченного переноса */
  id: string;
  conflict?: 'rename' | 'skip';
  minecraft?: string;
  loader?: MigrateLoader;
}

export interface MigrateOutcome {
  id: string;
  name: string;
  slug: string | null;
  ok: boolean;
  skipped: boolean;
  pending: boolean;
  message: string | null;
  warnings: string[];
}

export interface MigrateStatus {
  jobId: string;
  running: boolean;
  stage: 'copy' | 'prepare' | 'done';
  current: string;
  packsDone: number;
  packsTotal: number;
  filesDone: number;
  filesTotal: number;
  bytesDone: number;
  bytesTotal: number;
  linkedBytes: number;
  /** байт в секунду */
  speed: number;
  etaSec: number | null;
  /** подготовка запуска: [скачано, всего] байт */
  prepare: [number, number] | null;
  results: MigrateOutcome[];
  error: string | null;
  canceled: boolean;
}

export interface MigrateCommands {
  migrate_scan: [void, MigrateScan];
  /** «Указать папку вручную»: формат определяется сам */
  migrate_inspect: [{ path: string }, MigrateLauncher[]];
  /** Системное окно выбора папки; null — игрок закрыл окно */
  migrate_pick_folder: [void, string | null];
  migrate_start: [{ items: MigrateItem[]; parts: MigrateParts }, string];
  migrate_status: [void, MigrateStatus | null];
  migrate_cancel: [void, boolean];
  /** Удалить незаконченную копию (только папку VORDA) */
  migrate_discard: [{ slug: string }, void];
}

type Call = <R>(cmd: string, args?: Record<string, unknown>) => Promise<R>;
type Handlers = { [K in keyof MigrateCommands]: (a: MigrateCommands[K][0]) => Promise<MigrateCommands[K][1]> };
type MockHandlers = { [K in keyof MigrateCommands]: (a: MigrateCommands[K][0]) => Promise<MigrateCommands[K][1]> | MigrateCommands[K][1] };

export function migrateTauri(call: Call): Handlers {
  return {
    migrate_scan: () => call('migrate_scan'),
    migrate_inspect: ({ path }) => call('migrate_inspect', { path }),
    migrate_pick_folder: () => call('migrate_pick_folder'),
    migrate_start: ({ items, parts }) => call('migrate_start', { request: { items, parts } }),
    migrate_status: () => call('migrate_status'),
    migrate_cancel: () => call('migrate_cancel'),
    migrate_discard: ({ slug }) => call('migrate_discard', { slug }),
  };
}

/* ---------- Мок для браузерного превью ---------- */

const GB = 1024 ** 3;
const MB = 1024 ** 2;

function mockPack(id: string, name: string, minecraft: string | null, loader: MigrateLoader, loaderVersion: string | null, mods: number, worlds: number, gb: number, extra: Partial<MigratePack> = {}): MigratePack {
  const total = gb * GB;
  return {
    id,
    name,
    gameDir: `C:\\Users\\Игрок\\AppData\\Roaming\\PrismLauncher\\instances\\${name}\\.minecraft`,
    minecraft,
    loader,
    loaderVersion,
    memoryMb: 6144,
    icon: null,
    project: null,
    mods,
    worlds,
    sizes: { core: total * 0.45, worlds: total * 0.4, packs: total * 0.1, screenshots: total * 0.05, files: mods * 12 + worlds * 400 },
    notes: [],
    guessed: false,
    migrated: null,
    nameTaken: false,
    ...extra,
  };
}

const MOCK_SCAN: MigrateScan = {
  launchers: [
    {
      id: 'prism',
      brand: 'prism',
      title: 'Prism Launcher',
      root: 'C:\\Users\\Игрок\\AppData\\Roaming\\PrismLauncher',
      packs: [
        mockPack('p1', 'All the Mods 9', '1.20.1', 'forge', '47.2.0', 412, 3, 4.6, { project: { platform: 'curseforge', projectId: '715572', fileId: '5000000' } }),
        mockPack('p2', 'Fabulously Optimized', '1.21.1', 'fabric', '0.16.5', 87, 1, 0.9, { project: { platform: 'modrinth', projectId: '1KVo5zza', fileId: null }, migrated: 'fabulously-optimized' }),
        mockPack('p3', 'Выживание с друзьями', '1.20.1', 'fabric', '0.15.7', 54, 2, 1.8, { nameTaken: true }),
      ],
    },
    {
      id: 'tl',
      brand: 't-launcher',
      title: 'TLauncher',
      root: 'C:\\Users\\Игрок\\AppData\\Roaming\\.minecraft',
      packs: [mockPack('t1', 'ForgeOptiFine 1.12.2', '1.12.2', 'forge', '14.23.5.2860', 38, 5, 2.2, { notes: ['OptiFine не переносится как загрузчик: в VORDA вместо него — Sodium/Embeddium или FPS-бустер.'] })],
    },
    {
      id: 'cf',
      brand: 'curse-forge',
      title: 'CurseForge',
      root: 'C:\\Users\\Игрок\\curseforge\\minecraft\\Instances',
      packs: [mockPack('c1', 'Мои моды', null, 'vanilla', null, 0, 1, 0.3, { notes: [] })],
    },
  ],
  pending: [{ slug: 'create-above', name: 'Create: Above and Beyond', launcher: 'ATLauncher', source: 'C:\\Users\\Игрок\\AppData\\Roaming\\ATLauncher\\instances\\CreateAboveandBeyond', sourceExists: true }],
  elapsedMs: 640,
};

const wait = (ms: number) => new Promise((r) => setTimeout(r, ms));

/** Мок: `addInstance` кладёт перенесённую сборку в мок-Библиотеку и возвращает её slug. */
export function migrateMock(addInstance: (p: { name: string; minecraft: string; loader: MigrateLoader; loaderVersion: string | null }) => string | Promise<string>): MockHandlers {
  let status: MigrateStatus | null = null;
  let cancel = false;
  let pending = [...MOCK_SCAN.pending];
  const all = () => MOCK_SCAN.launchers.flatMap((l) => l.packs);

  async function run(items: MigrateItem[], parts: MigrateParts) {
    const packs = items.map((it) => {
      if (it.id.startsWith('resume:')) {
        const p = pending.find((x) => 'resume:' + x.slug === it.id)!;
        return { item: it, pack: mockPack(it.id, p.name, '1.18.2', 'forge', '40.2.0', 180, 1, 3.1) };
      }
      return { item: it, pack: all().find((p) => p.id === it.id)! };
    });
    const size = (p: MigratePack) => p.sizes.core + (parts.worlds ? p.sizes.worlds : 0) + (parts.packs ? p.sizes.packs : 0) + (parts.screenshots ? p.sizes.screenshots : 0);
    const s: MigrateStatus = (status = {
      jobId: 'migrate-' + Date.now(),
      running: true,
      stage: 'copy',
      current: '',
      packsDone: 0,
      packsTotal: packs.length,
      filesDone: 0,
      filesTotal: packs.reduce((n, x) => n + x.pack.sizes.files, 0),
      bytesDone: 0,
      bytesTotal: packs.reduce((n, x) => n + size(x.pack), 0),
      linkedBytes: 0,
      speed: 0,
      etaSec: null,
      prepare: null,
      results: [],
      error: null,
      canceled: false,
    });
    for (const { item, pack } of packs) {
      if (item.conflict === 'skip' && (pack.migrated || pack.nameTaken)) {
        s.results = [...s.results, { id: pack.id, name: pack.name, slug: null, ok: true, skipped: true, pending: false, message: 'Пропущена: такая сборка уже есть.', warnings: [] }];
        s.packsDone++;
        continue;
      }
      s.current = pack.name;
      s.stage = 'copy';
      const bytes = size(pack);
      const start = s.bytesDone;
      const files0 = s.filesDone;
      for (let i = 1; i <= 20; i++) {
        if (cancel) break;
        const t = i / 20;
        await wait(120);
        s.bytesDone = start + bytes * t;
        s.filesDone = files0 + Math.round(pack.sizes.files * t);
        s.linkedBytes += pack.sizes.core * 0.05 * 0.6;
        s.speed = 180 * MB + Math.random() * 40 * MB;
        s.etaSec = Math.max(0, Math.round((s.bytesTotal - s.bytesDone) / s.speed));
      }
      s.packsDone++;
      if (cancel) {
        s.results = [...s.results, { id: pack.id, name: pack.name, slug: 'partial', ok: false, skipped: false, pending: true, message: 'Перенос остановлен. Скопированное сохранено — можно продолжить позже.', warnings: [] }];
        break;
      }
      const minecraft = item.minecraft ?? pack.minecraft ?? '1.21.1';
      const slug = await addInstance({ name: pack.nameTaken ? `${pack.name} (Prism Launcher)` : pack.name, minecraft, loader: item.loader ?? pack.loader, loaderVersion: pack.loaderVersion });
      if (item.id.startsWith('resume:')) pending = pending.filter((p) => 'resume:' + p.slug !== item.id);
      s.results = [...s.results, { id: pack.id, name: pack.name, slug, ok: true, skipped: false, pending: false, message: null, warnings: pack.notes }];
    }
    if (!cancel) {
      for (const r of s.results.filter((r) => r.ok && !r.skipped)) {
        s.stage = 'prepare';
        s.current = r.name;
        for (let i = 1; i <= 5; i++) {
          await wait(150);
          s.prepare = [(i / 5) * 420 * MB, 420 * MB];
        }
      }
    }
    s.prepare = null;
    s.speed = 0;
    s.etaSec = null;
    s.stage = 'done';
    s.canceled = cancel;
    s.running = false;
  }

  return {
    migrate_scan: async () => {
      await wait(700);
      return { ...MOCK_SCAN, pending };
    },
    migrate_inspect: async ({ path }) => {
      await wait(400);
      if (!/^[a-z]:\\|^\//i.test(path.trim())) throw new Error('Такой папки нет. Укажи папку лаунчера или сборки целиком.');
      const name = path.split(/[\\/]/).filter(Boolean).pop() ?? 'Папка';
      return [{ id: 'folder-' + name, brand: 'folder', title: 'Папка', root: path, packs: [mockPack('f-' + name, name, '1.20.1', 'fabric', null, 23, 1, 0.6, { guessed: true, notes: ['Версию и загрузчик определили по модам — проверь перед переносом.'] })] }];
    },
    migrate_pick_folder: async () => {
      await wait(300);
      return 'D:\\Игры\\MultiMC';
    },
    migrate_start: ({ items, parts }) => {
      if (status?.running) throw new Error('Перенос уже идёт — дождись окончания или отмени его.');
      cancel = false;
      void run(items, parts);
      return status?.jobId ?? 'migrate-mock';
    },
    migrate_status: () => (status ? { ...status, results: [...status.results] } : null),
    migrate_cancel: () => {
      if (!status?.running) return false;
      cancel = true;
      return true;
    },
    migrate_discard: async ({ slug }) => {
      await wait(200);
      pending = pending.filter((p) => p.slug !== slug);
    },
  };
}
