// Каталог контента Modrinth + CurseForge и сборщик своей сборки (docs/CONTENT-CATALOG.md).
// В Tauri — команды ядра `content_catalog.rs`, в браузере — мок (`content-mock.ts`, живой Modrinth без ключей).
import { isTauri } from './index';

/** world — карты (миры) с CurseForge: кладутся в `saves/` сборки. */
export type CatalogKind = 'mod' | 'modpack' | 'resourcepack' | 'shader' | 'datapack' | 'plugin' | 'world';
/** Загрузчик клиентской сборки или ядро сервера — строчными, как в ядре. */
export type TargetLoader = 'fabric' | 'forge' | 'neoforge' | 'quilt' | 'vanilla' | 'paper' | 'purpur' | 'folia' | 'velocity' | 'bungeecord';

export interface ContentTarget {
  minecraft: string;
  loader: TargetLoader | string;
  loaderVersion?: string | null;
  connector?: boolean;
  /** 03.12: в сборке включён OptiFine — шейдеры работают через него */
  optifine?: boolean;
}
export interface ContentQuery {
  kind: CatalogKind;
  text?: string;
  target?: ContentTarget | null;
  category?: string | null;
  sort?: 'relevance' | 'downloads' | 'updated' | 'newest';
  page?: number;
  onlyCompatible?: boolean;
  showBridge?: boolean;
}
export interface SourceRef { source: 'modrinth' | 'curseforge'; id: string; slug: string; url: string; downloads: number }
export type CompatStatus = 'ok' | 'needs' | 'bridge' | 'warning' | 'no';
export interface Compat { status: CompatStatus; reason: string; needs: string[] }
export interface ContentHit {
  key: string;
  kind: CatalogKind;
  title: string;
  summary: string;
  authors: string[];
  icon: string | null;
  downloads: number;
  updated: string | null;
  categories: string[];
  loaders: string[];
  gameVersions: string[];
  sources: SourceRef[];
  /** Короткое описание по-русски от VORDA AI (появится с эндпоинтом описаний; до того — `ruLine`) */
  summaryRu?: string | null;
  compat: Compat | null;
  clientSide: string | null;
  serverSide: string | null;
}
export interface SourceState { state: 'ok' | 'off' | 'error'; message: string | null }
export interface ContentPage {
  items: ContentHit[];
  total: number;
  page: number;
  pages: number;
  stale: boolean;
  sources: { modrinth: SourceState; curseforge: SourceState };
  notice: string | null;
  tookMs: number;
}
export interface ContentVersion {
  id: string;
  project: string;
  name: string;
  number: string;
  gameVersions: string[];
  loaders: string[];
  type: 'release' | 'beta' | 'alpha';
  published: string | null;
  downloads: number;
  fileName: string | null;
  size: number;
  dependencies: { key: string; kind: string }[];
}
export interface ContentProject extends ContentHit {
  body: string;
  gallery: { url: string; title: string | null }[];
  license: string | null;
  links: { label: string; url: string }[];
  versions: ContentVersion[];
  best: string | null;
  dependencies: { key: string; title: string; kind: string }[];
}
export interface ItemRef { key: string; kind: CatalogKind; title?: string | null; sha1?: string }
export type PlanStatus = 'ok' | 'dependency' | 'bridge' | 'warning' | 'present' | 'no';
export interface PlanItem {
  key: string;
  title: string;
  kind: CatalogKind;
  status: PlanStatus;
  reason: string;
  requiredBy: string[];
  version: string | null;
  fileName: string | null;
  size: number;
  source: 'modrinth' | 'curseforge' | null;
  /** 28.11: иконка проекта (ядро берёт её из того же пакетного запроса, что и названия) */
  icon?: string | null;
  install: boolean;
  /** 27.11: мод не подходит, есть равноценный аналог с версией под цель — «Заменить» */
  alternative?: { key: string; title: string; version: string | null } | null;
}
export interface ContentPlan { items: PlanItem[]; added: PlanItem[]; sizeBytes: number; ok: boolean; message: string; install: ItemRef[] }
export interface ContentSet {
  id: string;
  title: string;
  text: string;
  icon: string;
  items: ItemRef[];
  fits: number;
  deps: number;
  sizeBytes: number;
  note: string | null;
}
export interface BuildProgress {
  jobId: string;
  slug: string;
  done: number;
  total: number;
  current: string | null;
  finished: boolean;
  /** replacedBy — мод не встал, поставлен аналог (27.11) */
  results: { key: string; title: string; ok: boolean; message: string; replacedBy?: string | null }[];
  verify?: unknown;
  error: string | null;
}
/** Аддон к моду (ядро: `catalog_addons`, OWNER-22-11 L23): точно встанет в эту сборку. */
export interface Addon {
  key: string;
  title: string;
  summary: string;
  icon: string | null;
  authors: string[];
  downloads: number;
  source: 'modrinth' | 'curseforge';
  url: string | null;
  /** Версия, которая встанет */
  version: string | null;
  /** Из списка VORDA (packs/addons.json) */
  curated: boolean;
}
export interface AddonList { base: string; items: Addon[]; checked: number; notice: string | null }
/** Аддоны к одному моду, который уже стоит в сборке. */
export interface AddonGroup { base: string; title: string; items: Addon[] }
/** Вкладка «Моды» без поиска (ядро: `catalog_featured`): основные моды под цель и аддоны к модам сборки. */
export interface Featured { major: ContentHit[]; addons: AddonGroup[] }
export interface ServerCore { id: string; title: string; text: string; versions: string[]; plugins: boolean; mods: boolean; recommended: boolean }

