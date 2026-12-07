// Браузерный мок ядра: тот же контракт, что у Rust, данные — в памяти и localStorage.
// Подсказки для ручной проверки: пароль для любой почты — «vorda1234»;
// код из письма — 123456; 000000 — «ссылка уже открыта»; ник Notch занят.
import { catalogRef, parseSharedPack } from '../logic/sharedPack';
import type { BridgeImpl } from './index';
import type * as T from './types';
import type { LoaderVersion } from '../logic/loaderVersions';
import { memPlan } from '../logic/memory';
import { FEATURED, FRIENDS, GENRE_EFFECT, LOBBIES, WORLDS } from './mock-data';
import { queryCatalog } from '../logic/filters';
import { plural, shortPhrase } from '../logic/text';
import { toggleCheck } from '../logic/content';
import { shopMock, mockChallengeFinish, mockCreatorShowcase } from './shop-mock';
import { watchMock } from './watch-mock';
import { friendsMock, mockAsks, ALL_FRIENDS } from './friends-mock';
import { monetizeMock } from './monetize-mock';
import { quests2Mock } from './quests2-mock';
import { atelierMock } from './atelier-mock';
import { inviteLinksMock } from './invite-links';
import { guideMock } from './guide';
import { chatMock } from './chat';
import { genesisMock } from './genesis-mock';
import { hostingMock } from './hosting-mock';
import { migrateMock } from './migrate';
import { selftestMock } from './selftest';
import { filmingMock } from './filming';
import { companyMock } from './company';
import { pulseMock, pulseMockAfterGame, type PulseMockHandlers } from './pulse-mock';

type Listener = (p: unknown) => void;
const listeners = new Map<string, Set<Listener>>();
function emit<E extends keyof T.Events>(event: E, payload: T.Events[E]) {
  listeners.get(event)?.forEach((cb) => cb(payload));
}
const wait = (ms: number) => new Promise((r) => setTimeout(r, ms));
const LS = 'vorda.mock.';
function load<V>(k: string, d: V): V {
  try {
    const s = localStorage.getItem(LS + k);
    return s ? (JSON.parse(s) as V) : d;
  } catch {
    return d;
  }
}
function save(k: string, v: unknown) {
  try {
    localStorage.setItem(LS + k, JSON.stringify(v));
  } catch {
    /* приватный режим */
  }
}

/* ---------- Система и настройки ---------- */
const SYSTEM: T.SystemInfo = {
  ramMb: 16384,
  cpuName: 'AMD Ryzen 5 5600',
  cpuThreads: 12,
  gpuName: 'NVIDIA GeForce RTX 3060',
  // L12: ноутбук с двумя видеокартами — в карточке совместимости видно, какая пойдёт в игру, и переключатель
  gpus: [
    { name: 'AMD Radeon(TM) Graphics', vendor: 'AMD', vramMb: 512, discrete: false },
    { name: 'NVIDIA GeForce RTX 3060', vendor: 'NVIDIA', vramMb: 6144, discrete: true },
  ],
  gameGpu: { name: 'NVIDIA GeForce RTX 3060', discrete: true, hybrid: true, forced: true, note: '' },
  disks: [
    { path: 'C:\\', label: 'Система', freeMb: 61_000, totalMb: 476_000 },
    { path: 'D:\\', label: 'Игры', freeMb: 412_000, totalMb: 931_000 },
  ],
};

export const DEFAULT_PREFS: T.Preferences = {
  storagePath: 'D:\\VORDA',
  memoryMb: 6144,
  memoryAuto: true,
  javaPath: null,
  autoTune: true,
  lowPcGame: false,
  closeOnLaunch: true,
  accent: 'copper',
  gfx: 'auto',
  motion: 'system',
  keyHints: false,
  uiScale: 100,
  season: 'auto',
  windowSize: '1390x930',
  clock24: true,
  sfx: true,
  sfxVolume: 60,
  music: false,
  musicVolume: 35,
  dnd: false,
  sleepEnabled: true,
  shareActivity: true,
  usageStats: true,
  cardEffects: true,
  betaChannel: false,
  onboarded: false,
  likedGenres: [],
  gameFullscreen: true,
  gameWidth: 1600,
  gameHeight: 900,
  boost: false,
};

/* ---------- Каталог ---------- */
interface RawPack {
  id: string;
  name: string;
  description: string;
  genres: T.Genre[];
  versions: string[];
  loaders: string[];
  author: string;
  cover: string | null;
  downloads: number | null;
  modCount: number | null;
  ru: boolean;
  installable: boolean;
}
let catalog: T.PackSummary[] | null = null;
const rawById = new Map<string, RawPack>();

async function getCatalog(): Promise<T.PackSummary[]> {
  if (catalog) return catalog;
  const raw: RawPack[] = await fetch('/mock/catalog.json').then((r) => r.json());
  const friendsBy = new Map<string, T.FriendRef[]>();
  for (const fr of FRIENDS) if (fr.packId) friendsBy.set(fr.packId, [...(friendsBy.get(fr.packId) ?? []), { id: fr.id, nick: fr.nick, avatar: fr.avatar }]);
  catalog = raw.map((p) => {
    rawById.set(p.id, p);
    const feat = FEATURED[p.id];
    return {
      id: p.id,
      name: p.name,
      phrase: feat?.phrase ?? shortPhrase(p.description, p.name),
      genres: p.genres,
      loader: (p.loaders[0] ?? 'Forge') as T.Loader,
      version: p.versions[0] ?? '—',
      versions: p.versions,
      modCount: p.modCount,
      ru: p.ru,
      cover: p.cover,
      author: p.author,
      downloads: p.downloads,
      effect: feat?.effect ?? GENRE_EFFECT[p.genres[0] ?? 'other'] ?? 'none',
      minRamMb: feat?.minRamMb ?? null,
      installable: p.installable,
      friendsPlaying: friendsBy.get(p.id) ?? [],
    };
  });
  return catalog;
}
async function pack(id: string) {
  return (await getCatalog()).find((p) => p.id === id) ?? null;
}

/* ---------- Версии загрузчиков ---------- */
const LV = (id: string, o: Partial<LoaderVersion> = {}): LoaderVersion => ({ id, recommended: false, latest: false, stable: !/beta|alpha|rc/i.test(id), ...o });
function loaderList(mc: string, loader: string): LoaderVersion[] {
  const key = `${loader}@${mc}`;
  const forge: Record<string, string[]> = {
    '1.21.4': ['54.1.0', '54.0.26', '54.0.12'],
    '1.21.1': ['52.1.3', '52.1.0', '52.0.40', '52.0.16'],
    '1.20.4': ['49.1.0', '49.0.49', '49.0.30'],
    '1.20.1': ['47.4.16', '47.4.10', '47.4.0', '47.3.39', '47.3.22', '47.3.0', '47.2.20', '47.2.0', '47.1.106'],
    '1.19.2': ['43.4.4', '43.4.0', '43.3.13', '43.2.0'],
    '1.18.2': ['40.2.21', '40.2.10', '40.2.0'],
    '1.16.5': ['36.2.42', '36.2.39', '36.2.34'],
    '1.12.2': ['14.23.5.2860', '14.23.5.2859', '14.23.5.2855'],
    // Настоящие сборки Forge 1.7.10 (maven-metadata, рекомендуемая — promotions_slim)
    '1.7.10': ['10.13.4.1614', '10.13.4.1566', '10.13.4.1558', '10.13.2.1291'],
  };
  const forgeRec: Record<string, string> = { '1.21.1': '52.1.0', '1.20.1': '47.3.0', '1.19.2': '43.4.0', '1.18.2': '40.2.0', '1.16.5': '36.2.34', '1.12.2': '14.23.5.2859', '1.7.10': '10.13.4.1614' };
  const neo: Record<string, string[]> = {
    '1.21.4': ['21.4.140', '21.4.136', '21.4.120', '21.4.0-beta'],
    '1.21.1': ['21.1.259', '21.1.250', '21.1.228', '21.1.215', '21.1.200', '21.1.172', '21.1.0-beta'],
    '1.20.4': ['20.4.237', '20.4.230', '20.4.200'],
    '1.20.1': ['47.1.106', '47.1.100', '47.1.84'],
  };
  const neoRec: Record<string, string> = { '1.21.1': '21.1.228', '1.21.4': '21.4.136' };
  let ids: string[] = [];
  let rec: string | null = null;
  if (loader === 'Forge') [ids, rec] = [forge[mc] ?? [], forgeRec[mc] ?? null];
  else if (loader === 'NeoForge') [ids, rec] = [neo[mc] ?? [], neoRec[mc] ?? null];
  else if (loader === 'Fabric' && mc === '1.7.10') [ids, rec] = [[], null];
  else if (loader === 'Fabric') [ids, rec] = [['0.16.10', '0.16.9', '0.16.7', '0.16.5', '0.15.11', '0.17.0-beta.2'], '0.16.9'];
  else if (loader === 'Quilt') [ids, rec] = [mc === '1.12.2' || mc === '1.16.5' || mc === '1.7.10' ? [] : ['0.28.0-beta.3', '0.27.1', '0.26.4', '0.26.1'], '0.27.1'];
  void key;
  const list = ids.map((id) => LV(id));
  const firstStable = list.find((v) => v.stable);
  if (firstStable) firstStable.latest = true;
  for (const v of list) if (v.id === (rec ?? firstStable?.id)) v.recommended = true;
  return list;
}
const defaultLoaderVersion = (loader: string, mc: string) => (loader === 'Vanilla' ? null : (loaderList(mc, loader).find((v) => v.recommended)?.id ?? null));

/* ---------- Библиотека ---------- */
const H = 3600_000;
const D = 86400_000;
function inst(id: string, o: Partial<T.Instance>): T.Instance {
  const feat = FEATURED[id];
  return {
    slug: id,
    packId: id,
    name: id,
    phrase: feat?.phrase ?? '',
    loader: 'Forge',
    version: '1.20.1',
    modCount: null,
    cover: `/covers/thumb/${id}.webp`,
    effect: feat?.effect ?? 'none',
    state: 'ready',
    progress: null,
    error: null,
    playMinutes: 0,
    lastPlayed: null,
    worlds: [],
    memoryMb: null,
    favorite: false,
    loaderVersion: null,
    ...o,
  };
}
const withLoader = (list: T.Instance[]) => list.map((i) => ({ ...i, loaderVersion: i.loaderVersion ?? (i.loader === 'Forge' && i.version === '1.20.1' ? '47.4.10' : defaultLoaderVersion(i.loader, i.version)) }));
let library: T.Instance[] = withLoader(load<T.Instance[]>('library', [
  inst('immortal', { name: 'Immortal', modCount: 261, playMinutes: 47 * 60 + 20, lastPlayed: Date.now() - 20 * H, worlds: [{ id: 'w1', name: 'Бессмертные', lastPlayed: Date.now() - 20 * H, mode: 'Выживание' }, { id: 'w2', name: 'Тест боссов', lastPlayed: Date.now() - 6 * D, mode: 'Творческий' }] }),
  inst('aeronautics', { name: 'All of Aeronautics', loader: 'NeoForge', version: '1.21.1', modCount: 242, playMinutes: 12 * 60 + 5, lastPlayed: Date.now() - 2 * D, state: 'update', worlds: [{ id: 'w3', name: 'Небесная верфь', lastPlayed: Date.now() - 2 * D, mode: 'Выживание' }] }),
  inst('tlou', { name: 'The Last of Us', modCount: 264, playMinutes: 95, lastPlayed: Date.now() - 9 * D, worlds: [{ id: 'w4', name: 'Бостон', lastPlayed: Date.now() - 9 * D, mode: 'Выживание' }] }),
  inst('celestia-2', { name: 'Celestia', loader: 'Fabric', modCount: 413, playMinutes: 0, lastPlayed: null, state: 'error', error: 'Скачай вручную: 1 мод — автор запретил раздачу через лаунчеры', blocked: [{ name: 'Celestia Core', fileName: 'celestia-core-1.4.jar', website: 'https://www.curseforge.com/minecraft/mc-mods/celestia-core', folder: 'mods' }, { name: 'Celestia Sky', fileName: 'CelestiaSky-x32.zip', website: null, folder: 'resourcepacks' }] }),
  inst('avaloria', { name: 'Avaloria', loader: 'NeoForge', version: '1.21.1', modCount: 265, playMinutes: 8 * 60, lastPlayed: Date.now() - 4 * D, favorite: true, worlds: [{ id: 'w5', name: 'Деревня у реки', lastPlayed: Date.now() - 4 * D, mode: 'Выживание' }] }),
  // своя сборка: версию загрузчика можно менять
  inst('moya-create', { packId: null, name: 'Моя сборка на Create', phrase: 'Собрана вручную: Create и аддоны', loader: 'Forge', version: '1.20.1', loaderVersion: '47.4.10', modCount: 38, cover: null, effect: 'sparks' }),
]));
function saveLib() {
  save('library', library);
  emit('library-changed', library);
}

// OptiFine (03.12): маленький список как у BMCLAPI — стабильные и предварительные, минимальный Forge
const OF_MOCK: Record<string, T.OptiFineVersion[]> = {
  '1.21.10': [{ id: '1.21.10_HD_U_J7_pre5', title: 'HD U J7 pre5', preview: true, forge: null }],
  '1.21.4': [{ id: '1.21.4_HD_U_J3', title: 'HD U J3', preview: false, forge: 'Forge 54.0.34' }],
  '1.21.1': [{ id: '1.21.1_HD_U_J1', title: 'HD U J1', preview: false, forge: 'Forge 52.0.16' }],
  '1.20.1': [{ id: '1.20.1_HD_U_I6', title: 'HD U I6', preview: false, forge: 'Forge 47.2.18' }, { id: '1.20.1_HD_U_I5', title: 'HD U I5', preview: false, forge: 'Forge 47.0.35' }],
  '1.16.5': [{ id: '1.16.5_HD_U_G8', title: 'HD U G8', preview: false, forge: 'Forge 36.1.0' }],
  '1.12.2': [{ id: '1.12.2_HD_U_G5', title: 'HD U G5', preview: false, forge: 'Forge #2847' }],
  '1.8.9': [{ id: '1.8.9_HD_U_M5', title: 'HD U M5', preview: false, forge: 'Forge #1902' }],
  '1.7.10': [{ id: '1.7.10_HD_U_E7', title: 'HD U E7', preview: false, forge: 'Forge #1614' }],
};
function mockOptiFine(mc: string): T.OptiFineVersion[] {
  return OF_MOCK[mc] ?? [];
}
function mockOptiFineInfo(slug: string): T.OptiFineInfo {
  const i = library.find((x) => x.slug === slug);
  const mc = i?.version ?? '';
  const l = i?.loader ?? 'Vanilla';
  const cmp = (a: string, b: string) => a.split('.').map(Number).reduce((r, n, k) => r || n - (Number(b.split('.')[k]) || 0), 0);
  const fabricOk = cmp(mc, '1.14') >= 0 && cmp(mc, '1.20.4') <= 0;
  const mode: T.OptiFineInfo['mode'] = l === 'Vanilla' ? 'standalone' : l === 'Forge' ? 'mod' : l === 'Fabric' && fabricOk ? 'optifabric' : 'unsupported';
  const notes: Record<T.OptiFineInfo['mode'], string> = {
    mod: 'OptiFine — мод для Forge: графика, зум, шейдеры. Не уживается с Embeddium, Rubidium и Oculus. Скачивается с optifine.net.',
    optifabric: 'На Fabric OptiFine работает через OptiFabric: может ломать другие моды и несовместим с Sodium и Iris (они быстрее). Скачивается с optifine.net.',
    standalone: 'Minecraft + OptiFine без модов: шейдеры, зум, тонкая настройка графики. Скачивается с optifine.net и собирается при запуске.',
    unsupported: '',
  };
  const base: T.OptiFineInfo = { mode, enabled: false, offInContent: false, installed: null, available: null, reason: '', note: notes[mode], conflicts: [], disabled: [] };
  if (mode === 'unsupported') {
    base.reason =
      l === 'NeoForge'
        ? 'OptiFine не работает на NeoForge. Для FPS поставь Sodium или Embeddium, для шейдеров — Iris (или Oculus на 1.20.1): их добавит каталог «Шейдеры».'
        : l === 'Fabric'
          ? `На Fabric OptiFine запускается только через OptiFabric, а он выходил для Minecraft 1.14–1.20.4, не для ${mc}. Для FPS и шейдеров поставь Sodium и Iris — они лучше и быстрее.`
          : 'OptiFine не работает на Quilt. Для FPS и шейдеров поставь Sodium и Iris.';
    return base;
  }
  const list = mockOptiFine(mc).filter((v) => mode !== 'mod' || v.forge);
  base.available = list.find((v) => !v.preview) ?? list[0] ?? null;
  if (!base.available) base.reason = mockOptiFine(mc).length ? `OptiFine для ${mc} пока не поддерживает Forge — только Minecraft без модов.` : `Для Minecraft ${mc} OptiFine пока не вышел.`;
  const on = load<Record<string, string>>('optifineOn', {})[slug];
  if (on) {
    base.enabled = true;
    base.installed = mockOptiFine(mc).find((v) => v.id === on) ?? { id: on, title: on.split('_').slice(1).join(' '), preview: false, forge: null };
  }
  if (mode === 'mod' && !on) base.conflicts = (content.get(slug) ?? []).filter((c) => c.enabled && /embeddium|rubidium|oculus/i.test(c.name)).map((c) => ({ file: c.file, name: c.name }));
  return base;
}

const content = new Map<string, T.ContentItem[]>();
function contentFor(slug: string): T.ContentItem[] {
  if (!content.has(slug)) {
    const m = (id: string, name: string, kind: T.ContentKind = 'mod', o: Partial<T.ContentItem> = {}): T.ContentItem => ({ id, modId: id, kind, name, file: id + (kind === 'mod' ? '.jar' : '.zip'), enabled: true, requires: [], conflicts: [], ...o });
    // Проблемы из реальных обращений: The Last of Us — аддон без EMI (ClassNotFound), Avaloria — два JEI
    const extra: T.ContentItem[] =
      slug === 'tlou'
        ? [m('emi-addon', 'EMI Loot', 'mod', { requires: ['emi'] })]
        : slug === 'avaloria'
          ? [m('jei-old', 'Just Enough Items', 'mod', { modId: 'jei', file: 'jei-1.21.1-neoforge-19.5.jar' })]
          : [];
    content.set(slug, [
      ...extra,
      m('architectury', 'Architectury API'),
      m('geckolib', 'GeckoLib'),
      m('create', 'Create', 'mod', { requires: ['architectury'] }),
      m('cataclysm', "L_Ender's Cataclysm", 'mod', { requires: ['geckolib'] }),
      m('jei', 'Just Enough Items', 'mod', { file: 'jei-1.21.1-neoforge-19.21.jar' }),
      m('embeddium', 'Embeddium', 'mod', { conflicts: ['optifine'] }),
      m('optifine', 'OptiFine', 'mod', { enabled: false, conflicts: ['embeddium'] }),
      m('oculus', 'Oculus', 'mod', { requires: ['embeddium'] }),
      m('vorda-nexus', 'VORDA Nexus'),
      m('complementary', 'Complementary Reimagined', 'shader'),
      m('bsl', 'BSL Shaders', 'shader', { enabled: false }),
      m('faithful', 'Faithful 32x', 'resourcepack', { enabled: false }),
      m('ru-pack', 'Русификация VORDA', 'resourcepack'),
    ]);
  }
  return content.get(slug)!;
}
/** Отчёт как у ядра (content_check): чего не хватает, что конфликтует, что задвоено */
function contentReport(slug: string): T.ContentIssues {
  const on = contentFor(slug).filter((i) => i.enabled && i.kind === 'mod');
  const has = (id: string) => on.some((i) => i.id === id || i.modId === id);
  const missing = new Map<string, string[]>();
  for (const i of on) for (const r of i.requires) if (!has(r)) missing.set(r, [...(missing.get(r) ?? []), i.id]);
  const conflicts: T.ContentIssues['conflicts'] = [];
  for (const i of on) for (const c of i.conflicts) if (has(c) && i.id < c) conflicts.push({ a: i.id, b: c, reason: 'Оба меняют рендер чанков' });
  const byId = new Map<string, string[]>();
  for (const i of on) byId.set(i.modId ?? i.id, [...(byId.get(i.modId ?? i.id) ?? []), i.file]);
  return {
    missing: [...missing].map(([modId, requiredBy]) => ({ modId, requiredBy })),
    conflicts,
    duplicates: [...byId].filter(([, files]) => files.length > 1).map(([modId, files]) => ({ modId, files: files.sort() })),
  };
}
const MODS: (T.ModHit & { id: string; loaders: T.Loader[]; deps?: string[] })[] = [
  { id: 'emi', source: { kind: 'modrinth', projectId: 'emi' }, name: 'EMI', summary: 'Рецепты и поиск предметов', icon: null, downloads: 9_400_000, loaders: ['Forge', 'NeoForge', 'Fabric'] },
  { id: 'jei', source: { kind: 'modrinth', projectId: 'jei' }, name: 'Just Enough Items', summary: 'Рецепты и поиск предметов', icon: null, downloads: 280_000_000, loaders: ['Forge', 'NeoForge', 'Fabric'] },
  { id: 'sodium', source: { kind: 'modrinth', projectId: 'sodium' }, name: 'Sodium', summary: 'Быстрый рендер — больше FPS', icon: null, downloads: 60_000_000, loaders: ['Fabric', 'Quilt'] },
  { id: 'irons_spellbooks', source: { kind: 'modrinth', projectId: 'irons-spells' }, name: "Iron's Spells 'n Spellbooks", summary: 'Заклинания, свитки и школы магии', icon: null, downloads: 14_000_000, loaders: ['Forge', 'NeoForge'], deps: ["Iron's Lib", 'Curios API', 'Player Animator'] },
  { id: 'create', source: { kind: 'modrinth', projectId: 'create' }, name: 'Create', summary: 'Механизмы, конвейеры и поезда', icon: null, downloads: 70_000_000, loaders: ['Forge', 'NeoForge'] },
];
/* ---------- Волна 3: исправление, оптимизация, пати ---------- */
const fixPlans = new Map<string, { slug: string; plan: T.FixPlan }>();
const fixUndo = new Map<string, () => void>();
function addMockMod(slug: string, modId: string) {
  const list = contentFor(slug);
  if (!list.some((i) => i.modId === modId || i.id === modId))
    list.push({ id: modId, modId, kind: 'mod', name: MODS.find((m) => m.id === modId)?.name ?? modId, file: modId + '.jar', enabled: true, requires: [], conflicts: [] });
}
function disableMockMod(slug: string, modId: string) {
  for (const i of contentFor(slug)) if (i.id === modId || i.modId === modId) i.enabled = false;
}
function restoreContent(slug: string, json: string) {
  const v = JSON.parse(json) as T.ContentItem[] | null;
  if (v) content.set(slug, v);
  else content.delete(slug);
}
const optState = new Map<string, T.OptimizeState>();
let party: T.Party | null = null;
let failNextFix = false;
let worldOpenTried = false;
let nexusOn = false;
const clone = <V,>(v: V): V => JSON.parse(JSON.stringify(v)) as V;
const snapshots = new Map<string, T.Snapshot[]>();
function snapsFor(slug: string) {
  if (!snapshots.has(slug))
    snapshots.set(slug, [
      { id: 's1', label: 'Автоснимок', kind: 'auto', createdAt: Date.now() - 21 * H, sizeMb: 610 },
      { id: 's2', label: 'Перед обновлением модов', kind: 'safe', createdAt: Date.now() - 3 * D, sizeMb: 590 },
    ]);
  return snapshots.get(slug)!;
}
// 30.11: VORDA Link сборки (переключатель у «Играть»); 'inherit' — ещё не спрашивали
const mockLink = new Map<string, 'inherit' | 'on' | 'off'>();
const instSettings = new Map<string, T.InstanceSettings>();

/* ---------- Установки ---------- */
const installs = new Map<string, T.InstallProgress>();
const installTimers = new Map<string, ReturnType<typeof setInterval>>();
function runInstall(id: string, name: string, jobId?: string) {
  const p: T.InstallProgress = { id, jobId: jobId ?? 'inst-' + id, slug: id, name, progress: 0, speedKbs: 0, stage: 'Скачиваем манифест', paused: false, done: false, error: null, note: null };
  let stall = 0; // имитация медленного сервера Mojang около 45 %: ядро само уходит на зеркало
  installs.set(id, p);
  const stages = ['Скачиваем манифест', 'Скачиваем моды', 'Проверяем файлы', 'Ставим Java и загрузчик', 'Готово'];
  const t = setInterval(() => {
    if (p.paused) return;
    if (p.progress > 0.45 && stall < 8) {
      stall++;
      p.speedKbs = 0;
      if (stall > 3) p.note = 'Сервер Mojang отвечает медленно — переключились на зеркало VORDA. Уже скачанное сохраняется.';
      emit('install-progress', { ...p });
      return;
    }
    p.progress = Math.min(1, p.progress + 0.035 + Math.random() * 0.03);
    p.speedKbs = 8000 + Math.round(Math.random() * 9000);
    if (p.note && stall >= 8) p.note = 'Качаем через зеркало VORDA';
    p.stage = stages[Math.min(stages.length - 2, Math.floor(p.progress * (stages.length - 1)))];
    const li = library.find((i) => i.slug === id);
    if (li) li.progress = p.progress;
    if (p.progress >= 1) {
      p.done = true;
      p.stage = 'Готово';
      p.speedKbs = null;
      clearInterval(t);
      installTimers.delete(id);
      if (li) {
        li.state = 'ready';
        li.progress = null;
        li.error = null;
      }
      saveLib();
      emit('notification', { id: 'n' + Date.now(), kind: 'install', title: `${name} установлена`, text: 'Можно играть.', at: Date.now(), read: false, action: { label: 'Открыть', route: `instance:${id}` } });
    }
    emit('install-progress', { ...p });
  }, 400);
  installTimers.set(id, t);
}

/* ---------- Игра ---------- */
let game: T.GameState = { state: 'idle' };
const MB_ = 1024 * 1024;
/** Волна 3: id последнего запуска — ядро присылает его в событиях игры, ошибки показываем только своему запуску */
let launchId: string | null = null;
function setGame(g: T.GameState) {
  // честный замер бустера: игра закрылась — следующий запуск или итог
  if (g.state === 'idle' && game.state === 'running') mockBenchStep(game.slug);
  game = g;
  // вылет или выход из игры — сборка больше не «в игре»
  if (g.state === 'crashed' || g.state === 'idle') for (const i of library) if (i.state === 'running') i.state = 'ready';
  emit('game-state', g);
}