export interface ContentApi {
  search(query: ContentQuery): Promise<ContentPage>;
  project(key: string, target?: ContentTarget | null): Promise<ContentProject>;
  sets(target: ContentTarget): Promise<ContentSet[]>;
  target(slug: string): Promise<ContentTarget>;
  plan(args: { target?: ContentTarget | null; items: ItemRef[]; slug?: string | null }): Promise<ContentPlan>;
  build(slug: string, items: ItemRef[]): Promise<string>;
  cancel(jobId: string): Promise<boolean>;
  onBuild(cb: (p: BuildProgress) => void): Promise<() => void>;
  serverCores(minecraft?: string | null): Promise<ServerCore[]>;
  /** Аддоны к моду под цель: та же MC и загрузчик, в зависимостях версии — этот мод (required). */
  addons(key: string, title: string, target: ContentTarget): Promise<AddonList>;
  /** Основные моды (Create, Mekanism, Botania…) под цель и аддоны к модам, что уже стоят в сборке `slug`. */
  featured(target: ContentTarget | null, slug: string | null): Promise<Featured>;
  /** Русские описания, которые VORDA AI дописал после выдачи: ключ карточки → строка */
  onNotes(cb: (items: Record<string, string>) => void): Promise<() => void>;
  /** Своё название новой сборки (ядро: `library_rename`). */
  rename(slug: string, name: string): Promise<void>;
  /** Сборка Modrinth/CurseForge целиком — через `install_pack` ядра. */
  installModpack(hit: ContentHit): Promise<void>;
}

const tauriApi: ContentApi = {
  async search(query) {
    return invoke('catalog_search', { query });
  },
  async project(key, target) {
    return invoke('catalog_project', { key, target: target ?? null });
  },
  async sets(target) {
    return invoke('catalog_sets', { target });
  },
  async target(slug) {
    return invoke('catalog_target', { slug });
  },
  async plan({ target, items, slug }) {
    return invoke('catalog_plan', { target: target ?? null, items, slug: slug ?? null });
  },
  async build(slug, items) {
    return invoke('catalog_build', { slug, items });
  },
  async cancel(jobId) {
    return invoke('catalog_build_cancel', { jobId });
  },
  async onBuild(cb) {
    const { listen } = await import('@tauri-apps/api/event');
    return listen<BuildProgress>('vorda:catalog-build', (e) => cb(e.payload));
  },
  async serverCores(minecraft) {
    return invoke('server_cores_list', { minecraft: minecraft ?? null });
  },
  async addons(key, title, target) {
    return invoke('catalog_addons', { key, title, target });
  },
  async featured(target, slug) {
    return invoke('catalog_featured', { target, slug });
  },
  async onNotes(cb) {
    const { listen } = await import('@tauri-apps/api/event');
    return listen<{ items: Record<string, string> }>('vorda:catalog-notes', (e) => cb(e.payload.items ?? {}));
  },
  async rename(slug, name) {
    await invoke('library_rename', { slug, name });
  },
  async installModpack(hit) {
    const mr = hit.sources.find((s) => s.source === 'modrinth');
    const cf = hit.sources.find((s) => s.source === 'curseforge');
    const source = mr ? { kind: 'modrinth', projectId: mr.id } : cf ? { kind: 'curseforge', projectId: Number(cf.id) } : null;
    if (!source) throw new Error('У сборки нет источника для установки.');
    await invoke('install_pack', { source });
  },
};

async function invoke<T>(cmd: string, args: Record<string, unknown>): Promise<T> {
  const core = await import('@tauri-apps/api/core');
  try {
    return await core.invoke<T>(cmd, args);
  } catch (e) {
    throw new Error(typeof e === 'string' ? e : (e as Error)?.message ?? 'Что-то пошло не так.');
  }
}

let impl: Promise<ContentApi> | null = null;
/** Ленивая загрузка: мок не попадает в сборку Tauri-страниц, пока не нужен. */
export function contentApi(): Promise<ContentApi> {
  impl ??= isTauri ? Promise.resolve(tauriApi) : import('./content-mock').then((m) => m.mockContent);
  return impl;
}