async function runLaunch(slug: string, i: T.Instance | undefined, force: boolean, id: string) {
  // Как ядро: сначала проверка модов. Не запустится — reason 'mods', а не общий краш
  if (i && !force) {
    setGame({ state: 'preparing', slug, stage: 'Проверяем моды', progress: 0.1, launchId: id });
    await wait(600);
    const r = contentReport(slug);
    if (r.missing.length || r.conflicts.length) {
      const first = r.missing[0] ? `Не хватает мода ${r.missing[0].modId}` : `Конфликт: ${r.conflicts[0].a} и ${r.conflicts[0].b}`;
      setGame({ state: 'crashed', slug, summary: first, reason: 'mods', launchId: id });
      return;
    }
  }
  // Этапы как у ядра (phase + done/total; байты — чтобы на экране запуска была видна скорость).
  // Первый запуск сборки качает всё, повторный — только проверяет. ?launch=slow — медленно, для проверки экрана.
  const first = !i?.lastPlayed;
  const slow = new URLSearchParams(location.search).get('launch') === 'slow' ? 4 : 1;
  const PH: [string, string, number, number][] = first
    ? [['verify', 'Проверяем файлы', 0, 0], ['java', 'Ставим Java', 42, 46 * MB_], ['libraries', 'Скачиваем библиотеки', 118, 38 * MB_], ['assets', 'Скачиваем звуки и текстуры', 1840, 210 * MB_], ['mods', 'Скачиваем моды', 6, 9 * MB_], ['tuning', 'Настраиваем игру', 0, 0], ['launch', 'Запускаем Minecraft', 0, 0]]
    : [['verify', 'Проверяем файлы', 0, 0], ['libraries', 'Скачиваем библиотеки', 118, 0], ['tuning', 'Настраиваем игру', 0, 0], ['launch', 'Запускаем Minecraft', 0, 0]];
  setGame({ state: 'preparing', slug, stage: 'Проверяем файлы', progress: 0, launchId: id, phase: 'verify' });
  for (const [phase, stage, total, bytesTotal] of PH) {
    if (game.state !== 'preparing' || game.launchId !== id) return; // отменили
    const ticks = total ? 8 * slow : 3 * slow;
    for (let k = 0; k <= ticks; k++) {
      if (game.state !== 'preparing' || game.launchId !== id) return;
      const f = k / ticks;
      setGame({ state: 'preparing', slug, stage, progress: f, launchId: id, phase, done: Math.round(total * f), total, ...(bytesTotal ? { bytes: Math.round(bytesTotal * f), bytesTotal } : {}) });
      await wait(160 + Math.random() * 80);
    }
  }
  if (i) {
    i.lastPlayed = Date.now();
    i.state = 'running';
    saveLib();
  }
  setGame({ state: 'running', slug, startedAt: Date.now(), launchId: id });
}

/* ---------- Аккаунты ---------- */
let account: T.VordaAccount | null = load('account', null);
let gameAccounts: T.GameAccount[] = load('gameAccounts', []);
const pendingReg = new Map<string, { code: string; nick: string }>();
let devicePolls = 0;
let msPolls = 0;
/** Мок: вход идёт в окне Microsoft (а не кодом). */
let msInWindow = false;
const mkAccount = (email: string, nick: string): T.VordaAccount => ({ id: 'acc-' + nick.toLowerCase(), nick, email, avatar: 'traveler', level: 7, plus: false });
const mkGame = (id: string, kind: T.GameAccountKind, name: string, skinUrl: string | null = null, capeUrl: string | null = null, slim = false): T.GameAccount => ({
  id,
  kind,
  name,
  uuid: crypto.randomUUID(),
  skinUrl,
  capeUrl,
  slim,
  active: true,
  stale: false,
});
function putGameAccount(a: T.GameAccount): T.GameAccount {
  gameAccounts = [...gameAccounts.filter((g) => g.id !== a.id).map((g) => ({ ...g, active: false })), a];
  save('gameAccounts', gameAccounts);
  return a;
}
function msScenario(): string {
  try {
    return new URLSearchParams(location.search).get('ms') ?? localStorage.getItem(LS + 'ms') ?? 'ok';
  } catch {
    return 'ok';
  }
}
const MS_FAILURES: Record<string, { error: string; code: T.GameAuthFailureCode }> = {
  'no-license': { error: 'На этом аккаунте Microsoft нет Minecraft: Java Edition. Можно играть без лицензии под ником VORDA.', code: 'no-license' },
  child: { error: 'Это детский аккаунт Microsoft. Взрослый должен добавить его в семью Microsoft (family.microsoft.com) — потом вход заработает.', code: 'child' },
  'no-xbox': { error: 'У этого аккаунта Microsoft нет профиля Xbox. Открой xbox.com, войди тем же аккаунтом — профиль создастся сам, — и попробуй снова.', code: 'no-xbox' },
  'not-approved': { error: 'Microsoft ещё не одобрил приложение VORDA для входа в Minecraft. Пока можно играть без лицензии под ником VORDA.', code: 'not-approved' },
};

/* ---------- AI ---------- */
const undo = new Map<string, () => void>();
/** Мок ответов VORDA AI — схема ui v1 (ai/BLOCKS.md): status → text → steps → card → actions → choices */
function aiReply(message: string, slug: string | null): T.AiReply {
  const m = message.toLowerCase();
  const target = library.find((i) => i.slug === slug) ?? library[0];
  const ui = (blocks: Record<string, unknown>[]) => ({ v: 1, blocks, plain: blocks.map((b) => (b.type === 'text' ? b.text : b.alt)).join('\n\n') });
  const choices = (kind: 'ask' | 'next', question: string, options: { id: string; title: string; reply: string; icon?: string; hint?: string }[]) => ({ type: 'choices', id: 'c1', kind, question, options, alt: (question ? question + ' ' : '') + 'Варианты: ' + options.map((o) => o.title).join(' / ') + '.' });
  const act = (id: string, label: string, args: Record<string, unknown> = {}, confirm: string | null = null, undo: string | null = null, risk = 'low') => ({ id, args, label, confirm, undo, risk });
  if (/фриз|рывк/.test(m)) {
    const text = `Фризы раз в несколько секунд — это сборщик мусора Java: игре тесно в памяти. У «${target.name}» сейчас 4 ГБ, нужно около 8 ГБ — у тебя 16 ГБ, запас есть.`;
    return {
      text,
      actions: [],
      ui: ui([
        { type: 'status', level: 'warn', title: 'Игре не хватает памяти', text: 'Сейчас 4 ГБ, сборке нужно около 8 ГБ', alt: 'Игре не хватает памяти: сейчас 4 ГБ, нужно около 8 ГБ' },
        { type: 'text', text },
        { type: 'actions', items: [act('set-memory', 'Поставить 8 ГБ', { mb: 8192 }, 'Поставить сборке 8 ГБ памяти?', 'Вернуть прежнюю память'), act('open-section', 'Память для всех сборок', { target: 'settings.game.memory' }, null, null, 'none')], alt: 'Кнопки: Поставить 8 ГБ / Память для всех сборок.' },
        choices('next', '', [{ id: 'fps', title: 'А если мало FPS?', reply: 'А если мало FPS?' }, { id: 'how', title: 'Сколько памяти нужно?', reply: 'Сколько памяти нужно сборке?' }]),
      ]),
    };
  }
  if (/мало fps|фпс|fps/.test(m)) {
    const text = `Мало FPS в «${target.name}» почти всегда лечится модами рендера и дальностью прорисовки — картинка почти не меняется.`;
    return {
      text,
      actions: [],
      ui: ui([
        { type: 'text', text },
        { type: 'card', kind: 'mod', name: 'Embeddium', slug: 'embeddium', why: 'быстрый рендер, +30–60% FPS', alt: 'Embeddium — быстрый рендер' },
        { type: 'card', kind: 'mod', name: 'FerriteCore', slug: 'ferrite-core', why: 'меньше памяти', alt: 'FerriteCore — меньше памяти' },
        { type: 'actions', items: [act('tuning', 'Оптимизировать сборку', { profile: 'auto' }, null, 'tuning_restore')], alt: 'Кнопки: Оптимизировать сборку.' },
        choices('next', '', [{ id: 'shaders', title: 'А шейдеры оставить?', reply: 'А шейдеры можно оставить?' }, { id: 'undo', title: 'Как вернуть как было?', reply: 'Как вернуть как было?' }]),
      ]),
    };
  }
  if (/памят|лаг|тормоз/.test(m)) {
    const text = `Посмотрел «${target.name}»: ${target.modCount != null ? `${target.modCount} ${plural(target.modCount, ['мод', 'мода', 'модов'])}` : 'много модов'}, игре выделено 4 ГБ. Уточни, как именно лагает — от этого зависит лечение.`;
    return {
      text,
      actions: [],
      ui: ui([
        { type: 'text', text },
        { type: 'steps', title: 'Что я проверил', items: [{ text: 'Моды и загрузчик', state: 'done' }, { text: 'Память игры и ПК', state: 'done' }, { text: 'Понять, как именно лагает', state: 'current' }], alt: 'Что я проверил: ✓ Моды и загрузчик; ✓ Память игры и ПК; → Понять, как именно лагает' },
        choices('ask', 'Что именно тормозит?', [
          { id: 'fps', icon: 'gauge', title: 'Мало FPS', hint: 'картинка дёргается всё время', reply: 'Мало FPS' },
          { id: 'freeze', icon: 'clock', title: 'Фризы и рывки', hint: 'зависает на секунду раз в несколько секунд', reply: 'Фризы и рывки' },
          { id: 'load', icon: 'download', title: 'Долго грузится мир', hint: 'чанки появляются медленно', reply: 'Долго грузится мир' },
          { id: 'other', icon: 'more', title: 'Другое', reply: 'Другое, опишу сам' },
        ]),
      ]),
    };
  }
  if (/краш|вылет|крэш|ошибк|не запуск/.test(m)) {
    const text = 'Последний вылет — из-за **OptiFine**: он конфликтует с **Embeddium**, оба меняют рендер чанков.';
    return {
      text,
      actions: [],
      ui: ui([
        { type: 'status', level: 'bad', title: 'Нашёл причину', text: 'OptiFine и Embeddium вместе не работают', alt: 'Нашёл причину: OptiFine и Embeddium вместе не работают' },
        { type: 'text', text },
        { type: 'steps', title: 'Разбор вылета', items: [{ text: 'Журнал прочитан', state: 'done' }, { text: 'Причина найдена', state: 'done' }, { text: 'Исправить и проверить', state: 'current' }], alt: 'Разбор вылета: ✓ Журнал прочитан; ✓ Причина найдена; → Исправить и проверить' },
        { type: 'actions', items: [act('fix-with-ai', 'Исправить с VORDA AI', {}, null, null, 'none'), act('disable-mod', 'Выключить OptiFine', { file: 'optifine.jar' }, 'Выключить мод OptiFine? Вернуть можно в «Содержимом».', 'enable-mod'), act('open-logs', 'Открыть журнал', { file: 'crash' }, null, null, 'none')], alt: 'Кнопки: Исправить с VORDA AI / Выключить OptiFine / Открыть журнал.' },
        choices('next', '', [{ id: 'nohelp', title: 'А если не поможет?', reply: 'А если не поможет?' }, { id: 'support', title: 'Написать в поддержку', reply: 'Хочу написать в поддержку' }]),
      ]),
    };
  }
  if (/поддержк/.test(m)) {
    const text = 'Открою «Обращение» с готовым текстом — оператор ответит на почту.';
    return { text, actions: [], ui: ui([{ type: 'text', text }, { type: 'actions', items: [act('open-support', 'Написать оператору', { topic: 'Вылет', summary: 'Игра вылетает: OptiFine и Embeddium' }, null, null, 'none')], alt: 'Кнопки: Написать оператору.' }]) };
  }
  // Подбор (как сайт с 04.12, lib/assistant-picks.mjs): сразу 2–4 сборки из каталога с кнопками, уточнение — после
  if (/сборк|сборок|посовет|во что|что поиграть|магию|технику|уютное|с другом/.test(m)) {
    const coop = /друг|друз|вдво|вместе/.test(m);
    const text = coop
      ? 'Вот что хорошо идёт вдвоём и потянет твой ПК:\n- **Immortal** — RPG с боссами, 1.20.1 Forge, нужен мощный ПК\n- **All of Aeronautics** — строить воздушные корабли на Create, 1.21.1 NeoForge\n- **Avaloria** — уютные приключения, 1.21.1 NeoForge\n\nУ вас обоих должна стоять одна сборка: поставь её и позови друга через «Друзья» → «Позвать» — у него она поставится сама.'
      : 'Вот что стоит попробовать:\n- **Immortal** — RPG с боссами, 1.20.1 Forge\n- **All of Aeronautics** — техника и корабли на Create, 1.21.1 NeoForge\n- **Avaloria** — уютные приключения, 1.21.1 NeoForge';
    const picks: [string, string, string][] = [
      ['immortal', 'Immortal', 'боссы и прокачка · 1.20.1 Forge · мощный ПК · с друзьями'],
      ['aeronautics', 'All of Aeronautics', 'корабли на Create · 1.21.1 NeoForge · мощный ПК · с друзьями'],
      ['avaloria', 'Avaloria', 'уютные приключения · 1.21.1 NeoForge · мощный ПК · с друзьями'],
    ];
    const acts = [act('install-pack', 'Установить «Immortal»', { pack: 'immortal' }, 'Установить сборку «Immortal»?', 'Сборку можно удалить в «Библиотеке».'), ...(coop ? [act('invite-friend', 'Позвать друга', {}, null, null, 'none')] : []), act('build-pack', 'Собрать свою', {}, null, null, 'none')];
    return {
      text,
      actions: [],
      ui: ui([
        { type: 'text', text },
        ...picks.map(([id, name, why]) => ({ type: 'card', kind: 'modpack', name, slug: id, why, alt: `${name} — ${why}` })),
        { type: 'actions', items: acts, alt: 'Кнопки: ' + acts.map((a) => a.label).join(' / ') + '.' },
        choices('ask', 'Подобрать точнее — что ближе?', [
          { id: 'rpg', icon: 'quest', title: 'Приключения и боссы', reply: 'Подбери сборку с приключениями и боссами' },
          { id: 'tech', icon: 'wrench', title: 'Техника и заводы', reply: 'Подбери сборку с техникой и заводами' },
          { id: 'horror', icon: 'fire', title: 'Хоррор', reply: 'Подбери страшную сборку' },
          { id: 'cozy', icon: 'heart', title: 'Уютная, строить', reply: 'Подбери уютную сборку для строительства' },
        ]),
      ]),
    };
  }
  const text = 'Я помогаю с лаунчером и сборками: почему тормозит, почему вылетело, какой мод выключить, сколько дать памяти. Каждое действие сначала покажу — его можно отменить.';
  return { text, actions: [], ui: ui([{ type: 'text', text }, choices('next', '', [{ id: 'lag', title: 'Почему лагает?', reply: 'Почему лагает сборка?' }, { id: 'crash', title: 'Игра вылетает', reply: 'Игра вылетает' }, { id: 'play', title: 'Во что поиграть?', reply: 'Во что поиграть?' }])]) };
}

/* ---------- Обработчики ---------- */
type Handlers = { [K in T.CmdName]: (args: T.CmdArgs<K>) => Promise<T.CmdResult<K>> | T.CmdResult<K> };

const h: Handlers = {
  ...shopMock,
  ...monetizeMock,
  // «Задания» 2.0 (quests-v2): «Вдвоём» и испытания сезона
  ...quests2Mock((e, p) => emit(e, p)),
  ...atelierMock,
  // «Смотреть друга» — только во внутренней сборке (аудит R2-1); в dev-моке включается VITE_VORDA_WATCH=1
  ...(import.meta.env.VITE_VORDA_WATCH === '1' ? watchMock : ({} as typeof watchMock)),
  ...inviteLinksMock,
  ...chatMock,
  ...hostingMock,
  ...genesisMock,
  // «Друзья» v2 (04.12): 120+ друзей, лента, «Попросить приглашение»
  ...friendsMock,
  // Переезд: перенесённая сборка появляется в мок-Библиотеке
  ...selftestMock(),
  ...filmingMock(),
  ...companyMock(),
  ...migrateMock(({ name, minecraft, loader, loaderVersion }) => {
    const L = ({ vanilla: 'Vanilla', fabric: 'Fabric', forge: 'Forge', neoforge: 'NeoForge', quilt: 'Quilt' } as const)[loader];
    const i = inst('mig-' + (Date.now() % 100000), { packId: null, name, phrase: 'Перенесена из другого лаунчера', loader: L, version: minecraft, loaderVersion, cover: null, effect: 'none', modCount: 0 });
    library = [i, ...library];
    saveLib();
    return i.slug;
  }),
  // Путеводитель — только во внутренней сборке (VITE_VORDA_GUIDE=1): без флага guide-мок и демо-путеводитель не в бандле
  ...(import.meta.env.VITE_VORDA_GUIDE === '1' ? guideMock : ({} as typeof guideMock)),
  system_info: () => SYSTEM,
  read_preferences: () => ({ ...DEFAULT_PREFS, ...load<Partial<T.Preferences>>('prefs', {}) }),
  save_preferences: ({ prefs }) => {
    save('prefs', prefs);
    return prefs;
  },

  auth_session: () => account,
  auth_last_nick: () => load<string | null>('lastNick', null),
  auth_login: async ({ email, password }) => {
    await wait(500);
    if (!navigator.onLine) return { ok: false, code: 'offline' };
    if (email.startsWith('new@')) return { ok: false, code: 'email_not_found' };
    if (password !== 'vorda1234') return { ok: false, code: 'bad_credentials' };
    account = mkAccount(email, email.split('@')[0].replace(/[^A-Za-z0-9_]/g, '').slice(0, 16) || 'Player');
    save('account', account);
    save('lastNick', account.nick);
    return { ok: true, account };
  },
  auth_register_start: async ({ email, nick }) => {
    await wait(450);
    if (email.startsWith('taken@')) return { ok: false, code: 'email_taken' };
    if (nick.toLowerCase() === 'notch') return { ok: false, code: 'nick_taken' };
    pendingReg.set(email, { code: '123456', nick });
    return { ok: true };
  },
  auth_register_resend: async () => {
    await wait(300);
    return { ok: true };
  },
  auth_register_confirm: async ({ email, code }) => {
    await wait(400);
    if (code === '000000') return { ok: false, code: 'link_already_used' };
    if (code === '111111') return { ok: false, code: 'code_expired' };
    if (code !== '123456') return { ok: false, code: 'code_invalid' };
    const nick = pendingReg.get(email)?.nick ?? 'Player';
    account = mkAccount(email, nick);
    save('account', account);
    save('lastNick', nick);
    return { ok: true, account };
  },
  auth_device_start: () => {
    devicePolls = 0;
    return { userCode: 'VRD-7K2Q', verifyUrl: 'https://playvorda.ru/link', expiresIn: 600, interval: 2 };
  },
  auth_device_poll: async () => {
    await wait(200);
    if (++devicePolls < 3) return { state: 'pending' };
    account = mkAccount('player@playvorda.ru', 'Player_UA');
    save('account', account);
    save('lastNick', account.nick);
    return { state: 'done', account };
  },
  auth_sign_out: () => {
    account = null;
    save('account', null);
    // Как ядро: привязки Microsoft/Ely.by живут внутри аккаунта VORDA и стираются при выходе.
    gameAccounts = [];
    save('gameAccounts', gameAccounts);
    emit('account-changed', null);
  },
  auth_reset_link: () => 'https://playvorda.ru/reset',

  game_accounts: () => gameAccounts,
  // Сценарии входа для ручной проверки: ?ms=off|window|window-hang|no-license|child|no-xbox|not-approved (или localStorage vorda.mock.ms).
  // window — как ядро без своего client id (L20): окно login.live.com вместо кода устройства;
  // window-hang — окно «зависло» (жалоба 802B9F31): ждём вечно, пока игрок не нажмёт «Войти кодом».
  game_account_status: () => ({ microsoftReady: msScenario() !== 'off', elybyReady: true }),
  game_account_add_offline: ({ name }) => putGameAccount(mkGame('off-' + name.toLowerCase(), 'offline', name)),
  game_account_microsoft_start: (args) => {
    if (msScenario() === 'off') throw 'Вход Microsoft скоро: VORDA ждёт одобрения Microsoft. Пока можно играть без лицензии под ником VORDA или войти через Ely.by.';
    msPolls = 0;
    msInWindow = msScenario().startsWith('window') && args?.mode !== 'code';
    if (msInWindow) return { userCode: '', verifyUrl: '', expiresIn: 0, interval: 2, window: true };
    return { userCode: 'MS4F9QXZ', verifyUrl: 'https://www.microsoft.com/link?otc=MS4F9QXZ', expiresIn: 900, interval: 2 };
  },
  game_account_microsoft_poll: async () => {
    await wait(200);
    if (++msPolls < 4 || (msInWindow && msScenario() === 'window-hang')) return { state: 'pending' };
    const fail = MS_FAILURES[msScenario()];
    if (fail) return { state: 'failed', ...fail };
    return { state: 'done', account: putGameAccount(mkGame('ms-steve', 'microsoft', 'Steve_Licensed', '/skins/explorer.png', '/skins/cape-aurora.png')) };
  },
  game_account_microsoft_cancel: () => {
    msPolls = -1000;
  },
  game_account_elyby_login: async ({ login, password, totp }) => {
    await wait(600);
    if (password === 'wrong') return { ok: false, error: 'Неверный логин или пароль Ely.by.', code: 'invalid' };
    if (login.toLowerCase().includes('2fa') && !totp) return { ok: false, error: 'Аккаунт защищён двухфакторной защитой. Введи код из приложения-аутентификатора.', code: 'totp' };
    if (totp && totp !== '123456') return { ok: false, error: 'Неверный пароль или код 2FA. Проверь и попробуй снова.', code: 'invalid' };
    const name = login.includes('@') ? 'Ely_Tester' : login.trim().slice(0, 16);
    return { ok: true, account: putGameAccount(mkGame('ely-' + name.toLowerCase(), 'elyby', name, '/skins/sakura.png', '/skins/cape-sakura.png', true)) };
  },
  game_account_select: ({ id }) => {
    gameAccounts = gameAccounts.map((g) => ({ ...g, active: g.id === id }));
    save('gameAccounts', gameAccounts);
    return gameAccounts;
  },
  game_account_remove: ({ id }) => {
    gameAccounts = gameAccounts.filter((g) => g.id !== id);
    if (gameAccounts.length && !gameAccounts.some((g) => g.active)) gameAccounts[0].active = true;
    save('gameAccounts', gameAccounts);
    return gameAccounts;
  },

  catalog_query: async ({ query }) => {
    const all = await getCatalog();
    await wait(60);
    return queryCatalog(all, query, SYSTEM);
  },
  catalog_pack: async ({ id }) => {
    const p = await pack(id);
    if (!p) return null;
    const raw = rawById.get(id)!;
    const featured = !!FEATURED[id];
    return {
      ...p,
      description: raw.description,
      gallery: featured ? [`/covers/${id}.webp`] : p.cover ? [p.cover] : [],
      doList: [],
      mods: featured ? ['Create', 'JEI', 'VORDA Nexus', 'Embeddium', 'GeckoLib', "L_Ender's Cataclysm"] : [],
      modsVerified: featured,
      sizeMb: featured ? 900 + (p.modCount ?? 0) * 2 : null,
    };
  },
  catalog_recommend: async ({ limit }) => {
    const all = await getCatalog();
    const lib = new Set(library.map((i) => i.packId));
    return all.filter((p) => p.installable && !lib.has(p.id)).slice(0, limit);
  },
  catalog_ai_pick: async ({ prompt, answers }) => {
    await wait(900);
    const all = (await getCatalog()).filter((p) => p.installable);
    // L25: ответы карточками — то же ранжирование, что у настоящего моста
    if (answers) {
      const { rankPicks, themesFromNote } = await import('../logic/aiPick');
      return rankPicks(all, { ...answers, play: [...new Set([...answers.play, ...themesFromNote(answers.note ?? '')])] }, SYSTEM);
    }
    const m = prompt.toLowerCase();
    const score = (p: T.PackSummary) =>
      (/маги|колд|фэнт/.test(m) && /маги|заклин|колду/.test(p.phrase.toLowerCase()) ? 3 : 0) +
      (/техн|завод|механ|create|автомат/.test(m) && p.genres.includes('technology') ? 3 : 0) +
      (/выжив|хардкор|сложн/.test(m) && p.genres.includes('survival') ? 2 : 0) +
      (/друз|вместе|компан/.test(m) && /друз|компан/.test(p.phrase) ? 2 : 0);
    return all
      .slice()
      .sort((a, b) => score(b) - score(a))
      .slice(0, 3)
      .map((p) => ({ pack: p, reason: `${p.modCount} ${p.modCount ? 'модов' : ''}, ${p.loader} ${p.version}. ${p.phrase}. На твоём ПК (16 ГБ) пойдёт с запасом.` }));
  },
  catalog_versions: async () => {
    const all = await getCatalog();
    const c = new Map<string, number>();
    for (const p of all) for (const v of p.versions) c.set(v, (c.get(v) ?? 0) + 1);
    return [...c.entries()].filter(([, n]) => n > 20).sort((a, b) => b[1] - a[1]).slice(0, 14).map(([v]) => v);
  },

  library_list: () => library,
  instance_content: ({ slug }) => contentFor(slug),
  instance_remove_content: ({ slug, id }) => {
    const items = contentFor(slug);
    const k = items.findIndex((x) => x.id === id);
    if (k >= 0) items.splice(k, 1);
  },
  instance_toggle_content: ({ slug, id, on }) => {
    const items = contentFor(slug);
    const r = toggleCheck(items, id, on);
    if (r.ok) items.find((i) => i.id === id)!.enabled = on;
    return r;
  },
  instance_verify: async ({ slug }) => {
    await wait(250);
    const { verdictFromReport } = await import('../logic/verdict');
    return verdictFromReport(contentReport(slug), contentFor(slug));
  },
  instance_fix: async ({ slug, fix }) => {
    await wait(500);
    const items = contentFor(slug);
    if (fix.kind === 'install_mod') {
      const hit = MODS.find((x) => x.id === fix.modId);
      items.push({ id: fix.modId, modId: fix.modId, kind: 'mod', name: hit?.name ?? fix.modId, file: fix.modId + '.jar', enabled: true, requires: [], conflicts: [] });
      return { ok: true, message: `${hit?.name ?? fix.modId} поставлен — версия подобрана под сборку` };
    }
    if (fix.kind === 'disable_mod') {
      const it = items.find((i) => i.file === fix.file);
      if (it) it.enabled = false;
      return { ok: true, message: `${it?.name ?? fix.file} выключен — вернуть можно в «Содержимом»` };
    }
    if (fix.kind === 'remove_file') {
      const at = items.findIndex((i) => i.file === fix.file);
      if (at >= 0) items.splice(at, 1);
      return { ok: true, message: `${fix.file} убран` };
    }
    return { ok: true, message: 'Готово' };
  },
  instance_add_files: async ({ slug, kind, paths }) => {
    await wait(400);
    const i = library.find((x) => x.slug === slug);
    const items = contentFor(slug);
    const names = paths.map((p) => p.split(/[\\/]/).pop()!);
    const wrong = names.find((n) => /fabric|quilt/i.test(n) && i && (i.loader === 'Forge' || i.loader === 'NeoForge'));
    if (wrong) return { ok: false, added: [], message: `${wrong} — мод для Fabric, а «${i!.name}» на ${i!.loader}. Файл не добавлен: в этой сборке он не запустится.` };
    for (const n of names) {
      const base = n.replace(/\.(jar|zip)$/i, '');
      items.push({ id: base, modId: base.replace(/[-_].*$/, '').toLowerCase(), kind, name: base, file: n, enabled: true, requires: [], conflicts: [] });
    }
    return { ok: true, added: names, message: names.length > 1 ? `Добавлено файлов: ${names.length}` : `${names[0]} добавлен` };
  },
  mod_search: async ({ query }) => {
    await wait(300);
    const q = query.toLowerCase().trim();
    return MODS.filter((x) => !q || x.name.toLowerCase().includes(q) || x.summary.toLowerCase().includes(q));
  },
  instance_install_mod: async ({ slug, source }) => {
    await wait(700);
    const i = library.find((x) => x.slug === slug);
    const hit = MODS.find((x) => x.source.projectId === source.projectId);
    const none = { added: [] as string[], skipped: [] as string[], missing: [] as string[], wrongLoader: [] as string[], conflicts: [] as string[] };
    if (!hit || !i) return { ...none, ok: false, message: 'Мод не найден' };
    if (!hit.loaders.includes(i.loader))
      return { ...none, ok: false, wrongLoader: [hit.name], message: `${hit.name} есть только для ${hit.loaders.join(' и ')}, а «${i.name}» на ${i.loader}. Ничего не поставлено.${hit.id === 'sodium' ? ' Для Forge и NeoForge то же самое делает Embeddium.' : ''}` };
    const items = contentFor(slug);
    if (items.some((x) => x.modId === hit.id)) return { ...none, ok: true, skipped: [hit.name], message: `${hit.name} уже стоит` };
    const added = [hit.name, ...(hit.deps ?? [])];
    for (const n of added) {
      const id = n.toLowerCase().replace(/\W+/g, '-');
      items.push({ id, modId: n === hit.name ? hit.id : id, kind: 'mod', name: n, file: id + '.jar', enabled: true, requires: [], conflicts: [] });
    }
    return { ...none, ok: true, added, message: hit.deps ? `Поставлено вместе с зависимостями: ${hit.deps.join(', ')}` : `${hit.name} поставлен` };
  },
  instance_snapshots: ({ slug }) => snapsFor(slug),
  instance_snapshot_create: async ({ slug, label }) => {
    await wait(700);
    const s: T.Snapshot = { id: 's' + Date.now(), label: label || 'Снимок', kind: 'manual', createdAt: Date.now(), sizeMb: 600 };
    snapsFor(slug).unshift(s);
    return s;
  },
  instance_snapshot_restore: async () => {
    await wait(900);
  },
  instance_snapshot_delete: ({ slug, id }) => {
    const list = snapsFor(slug);
    const k = list.findIndex((s) => s.id === id);
    if (k >= 0) list.splice(k, 1);
  },
  instance_duplicate: async ({ slug }) => {
    await wait(600);
    return { name: `${library.find((x) => x.slug === slug)?.name ?? 'Сборка'} (копия)` };
  },
  link_pack_get: ({ slug }) => mockLink.get(slug) ?? 'inherit',
  link_pack_set: ({ slug, on }) => {
    mockLink.set(slug, on ? 'on' : 'off');
    // как ядро: library_save_settings шлёт vorda:library-changed — новый список сборок
    emit('library-changed', library.map((i) => ({ ...i })));
  },
  instance_settings: ({ slug }) => {
    const i = library.find((x) => x.slug === slug);
    return instSettings.get(slug) ?? { memoryMb: i?.memoryMb ?? null, javaPath: null, jvmArgs: '', autoTune: true, lowPc: false, link: true, effect: i?.effect ?? 'none', fullscreen: 'default', gameWidth: 0, gameHeight: 0 };
  },
  instance_settings_save: ({ slug, settings }) => {
    instSettings.set(slug, settings);
    const i = library.find((x) => x.slug === slug);
    if (i) {
      i.effect = settings.effect;
      i.memoryMb = settings.memoryMb;
      saveLib();
    }
    return settings;
  },
  instance_repair: async ({ slug }) => {
    await wait(1600);
    const i = library.find((x) => x.slug === slug);
    if (i) {
      i.state = 'ready';
      i.error = null;
      saveLib();
    }
  },
  instance_update: async ({ slug }) => {
    const i = library.find((x) => x.slug === slug);
    if (i) {
      i.state = 'installing';
      i.progress = 0;
      saveLib();
      runInstall(slug, i.name);
    }
  },
  instance_russify: async () => {
    await wait(1200);
  },
  instance_share: async ({ slug }) => {
    await wait(400);
    const i = library.find((x) => x.slug === slug);
    if (i?.packId) return { url: `https://playvorda.ru/discover/${i.packId}`, manual: [] };
    // своя сборка: рецепт уходит на сайт, моды файлом — отдельно
    const manual = contentFor(slug).filter((c) => c.kind === 'mod' && !MODS.some((m) => m.id === c.modId)).slice(0, 3).map((c) => c.name);
    return { url: 'https://playvorda.ru/p/Ab3dEf6hIj9kLm2nOp5qRs', manual };
  },
  deep_link_pending: () => null,
  referral_pending: () => null,
  link_direct_status: () => ({ guest: null, host: [] }),
  // Первый раз — как будто один клик не сработал (запасной шаг «Esc → Открыть для сети»), дальше — открыто
  // Nexus в сборке нет → друзья без лицензии не зайдут, пока не нажмёшь «Добавить VORDA Nexus»
  link_guests: () => ({ guests: nexusOn ? 'any' : 'licensed', nexusOffer: !nexusOn, slug: game.state === 'running' ? game.slug : null }),
  // FPS-бустер: у Immortal уже есть замер «было / стало», у остальных — после первой игры
  boost_status: ({ slug }) => boostStatus(slug),
  boost_set: ({ slug, on }) => {
    if (!slug) {
      save('prefs', { ...load<Partial<T.Preferences>>('prefs', {}), boost: !!on });
      return { global: !!on };
    }
    boostPack.set(slug, on === true ? 'on' : on === false ? 'off' : 'inherit');
    if (on !== false) boostOff.delete(slug);
    return boostStatus(slug);
  },
  boost_report: ({ slug }) => boostStatus(slug).report,
  boost_undo: ({ slug }) => {
    const restored = boostStatus(slug).changes?.length ? ['Моды бустера больше не подключаются: Embeddium, FerriteCore, ModernFix.', 'Дальность прорисовки: 16 чанков → 24 чанка'] : ['Бустер ничего не менял — сборка и так как у автора.'];
    boostPack.set(slug, 'off');
    boostBench.delete(slug);
    return { status: boostStatus(slug), restored };
  },
  boost_bench: ({ slug, world }) => {
    const w = world ?? 'Новый мир';
    boostBench.set(slug, { phase: 'before', world: w, seconds: 40 });
    return { id: 'b1', world: w, phase: 'before' as const };
  },
  boost_bench_cancel: ({ slug }) => void boostBench.delete(slug),
  // Пульс в моке: сборка с VITE_VORDA_PULSE=1 и localStorage['vorda.mock.labs'] = '{"pulse":true}'
  labs_get: () => ({ pulse: !!load<{ pulse?: boolean }>('labs', {}).pulse }),
  // Пульс — только во внутренней сборке (VITE_VORDA_PULSE=1): условие здесь, чтобы Rollup выкинул pulse-mock целиком (аудит R2-2)
  ...(import.meta.env.VITE_VORDA_PULSE === '1' ? pulseMock({ wait, boost: (slug) => boostPack.set(slug, 'on') }).handlers : ({} as PulseMockHandlers)),
  // Опознание сборки: из каталога — id каталога, своя — local-<slug>
  pack_ref: ({ slug }) => {
    const i = library.find((x) => x.slug === slug);
    return i ? { catalogId: i.packId ?? `local-${slug}`, releaseId: i.packId ? '1.0' : 'local', name: i.name, minecraft: i.version, loader: i.loader === 'Vanilla' ? 'vanilla' : `${i.loader.toLowerCase()}-${i.loaderVersion ?? '0'}` } : null;
  },
  pack_identity: ({ slug }) => {
    const i = library.find((x) => x.slug === slug);
    if (!i) return null;
    const loader = i.loader === 'Vanilla' ? 'vanilla' : `${i.loader.toLowerCase()}-${i.loaderVersion ?? '0'}`;
    return { catalogId: i.packId ?? `local-${slug}`, releaseId: i.packId ? '1.0' : 'local', name: i.name, minecraft: i.version, loader };
  },
  // OptiFine (03.12): как ядро — Forge мод, Vanilla отдельно, Fabric через OptiFabric до 1.20.4, NeoForge/Quilt — нельзя
  optifine_versions: async ({ minecraft }) => {
    await wait(250);
    return mockOptiFine(minecraft);
  },
  optifine_info: async ({ slug }) => {
    await wait(200);
    return mockOptiFineInfo(slug);
  },
  optifine_set: async ({ slug, on, disableConflicts }) => {
    await wait(on ? 1200 : 300);
    const info = mockOptiFineInfo(slug);
    if (info.mode === 'unsupported') throw new Error(info.reason);
    if (on && !info.available) throw new Error(info.reason || 'Для этой версии OptiFine нет.');
    if (on && info.conflicts.length && !disableConflicts) return { ...info, reason: `С OptiFine не уживаются: ${info.conflicts.map((c) => c.name).join(', ')}. Выключим их и включим OptiFine — или оставь как есть.` };
    const all = load<Record<string, string>>('optifineOn', {});
    if (on) all[slug] = info.available!.id;
    else delete all[slug];
    save('optifineOn', all);
    return mockOptiFineInfo(slug);
  },
  // Выбор Nexus по сборкам (BRIDGE 1.14): Vanilla — не подходит; первый запуск — спросить
  nexus_choice: ({ slug, mode }) => {
    const all = load<Record<string, T.NexusMode>>('nexusChoice', {});
    if (mode) save('nexusChoice', { ...all, [slug]: mode });
    const m = mode ?? all[slug] ?? 'ask';
    const fits = library.find((i) => i.slug === slug)?.loader !== 'Vanilla';
    return { mode: m, fits, installed: fits && m !== 'off', ask: fits && m === 'ask' };
  },
  nexus_enable: async () => {
    await wait(900);
    nexusOn = true;
    const running = game.state === 'running';
    return { ok: true, installed: true, restart: running, message: running ? 'VORDA Nexus добавлен — перезапусти игру.' : 'VORDA Nexus добавлен.' };
  },
  presence_set: () => undefined,
  world_open_friends: async () => {
    await wait(700);
    if (game.state !== 'running') return { ok: false, error: 'Сначала зайди в одиночный мир.', retry: false, askLink: false };
    if (!worldOpenTried) {
      worldOpenTried = true;
      return { ok: false, error: 'Открой мир для сети в игре.', retry: true, askLink: false };
    }
    return { ok: true, address: 'playvorda.ru:25612' };
  },
  // Ответ сайта в его настоящем виде (custom / recipe лаунчера 1.x / catalog) — через тот же разбор, что у моста Tauri.
  // Коды для превью (links.share = '<код>'): любой — своя сборка, recipe1x… — ссылка лаунчера 1.x, cf-<id> — CurseForge, old — битая.
  shared_pack_get: async ({ code }) => {
    await wait(500);
    const cat = catalogRef(code);
    if (cat) return { code, name: 'All the Mods 9', minecraft: '', loader: null, catalogId: null, catalog: cat, items: [], manual: 0 };
    if (code === 'old') throw new Error('Ссылка больше не работает — попроси новую у друга.');
    const forge = MODS.filter((m) => m.loaders.includes('Forge'));
    // id проектов Modrinth — 8 знаков [A-Za-z0-9], как настоящие (слаги мока разбор честно отбросил бы)
    const pid = (m: { id: string }) => (m.id.replace(/[^a-z0-9]/gi, '') + 'Vorda123').slice(0, 8);
    const site = code.startsWith('recipe1x')
      ? { kind: 'recipe', name: 'Сборка друга из старого лаунчера', recipe: { name: 'Сборка друга из старого лаунчера', minecraft: '1.20.1', loader: 'forge-47.4.0', files: [...forge.map((m) => ({ path: `mods/${m.name}.jar`, sha1: 'a'.repeat(40), projectId: pid(m) })), { path: 'mods/secret.jar', sha1: 'b'.repeat(40) }] } }
      : { kind: 'custom', name: 'Сборка друга: Create + магия', minecraft: '1.20.1', loader: 'forge', items: forge.map((m) => ({ name: m.name, kind: 'mod', projectId: pid(m) })) };
    const p = parseSharedPack(code, site);
    if (!p) throw new Error('Ссылка больше не работает — попроси новую у друга.');
    return p;
  },
  shared_pack_install: async ({ code }) => {
    const p = await h.shared_pack_get({ code });
    const slug = 'share-' + code.slice(0, 6).toLowerCase();
    const loader = p.loader ?? 'Forge';
    const version = p.minecraft || '1.20.1';
    library = [inst(slug, { packId: null, name: p.name, phrase: 'Сборка от друга', loader, version, loaderVersion: defaultLoaderVersion(loader, version), modCount: p.items.length || null, cover: null, effect: 'sparks', state: 'installing', progress: 0 }), ...library.filter((x) => x.slug !== slug)];
    saveLib();
    const jobId = 'inst-' + slug;
    runInstall(slug, p.name, jobId);
    return { slug: p.catalog ? null : slug, jobId, via: 'install' as const };
  },
  instance_open_folder: () => undefined,
  instance_delete: ({ slug }) => {
    library = library.filter((i) => i.slug !== slug);
    saveLib();
  },
  minecraft_versions: () => ['26.3', '26.2', '26.1', '1.21.11', '1.21.4', '1.21.1', '1.20.4', '1.20.1', '1.19.2', '1.18.2', '1.16.5', '1.12.2', '1.7.10'],
  loader_version_list: async ({ minecraft, loader }) => {
    await wait(350);
    return loaderList(minecraft, loader);
  },
  instance_set_loader: async ({ slug, loaderVersion, unlink }) => {
    await wait(600);
    const i = library.find((x) => x.slug === slug);
    if (!i) return { ok: false, message: 'Сборка не найдена', verdict: null };
    if (i.packId && !unlink) return { ok: false, message: 'Сборка из каталога: сначала отвяжи её от каталога', verdict: null };
    const { verdictFromCore } = await import('../logic/verdict');
    // Как в ядре: Create 0.5.1 требует Forge 47.3+, на бете — предупреждение
    const old = /^47\.(1|2)\./.test(loaderVersion) && i.loader === 'Forge' && contentFor(slug).some((c) => c.modId === 'create' && c.enabled);
    const beta = /beta|alpha|rc/i.test(loaderVersion);
    const verdict = verdictFromCore({
      issues: old
        ? [{ severity: 'fatal', kind: 'loader-version', mods: ['Create'], detail: `Create 0.5.1 требует Forge 47.3 или новее, а выбрана ${loaderVersion}. Выбери 47.3.0 (рекомендуемая) или новее.` }]
        : beta
          ? [{ severity: 'warning', kind: 'loader-version', mods: [], detail: `${loaderVersion} — бета: часть модов может работать нестабильно.` }]
          : [],
    });
    if (verdict.level === 'fatal') return { ok: false, message: `Версию не сменили: с ${i.loader} ${loaderVersion} сборка не запустится`, verdict };
    i.loaderVersion = loaderVersion;
    if (unlink) i.packId = null;
    saveLib();
    return { ok: true, message: `Теперь ${i.loader} ${loaderVersion}${unlink ? ' — сборка отвязана от каталога' : ''}`, verdict };
  },
  instance_memory_plan: async ({ slug }) => {
    const i = library.find((x) => x.slug === slug);
    const st = instSettings.get(slug);
    return memPlan(i?.modCount ?? null, SYSTEM.ramMb, st?.memoryMb ?? i?.memoryMb ?? null, i?.loader ?? null, i?.version ?? null);
  },
  memory_preview: async ({ modCount, catalogId }) => {
    const feat = catalogId ? FEATURED[catalogId] : null;
    return memPlan(modCount, SYSTEM.ramMb, null, null, null, feat?.minRamMb ? { needMb: feat.minRamMb, minMb: null } : null);
  },
  // версия — как в Cargo.toml; канал в моке «не опубликован» (mock.test.ts)
  app_check_update: () => ({ current: '2.0.1', latest: null, url: null, configured: false }),
  app_update_restart: () => undefined,
  app_update_result: () => null,
    storage_move: async ({ drive }) => {
    await wait(1500);
    return { ok: true, root: drive + 'VORDA', message: 'Сборки перенесены, файлы проверены' };
  },
  instance_create_vanilla: ({ version, loader, loaderVersion }) => {
    const slug = `${loader.toLowerCase()}-${version}-${Date.now() % 1000}`;
    const i = inst(slug, { packId: null, name: `${loader === 'Vanilla' ? 'Minecraft' : loader} ${version}`, phrase: loader === 'Vanilla' ? 'Чистая игра без модов' : 'Своя сборка — моды добавишь в «Содержимом»', loader, version, loaderVersion, cover: null, effect: 'none', modCount: 0 });
    library = [i, ...library];
    saveLib();
    return i;
  },
  instance_add_server: ({ address, version, loader, loaderVersion }) => {
    const i = inst('srv-' + address.replace(/\W/g, ''), { packId: null, name: address, phrase: `Сервер · ${loader === 'Vanilla' ? 'без модов' : loader + ' ' + (loaderVersion ?? '')}`.trim(), cover: null, effect: 'none', version, loader, loaderVersion, modCount: 0 });
    library = [i, ...library];
    saveLib();
    return i;
  },
  instance_import: ({ path }) => {
    const name = path.split(/[\\/]/).pop()!.replace(/\.(mrpack|zip)$/i, '');
    const i = inst('imp-' + name.toLowerCase().replace(/\W/g, ''), { packId: null, name, phrase: 'Импортировано из файла', cover: null, effect: 'none' });
    library = [i, ...library];
    saveLib();
    return i;
  },

  install_pack: async ({ id }) => {
    const p = await pack(id);
    if (!p) throw new Error('not found');
    if (!library.some((i) => i.slug === id)) {
      library = [inst(id, { name: p.name, loader: p.loader, version: p.version, modCount: p.modCount, cover: p.cover, effect: p.effect, phrase: p.phrase, state: 'installing', progress: 0 }), ...library];
      saveLib();
    }
    runInstall(id, p.name);
  },
  install_cancel: ({ id }) => {
    clearInterval(installTimers.get(id));
    installTimers.delete(id);
    installs.delete(id);
    const li = library.find((i) => i.slug === id);
    if (li && li.state === 'installing') {
      library = library.filter((i) => i.slug !== id);
      saveLib();
    }
    emit('install-progress', { id, name: '', progress: 0, speedKbs: null, stage: 'Отменено', paused: false, done: true, error: 'cancelled', note: null });
  },
  install_pause: ({ id, paused }) => {
    const p = installs.get(id);
    if (p) {
      p.paused = paused;
      emit('install-progress', { ...p });
    }
  },
  installs: () => [...installs.values()].filter((p) => !p.done),

  launch: async ({ slug, force }) => {
    const i = library.find((x) => x.slug === slug);
    if (!i && !WORLDS.some((w) => w.id === slug)) throw new Error('not found');
    const id = (launchId = 'L' + Date.now().toString(36));
    // запуск идёт в фоне, как в ядре: команда сразу отдаёт launchId
    void runLaunch(slug, i, !!force, id);
  },
  game_state: () => game,
  /* старое тело launch — ниже, в runLaunch */
  game_stop: () => {
    if (game.state === 'running') {
      const i = library.find((x) => x.slug === (game as { slug: string }).slug);
      if (i) {
        i.playMinutes += Math.max(1, Math.round((Date.now() - (game as { startedAt: number }).startedAt) / 60000));
        i.state = 'ready';
        saveLib();
      }
    }
    const was = game.state === 'running' ? game.slug : null;
    setGame({ state: 'idle' });
    // Пульс (мок): после игры в Immortal — «тормозил Create»
    if (import.meta.env.VITE_VORDA_PULSE === '1' && was) {
      const e = pulseMockAfterGame(was);
      if (e) setTimeout(() => emit('pulse', e), 600);
    }
  },

  worlds_list: async () => {
    await wait(120);
    return WORLDS;
  },

  friends_list: () => ALL_FRIENDS,
  friend_requests: () => [
    { id: 'r1', nick: 'Pixel_Masha', avatar: 'fox', incoming: true, sentAt: Date.now() - 2 * H },
    { id: 'r2', nick: 'DimaBuilds', avatar: 'knight', incoming: false, sentAt: Date.now() - D },
  ],
  friend_request_answer: () => ({ ok: true }),
  friend_add: async ({ nick }) => {
    await wait(400);
    return nick.length < 3 ? { ok: false, code: 'nick_invalid', message: 'Ник: 3–16 латинских букв, цифр или _.' } : { ok: true, accepted: nick.toLowerCase() === 'pixel_masha' };
  },
  friend_search: async ({ q }) => {
    await wait(150);
    const all = ['Pixel_Masha', 'PixelArt_77', 'DimaBuilds', 'Diamond_Kid', 'Steve_2026'];
    return all.filter((n) => n.toLowerCase().startsWith(q.toLowerCase())).map((n, i) => ({ id: 'h' + i, nick: n, avatar: 'traveler', avatarUrl: null, byMinecraft: false, friendship: n === 'DimaBuilds' ? 'pending' : null, requestedByMe: n === 'DimaBuilds' }));
  },
  friend_invite: () => undefined,
  friend_join: async ({ friendId }) => {
    await wait(300);
    const f = FRIENDS.find((x) => x.id === friendId);
    if (!f?.joinable || !f.packId) throw new Error('Друг уже закрыл мир.');
    // 03.12 (B4): Minecraft уже идёт — та же сборка: мод VORDA Link заходит без перезапуска; другая — закрыть и позвать снова
    if (game.state === 'running' || game.state === 'preparing') {
      if (game.state === 'running' && game.slug === f.packId) return { slug: f.packId, live: true };
      throw Object.assign(new Error('Чтобы зайти к другу, Minecraft нужно перезапустить.'), { code: 'game_running' });
    }
    // как ядро: гостевой тикет VORDA Link (linkHost = id друга) → запуск той же сборки с входом на сервер
    if (library.some((i) => i.slug === f.packId)) void h.launch({ slug: f.packId, world: null });
    return { slug: f.packId };
  },
  friend_report: () => undefined,
  friend_remove: () => undefined,
  friend_block: () => undefined,
  invite_answer: () => undefined,
  invite_fail: () => undefined,
  invites_outgoing: () => [],
  world_guests: () => [],
  // 01.12: своё пати, опубликованное в «Поиске пати» (lobby_create), — первым в списке, как у сайта (свежие сверху)
  party_lobbies: () => (myLobby ? [{ id: myLobby.id, title: myLobby.title, packId: myLobby.pack.projectId, packName: myLobby.pack.name, host: { id: myLobby.ownerId, nick: myLobby.members[0]?.nick ?? 'Tester', avatar: 'traveler' }, slots: myLobby.size, members: myLobby.members.length, lang: 'ru', voice: myLobby.voice, note: myLobby.note } as T.Lobby, ...LOBBIES] : LOBBIES),
  party_join: ({ id }) => { mockLobby = id; },
  invite_pack_install: () => ({ jobId: 'mock-job', slug: null }),
  party_lobby_mine: () => mockLobby ?? myLobby?.id ?? null,
  party_lobby_get: ({ id }) => (myLobby?.id === id ? { ...clone(myLobby), messages: mockMsgs.slice() } : mockRoom(id)),
  party_lobby_say: ({ id, text }) => { mockMsgs.push({ id: String(Date.now()), userId: "me", nick: "Tester", text, at: new Date().toISOString() }); return mockRoom(id); },
  party_lobby_leave: () => { mockLobby = null; },

  profile_get: () => ({
    account: account ?? mkAccount('guest@playvorda.ru', 'Guest'),
    streakDays: 4,
    streakBest: 11,
    wordBalance: 240,
    achievements: [
      { id: 'a1', title: 'Первый запуск', text: 'Запусти любую сборку', done: true, progress: null },
      { id: 'a2', title: 'Вместе веселее', text: 'Сыграй с другом через VORDA Link', done: true, progress: null },
      { id: 'a3', title: 'Коллекционер', text: 'Установи 5 сборок', done: false, progress: 0.8 },
      { id: 'a4', title: 'Костёр не гаснет', text: 'Играй 7 дней подряд', done: false, progress: 4 / 7 },
      { id: 'a5', title: 'Механик', text: 'Сыграй 10 часов в технической сборке', done: false, progress: 0.3 },
    ],
  }),
  profile_set_avatar: async ({ avatar }) => {
    if (account) {
      account = { ...account, avatar };
      save('account', account);
    }
    return h.profile_get(undefined as never) as T.Profile;
  },
  quests_week: () => [
    { id: 'q1', title: 'Сыграй 3 часа в любой сборке', progress: 2, goal: 3, reward: 30, claimed: false },
    { id: 'q2', title: 'Позови друга в мир', progress: 0, goal: 1, reward: 20, claimed: false },
    { id: 'q3', title: 'Установи новую сборку', progress: 1, goal: 1, reward: 15, claimed: false },
  ],
  cosmetics: () => [
    { id: 'skin-arcanist', slot: 'skin', name: 'Арканист', price: 0, owned: true, preview: '/skins/arcanist.png' },
    { id: 'skin-explorer', slot: 'skin', name: 'Исследователь', price: 0, owned: true, preview: '/skins/explorer.png' },
    { id: 'skin-sakura', slot: 'skin', name: 'Сакура', price: 90, owned: false, preview: '/skins/sakura.png' },
    { id: 'cape-aurora', slot: 'cape', name: 'Плащ «Сияние»', price: 120, owned: false, preview: '/skins/cape-aurora.png' },
    { id: 'cape-sakura', slot: 'cape', name: 'Плащ «Сакура»', price: 0, owned: true, preview: '/skins/cape-sakura.png' },
    { id: 'wings-ember', slot: 'wings', name: 'Крылья «Угли»', price: 250, owned: false, preview: null },
    { id: 'aura-frost', slot: 'aura', name: 'Аура «Иней»', price: 80, owned: false, preview: null },
    { id: 'emote-wave', slot: 'emote', name: 'Помахать', price: 0, owned: true, preview: null },
  ],
  cosmetics_equip: () => undefined,

  ai_ask: async ({ message, slug }) => {
    await wait(700 + Math.random() * 500);
    return aiReply(message, slug);
  },
  // Превью: «находки VORDA AI» — настоящие проекты Modrinth под выбранные жанры (лаунчер всё равно проверит их планом).
  ai_full_pack: async ({ request }) => {
    await wait(1500);
    const play: string[] = (() => {
      try {
        return JSON.parse(/<pick>([\s\S]*?)<\/pick>/.exec(request)?.[1] ?? '{}').play ?? [];
      } catch {
        return [];
      }
    })();
    const picks: Record<string, [string, string, string][]> = {
      tech: [['Create: Ultimate Factory', 'create-ultimate-factory', 'Заводы Create с рецептами под автоматизацию'], ['Create: Dreams & Desires', 'create-dreams-and-desires', 'Новые машины и инструменты в стиле Create']],
      magic: [['Malum', 'malum', 'Тёмная магия душ — необычнее привычных'], ['Runes', 'runes', 'Руны усиливают заклинания']],
      adventure: [['Spelunkery', 'spelunkery', 'Пещеры интереснее: инструменты шахтёра и руды'], ['Explorify', 'explorify', 'Небольшие руины и лагеря по всему миру']],
      survival: [['Hardcore Revival', 'hardcore-revival', 'Друг успеет поднять тебя до смерти'], ['Enhanced Celestials', 'enhanced-celestials', 'Кровавая луна и урожайная луна']],
      horror: [['From The Fog', 'from-the-fog', 'Херобрин следит из тумана'], ['Enderman Overhaul', 'enderman-overhaul', 'Эндермены по биомам — страшнее']],
      building: [['Macaw\'s Lights and Lamps', 'macaws-lights-and-lamps', 'Фонари и люстры для интерьеров'], ['Rechiseled', 'rechiseled', 'Резные варианты блоков']],
      rpg: [['Jewelry (RPG Series)', 'jewelry', 'Кольца и амулеты с бонусами классов'], ['Mythic Upgrades', 'mythic-upgrades', 'Улучшения брони кристаллами']],
      space: [['Create: Northstar - Redux', 'northstar-redux', 'Ракеты на механизмах Create']],
      cozy: [['Chef\'s Delight - Farmer\'s Delight Villagers', 'chefs-delight', 'Повара в деревнях'], ['[Let\'s Do] Meadow', 'lets-do-meadow', 'Альпийские луга, сыроварня']],
    };
    return { mods: play.flatMap((g) => picks[g] ?? []).map(([name, slug, why]) => ({ name, slug, why })) };
  },
  ai_apply: async ({ action }) => {
    await wait(500);
    const token = 'u' + Date.now();
    const p = action.payload as { slug?: string; mb?: number; mod?: string };
    if (action.kind === 'set_memory' && p.slug) {
      const i = library.find((x) => x.slug === p.slug);
      const before = i?.memoryMb ?? null;
      if (i) i.memoryMb = p.mb ?? null;
      saveLib();
      undo.set(token, () => {
        if (i) i.memoryMb = before;
        saveLib();
      });
      return { ok: true, message: `Готово: ${(p.mb ?? 0) / 1024} ГБ для «${i?.name}».`, undoToken: token };
    }
    if (action.kind === 'disable_mod' && p.slug && p.mod) {
      const it = contentFor(p.slug).find((x) => x.id === p.mod);
      if (it) it.enabled = false;
      undo.set(token, () => {
        if (it) it.enabled = true;
      });
      return { ok: true, message: `Мод ${it?.name ?? p.mod} выключен.`, undoToken: token };
    }
    if (action.kind === 'repair') {
      await wait(1200);
      return { ok: true, message: 'Проверено 261 файл, докачано 2. Сборка в порядке.', undoToken: null };
    }
    return { ok: true, message: 'Готово.', undoToken: null };
  },
  ai_undo: ({ token }) => {
    undo.get(token)?.();
    undo.delete(token);
    return { ok: true, message: 'Вернул как было.', undoToken: null };
  },
  crash_last: () => ({
    slug: 'immortal',
    packName: 'Immortal',
    title: 'Два мода меняют одно и то же',
    at: Date.now() - 26 * H,
    summary: 'Игра закрылась через 40 секунд после загрузки мира',
    cause: 'OptiFine и Embeddium оба меняют рендер чанков. С включёнными обоими Minecraft падает с ошибкой «Mixin apply failed».',
    fixes: [
      { id: 'fx1', kind: 'disable_mod', title: 'Выключить мод OptiFine', detail: 'Embeddium уже даёт тот же прирост FPS', undoable: true, payload: { slug: 'immortal', mod: 'optifine' } },
      { id: 'fx2', kind: 'open_folder', title: 'Открыть папку логов', detail: 'crash-reports и latest.log', undoable: false, payload: { slug: 'immortal', folder: 'logs' } },
    ],
  }),
  crash_report_send: async () => ({ id: 'mock-crash', queued: true }),
  support_ticket: async () => {
    await wait(800);
    return { id: 'T-' + (1000 + Math.floor(Math.random() * 9000)) };
  },

  notifications_list: () => [
    { id: 'n1', kind: 'update', title: 'Вышло обновление All of Aeronautics', text: 'Версия 1.4.2: исправлены вылеты при посадке корабля.', at: Date.now() - 3 * H, read: false, action: { label: 'Обновить', route: 'instance:aeronautics' } },
    { id: 'n2', kind: 'friend', title: 'Pixel_Masha хочет в друзья', text: 'Заявка ждёт ответа.', at: Date.now() - 2 * H, read: false, action: { label: 'Ответить', route: 'friends:requests' } },
    { id: 'n3', kind: 'quest', title: 'Задание почти выполнено', text: 'Сыграй ещё 1 час — получишь 3 ворда.', at: Date.now() - D, read: true },
  ],
  notifications_read: () => undefined,

  window_action: () => undefined,
  window_fullscreen: async ({ on }) => {
    if (on) await document.documentElement.requestFullscreen?.().catch(() => {});
    else if (document.fullscreenElement) await document.exitFullscreen().catch(() => {});
    return !!document.fullscreenElement;
  },

  /* ---------- Волна 3: «Исправить с VORDA AI» ---------- */
  ai_fix_plan: async ({ slug }) => {
    await wait(1400);
    const r = contentReport(slug);
    const steps: T.FixStep[] = [];
    for (const m of r.missing) steps.push({ id: 'add-' + m.modId, title: `Поставить мод ${m.modId}`, why: `Его требует ${m.requiredBy.join(', ')}` });
    for (const c of r.conflicts) steps.push({ id: 'off-' + c.b, title: `Выключить ${c.b}`, why: `Конфликтует с ${c.a}: оба меняют одно и то же` });
    if (!steps.length) {
      steps.push({ id: 'repair', title: 'Проверить и докачать файлы сборки', why: 'Чаще всего вылет без явной причины — повреждённый файл' });
      steps.push({ id: 'mem', title: 'Выставить память по плану ядра', why: 'Сейчас памяти меньше, чем нужно этой сборке' });
    }
    const plan: T.FixPlan = {
      planId: 'P' + Date.now().toString(36),
      outcome: 'fixable',
      title: r.missing.length || r.conflicts.length ? 'Нашёл, что мешает запуску' : 'Явной поломки нет — подстрахуем',
      explain: r.missing.length || r.conflicts.length ? 'Набор модов не сходится. Поправлю по шагам, перед этим сделаю снимок — всё можно откатить одной кнопкой.' : 'Проверю файлы и настройки памяти. Ничего не удаляю — только докачиваю и правлю настройки.',
      steps,
      manual: [],
    };
    fixPlans.set(plan.planId, { slug, plan });
    return plan;
  },
  ai_fix_apply: async ({ slug, planId }) => {
    const p = fixPlans.get(planId);
    if (!p) throw new Error('План устарел — построй его заново.');
    const before = JSON.stringify(content.get(slug) ?? null);
    // __vorda.fixFail() — первый шаг «не найдёт версию», как replace_mod_version у ядра: ok:false + запасной вариант сайта
    const failId = failNextFix ? p.plan.steps[0]?.id : undefined;
    failNextFix = false;
    for (const st of p.plan.steps) {
      emit('fix-progress', { planId, stepId: st.id, state: 'running' });
      await wait(900);
      if (st.id === failId) {
        emit('fix-progress', { planId, stepId: st.id, state: 'failed' });
        continue;
      }
      if (st.id.startsWith('add-')) addMockMod(slug, st.id.slice(4));
      if (st.id.startsWith('off-')) disableMockMod(slug, st.id.slice(4));
      emit('fix-progress', { planId, stepId: st.id, state: 'done' });
    }
    const undoId = 'U' + planId;
    fixUndo.set(undoId, () => restoreContent(slug, before));
    await wait(700);
    const { verdictFromReport } = await import('../logic/verdict');
    const verdict = verdictFromReport(contentReport(slug), contentFor(slug));
    if (failId)
      return {
        ok: false,
        undoId,
        verdict,
        message: 'Один шаг не удался — остальное применено.',
        failed: [{ stepId: failId, message: 'Подходящей версии под Forge 1.20.1 нет: новый файл объявляет другой modId, старый оставлен.', fallback: { title: 'Выключить мод emi-addon', why: 'Версии под этот загрузчик нет — выключаем мод.' } }],
      };
    return { ok: verdict.level !== 'fatal', undoId, verdict, message: verdict.level === 'fatal' ? 'Часть проблем осталась' : 'Всё исправлено — можно играть' };
  },
  ai_fix_fallback: async ({ planId, stepIds }) => {
    for (const id of stepIds) {
      emit('fix-progress', { planId, stepId: id, state: 'running' });
      await wait(600);
      emit('fix-progress', { planId, stepId: id, state: 'done' });
    }
    return { ok: true, undoId: 'U' + planId, verdict: null, message: 'Запасной вариант применён — можно играть', failed: [] };
  },
  ai_fix_undo: async ({ undoId }) => {
    await wait(600);
    fixUndo.get(undoId)?.();
    fixUndo.delete(undoId);
    return { ok: true, message: 'Вернул сборку как было до исправления.' };
  },

  /* ---------- Волна 3: оптимизация ---------- */
  pack_optimize_state: ({ slug }) => optState.get(slug) ?? { applied: null, at: null, report: null },
  pack_optimize: async ({ slug, level, disableHeavy }) => {
    // Как ядро: снимок → моды производительности → настройки игры → проверка; прогресс шагами
    const i = library.find((x) => x.slug === slug);
    const fabric = i?.loader === 'Fabric' || i?.loader === 'Quilt';
    const stepsList = ['Снимок сборки', 'Моды производительности', 'Настройки игры', 'Проверка совместимости'];
    for (const [k, step] of stepsList.entries()) {
      emit('pack-job', { slug, kind: 'optimize', step, done: k, total: stepsList.length, finished: false });
      await wait(650);
    }
    emit('pack-job', { slug, kind: 'optimize', step: null, done: stepsList.length, total: stepsList.length, finished: true });
    const added = ['FerriteCore', 'ModernFix'];
    if (level !== 'light') added.push('Entity Culling', ...(fabric ? ['Lithium'] : []));
    const skipped = level !== 'light' ? [(fabric ? 'Sodium' : 'Embeddium') + ' — в сборке уже есть Embeddium'] : [];
    const options: Record<string, string> = level === 'light' ? {} : level === 'balanced' ? { renderDistance: '12', simulationDistance: '8', particles: '1', entityDistanceScaling: '0.75' } : { renderDistance: '8', simulationDistance: '6', particles: '2', entityDistanceScaling: '0.75' };
    const disabled = level === 'max' && disableHeavy ? ['Distant Horizons — очень тяжёлый для видеокарты'] : [];
    const { verdictFromReport } = await import('../logic/verdict');
    const report: T.OptimizeReport = { level, added, skipped, disabled, options, configs: [], jvm: '-XX:+UseG1GC', verdict: verdictFromReport(contentReport(slug), contentFor(slug)), message: 'Сборка оптимизирована. Вернуть как было — одной кнопкой.' };
    optState.set(slug, { applied: level, at: Date.now(), report });
    return report;
  },
  pack_optimize_undo: async ({ slug }) => {
    await wait(700);
    optState.delete(slug);
    return { ok: true, message: 'Вернул сборку как было до оптимизации.' };
  },

  /* ---------- Волна 3: пати ---------- */
  party_current: () => (party ? clone(party) : null),
  party_create: ({ target }) => {
    const me = account!;
    party = { id: 'party' + Date.now().toString(36), target: clone(target), members: [{ id: me.id, nick: me.nick, avatar: me.avatar, state: 'host' }], state: 'gathering' };
    return clone(party);
  },
  party_invite: ({ partyId, friendIds }) => {
    if (!party || party.id !== partyId) throw new Error('Пати уже распущено.');
    for (const id of friendIds) {
      const f = FRIENDS.find((x) => x.id === id);
      if (!f || party.members.some((m) => m.id === id)) continue;
      // как ядро (party.rs): приглашения уходят только после «Запустить», когда мир открыт
      party.members.push({ id: f.id, nick: f.nick, avatar: f.avatar, state: 'invited' });
    }
    return clone(party);
  },
  party_add_members: ({ partyId, members }) => {
    if (!party || party.id !== partyId) throw new Error('Пати уже распущено.');
    for (const m of members) {
      if (party.members.some((x) => x.id === m.id) || party.members.length > 6) continue;
      party.members.push({ id: m.id, nick: m.nick, avatar: m.avatar as T.AvatarId, state: 'invited' });
    }
    emit('party', clone(party));
    return clone(party);
  },
  // 01.12: лобби своего пати. Пульс: со второго раза в лобби «вступает» незнакомец — пати добавит его само
  lobby_create: (a) => {
    const me = account!;
    myLobby = { id: 'my' + Date.now().toString(36), title: a.title, ownerId: me.id, mine: true, joined: true, pack: clone(a.pack), mode: a.mode, size: a.size, tags: a.tags, note: a.note, voice: a.voice, members: [{ id: me.id, nick: me.nick, avatar: me.avatar, friend: false }], messages: [] };
    myBeats = 0;
    return clone(myLobby);
  },
  lobby_beat: ({ id }) => {
    if (!myLobby || myLobby.id !== id) return null;
    if (++myBeats === 2 && myLobby.members.length < myLobby.size) myLobby.members.push({ id: 'u9', nick: 'Stranger_Wolf', avatar: 'fox', friend: false });
    return clone(myLobby);
  },
  lobby_close: ({ id }) => {
    if (myLobby?.id === id) myLobby = null;
  },
  party_start: async ({ partyId }) => {
    if (!party || party.id !== partyId) throw new Error('Пати уже распущено.');
    // 01.12: «Запустить всем снова» — пати уже запускали, игра закрыта: как ядро (party.rs restart)
    if (party.state !== 'gathering') {
      if (game.state === 'running' || game.state === 'preparing') throw new Error('Игра уже запущена — друзья получат приглашение, когда мир откроется.');
      for (const m of party.members) if (m.state !== 'host' && m.state !== 'declined') m.state = 'invited';
    }
    party.state = 'starting';
    emit('party', clone(party));
    await h.launch({ slug: party.target.slug, world: party.target.kind === 'world' ? party.target.worldId : null, newWorld: party.target.kind === 'new_world' });
    // мир открылся через пару секунд — приглашения ушли; друзья в сети отвечают, «отошёл» — отказ, не в сети — молчат
    const pid = party.id;
    setTimeout(() => {
      if (party?.id !== pid) return;
      party.state = 'started';
      emit('party', clone(party));
      for (const m of party.members.filter((x) => x.state === 'invited')) {
        const f = FRIENDS.find((x) => x.id === m.id);
        if (!f || f.presence === 'offline') continue;
        setTimeout(() => {
          if (party?.id !== pid || m.state !== 'invited') return;
          m.state = f.presence === 'away' ? 'declined' : 'joined';
          emit('party', clone(party));
        }, 1500 + Math.random() * 2500);
      }
    }, 2500);
  },
  // Испытание (мок) — как ядро (BRIDGE 1.9): сборка «VORDA Испытания» → билет → игра на сервере испытаний ~6 с →
  // vorda:challenge finished с результатом сайта. ?challenge=fail — не уложился во время.
  challenge_start: async ({ challengeId }) => {
    const slug = 'vorda-challenges';
    const run: T.ChallengeRunState = { challengeId, attemptId: null, phase: 'preparing' };
    emit('challenge', { ...run });
    void (async () => {
      for (const [stage, progress] of [['Ставим «VORDA Испытания»', 0.3], ['Билет на сервер испытаний', 0.7], ['Заходим на сервер', 0.9]] as const) {
        setGame({ state: 'preparing', slug, stage, progress });
        await wait(700);
      }
      run.attemptId = 'ca_' + Date.now().toString(36);
      run.phase = 'playing';
      emit('challenge', { ...run });
      setGame({ state: 'running', slug, startedAt: Date.now() });
      await wait(6000);
      setGame({ state: 'idle' });
      const fail = new URLSearchParams(location.search).get('challenge') === 'fail';
      const result = mockChallengeFinish(challengeId, !fail, 180_000 + Math.round(Math.random() * 200_000));
      emit('challenge', { ...run, phase: 'finished', result });
      if (result.reward) emit('wallet', { balance: null });
    })();
    return { ...run };
  },
  // Задание недели в своём мире (мок) — как ядро quest_start: мир от сайта → сервер заданий → игра → итог.
  // ?quest=eula — сначала попросит согласие с EULA; ?quest=fail — сервер заданий ещё не выложен (честный отказ ядра).
  quest_start: async ({ slot, eula }) => {
    const q = new URLSearchParams(location.search).get('quest');
    const title = ['Выплавь железо', 'Добудь 6 глубинной алмазной руды', 'Зайдите в Незер вместе', 'Тайна пирамиды: Древний остов', 'Хардкор: дракон'][slot - 1] ?? 'Задание';
    const run: T.QuestRun = { slot, title, mode: slot === 5 ? 'hardcore' : 'light', phase: 'preparing', step: 'Берём мир задания у VORDA…' };
    if (q === 'eula' && !eula && !load('questEula', false)) {
      const r = { ...run, phase: 'failed', needEula: true, error: 'Мир задания работает на маленьком сервере Minecraft на твоём ПК. Для этого нужно принять EULA Minecraft.' };
      emit('quest', r);
      return r;
    }
    if (eula) save('questEula', true);
    emit('quest', { ...run });
    void (async () => {
      await wait(800);
      if (q === 'fail') {
        emit('quest', { ...run, phase: 'failed', error: 'Миры заданий скоро откроются: VORDA готовит сервер заданий. Пока можно пройти испытания на сервере VORDA.' });
        return;
      }
      // как ядро (quest_pack.rs): своя сборка задания отдельным экземпляром, сверка каждого файла, сервер мира той же сборки
      const build = slot === 4 ? 'VORDA Катаклизм' : 'VORDA Выживание';
      for (const step of [`Проверяем сборку задания «${build}»…`, `Сборка «${build}»: скачиваем недостающие файлы…`, 'Сверяем каждый файл сборки с эталоном…']) {
        emit('quest', { ...run, step });
        await wait(900);
      }
      emit('quest', { ...run, phase: 'server', step: 'Запускаем сервер мира…' });
      await wait(900);
      const slug = slot === 4 ? 'quest-vorda-cataclysm' : 'quest-vorda-survival';
      setGame({ state: 'running', slug, startedAt: Date.now() });
      emit('quest', { ...run, phase: 'playing', step: 'В игре: прогресс отправляется сам', progress: { progress: 0, goal: 1 } });
      await wait(5000);
      setGame({ state: 'idle' });
      emit('quest', { ...run, phase: 'finished', step: 'Мир сохранён. Прогресс засчитан сайтом.', progress: { progress: 1, goal: 1, done: true } });
    })();
    return { ...run };
  },
  quest_current: () => null,
  party_leave: () => {
    party = null;
    emit('party', null);
  },
  set_window_size: () => undefined,
  set_sleep: () => undefined,
  open_url: ({ url }) => {
    window.open(url, '_blank', 'noopener');
  },
};

/* ---------- FPS-бустер (мок): состояние по сборкам ---------- */
const boostPack = new Map<string, 'on' | 'off' | 'inherit'>();
const boostOff = new Map<string, 'slower' | 'crash'>([['tlou', 'slower']]);
const BOOST_REPORTS: Record<string, T.BoostReport> = {
  immortal: { before: { avgFps: 58, low1: 31, runs: 1 }, after: { avgFps: 96, low1: 54, runs: 1 }, kind: 'bench', capped: null, confident: true, mismatch: false, at: '2026-12-07T10:00:00.000Z', world: 'Новый мир' },
  tlou: { before: { avgFps: 74, low1: 40, runs: 2 }, after: { avgFps: 61, low1: 33, runs: 2 } },
};
function boostStatus(slug: string): T.BoostStatus {
  const pack = boostPack.get(slug) ?? (slug === 'immortal' || slug === 'tlou' ? 'on' : 'inherit');
  const global = !!load<Partial<T.Preferences>>('prefs', {}).boost;
  const enabled = pack === 'on' || (pack === 'inherit' && global);
  const report = BOOST_REPORTS[slug] ?? { before: null, after: null };
  const off = boostOff.get(slug) ?? null;
  const state: T.BoostStatus['state'] = !enabled ? 'off' : off ? 'disabled' : report.after ? 'active' : report.before ? 'measuring' : 'ready';
  const active = state === 'active';
  return {
    global, pack, enabled, state, reason: state === 'disabled' ? off : null,
    mods: active ? ['embeddium-0.3.31.jar', 'ferritecore-6.0.1.jar', 'modernfix-5.28.9.jar'] : [], skipped: [], report,
    pc: { tier: 'medium', gpuClass: 'entry', gpu: 'NVIDIA GeForce GTX 1650', ramGb: 16, threads: 8, laptop: false, gameOnIntegrated: false, summary: 'Средний ПК: GTX 1650, 16 ГБ памяти, 8 потоков' },
    changes: active ? [
      { kind: 'mod', title: 'Embeddium', text: 'движок отрисовки мира (Sodium для Forge) — главный прирост FPS' },
      { kind: 'mod', title: 'FerriteCore', text: 'игра занимает меньше памяти' },
      { kind: 'mod', title: 'ModernFix', text: 'быстрее запуск и меньше памяти' },
      { kind: 'option', title: 'Дальность прорисовки: 24 чанка → 16 чанков', text: 'понизили под этот ПК — вернём, если выключишь бустер' },
    ] : [],
    preview: ['Добавим моды оптимизации, которых нет в сборке: движок отрисовки, логика мира, память. Сама сборка не меняется — моды лежат отдельно.', 'Уберём самое тяжёлое: дальность не больше 16 чанков, Fabulous → детальная графика.', 'Станет хуже или игра вылетит — бустер выключится сам и всё вернёт.'],
    advice: [
      { id: 'cap', text: 'В игре включена вертикальная синхронизация (VSync): кадров не будет больше. Это бережёт ПК, но «было → стало» упрётся в лимит — для замера поставь «Без ограничения».' },
      { id: 'overlay', text: 'Оверлеи Discord, Xbox Game Bar и запись NVIDIA отнимают кадры — выключи то, чем не пользуешься.' },
    ],
    bench: boostBench.get(slug) ?? null,
    benchAvailable: enabled && !off && !!report.before,
    latestWorld: 'Новый мир',
  };
}
const boostBench = new Map<string, NonNullable<T.BoostStatus['bench']>>();
function mockBenchStep(slug: string) {
  const b = boostBench.get(slug);
  if (!b) return;
  if (b.phase === 'before') return void boostBench.set(slug, { ...b, phase: 'after' });
  boostBench.delete(slug);
  BOOST_REPORTS[slug] = { before: { avgFps: 61, low1: 33, runs: 1 }, after: { avgFps: 104, low1: 58, runs: 1 }, kind: 'bench', capped: null, confident: true, mismatch: false, at: new Date().toISOString(), world: b.world };
}

let mockLobby: string | null = null;
let myLobby: T.LobbyRoom | null = null;
let myBeats = 0;
const mockMsgs: T.LobbyRoom["messages"] = [{ id: "m1", userId: "h", nick: "kirill12342", text: "Всем привет! Сборка Avaloria, заходите в голос", at: new Date(Date.now() - 60000).toISOString() }];
const mockRoom = (id: string): T.LobbyRoom => {
  const l = LOBBIES.find((x) => x.id === id) ?? LOBBIES[0];
  return { id, title: l?.title ?? "Пати", ownerId: "h", mine: false, joined: true, pack: { name: l?.packName ?? "Avaloria", minecraft: "1.20.1", loader: "forge", logo: "", source: "curseforge", projectId: l?.packId ?? "", mods: 214 }, mode: "open", size: l?.slots ?? 7, tags: ["Выживание", "Приключения"], note: l?.note ?? "", voice: !!l?.voice,
    members: [{ id: "h", nick: "kirill12342", avatar: "traveler", friend: false }, { id: "me", nick: "Tester", avatar: "traveler", friend: false }], messages: mockMsgs.slice() };
};
export const mockBridge: BridgeImpl = {
  async call(name, args) {
    const fn = (h as unknown as Record<string, (a: unknown) => unknown>)[name];
    if (!fn) throw new Error(`unknown command ${name}`);
    await wait(20);
    return fn(args);
  },
  async on(event, cb) {
    if (!listeners.has(event)) listeners.set(event, new Set());
    listeners.get(event)!.add(cb);
    // «Друзья» v2: просьба друга позвать его — приходит через пару секунд после запуска мока
    if (event === 'invite-ask') setTimeout(() => mockAsks().forEach((a) => (cb as (x: unknown) => void)(a)), 1500);
    return () => listeners.get(event)?.delete(cb);
  },
};

// Для ручной проверки из консоли браузера: __vorda.invite(), __vorda.crash()
const dev = {
  /** Автор VORDA с роликами и балансом (панель «Подарок» → «Контент-мейкер») */
  creator: mockCreatorShowcase,
  /** Открыть ссылку, как будто по ней кликнули: __vorda.link('share', 'AbC…') */
  link(kind: 'share' | 'pack' | 'join' | 'invite' = 'share', value = 'Ab3dEf6hIj9kLm2nOp5qRs') {
    emit('deep-link', kind === 'share' ? { kind, code: value } : kind === 'pack' ? { kind, id: value } : kind === 'join' ? { kind, server: value } : { kind, code: value });
  },
  fixFail() {
    failNextFix = true;
  },
  invite() {
    emit('invite', { id: 'i' + Date.now(), from: { id: 'u1', nick: 'Mykola_Bud', avatar: 'knight' }, packId: 'immortal', packName: 'Immortal', world: 'Бессмертные', expiresAt: Date.now() + 30_000 });
  },
  modsFail() {
    setGame({ state: 'crashed', slug: 'tlou', summary: 'Не хватает мода emi', reason: 'mods', launchId: launchId ?? undefined });
  },
  /** L19: обрыв скачивания при запуске — не вылет: тост «Продолжить», сборка не помечается «Может не запуститься» */
  downloadFail() {
    setGame({ state: 'crashed', slug: 'immortal', summary: 'Не скачались файлы (3 шт.): 1a2b… (resources.download.minecraft.net). Связь оборвалась [хост: resources.download.minecraft.net] ECONNRESET', reason: 'download', launchId: launchId ?? undefined });
  },
  crash(own = true) {
    // own=false — вылет чужого запуска (другая копия лаунчера, ручной запуск): интерфейс его не показывает
    setGame({ state: 'crashed', slug: 'immortal', summary: 'Игра вылетела через 40 секунд', launchId: own ? (launchId ?? undefined) : 'чужой' });
  },
};
(window as unknown as { __vorda: typeof dev }).__vorda = dev;
// Одно приглашение от друга через 40 с после старта — чтобы было видно, как это выглядит
setTimeout(() => {
  if (account && !document.hidden) dev.invite();
}, 40_000);
