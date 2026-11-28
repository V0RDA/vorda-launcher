// «Музей построек»: мост к ядру и сайту. Отдельный модуль, чтобы не трогать общий types.ts:
// в Tauri — команды museum_* (src-tauri/src/museum.rs) и vorda_api (белый список ядра → site/lib/museum.mjs),
// в браузере — мок на демо-постройках (lib/museum/demo.ts).
import { decodeVmus, fromBase64, type Build } from './vmus';

export type Visibility = 'friends' | 'all';

/** Снимок на этом ПК (instances/<сборка>/vorda-museum/*.vmus). */
export interface LocalBuild {
  id: string;
  pack: string;
  title: string;
  size: [number, number, number];
  blocks: number;
  palette: number;
  mc: string;
  bytes: number;
  savedAt: number;
  error: string | null;
}

/** Постройка на сайте. */
export interface Card {
  id: string;
  title: string;
  visibility: Visibility;
  mc: string;
  size: [number, number, number];
  blocks: number;
  likes: number;
  views: number;
  liked: boolean;
  /** У автора сейчас открыт мир VORDA Link — можно «Зайти». */
  hosting: boolean;
  /** Сборка, где снята постройка */
  pack?: string | null;
  /** Проверка командой публикации «всем» (видно автору): pending — пока видят только друзья */
  review?: 'pending' | 'approved' | 'rejected' | null;
  mine: boolean;
  createdAt: string;
  status?: 'ok' | 'hidden' | 'removed';
  author: { id: string; nickname: string; avatar: string; avatarUrl: string | null };
}

export interface Face {
  tex: number;
  uv: [number, number, number, number];
  tint: boolean;
}
export interface Part {
  from: [number, number, number];
  to: [number, number, number];
  /** верх, низ, север, юг, восток, запад */
  faces: (Face | null)[];
}
export interface BlockLook {
  kind: 'air' | 'model' | 'cross' | 'liquid' | 'color';
  parts: Part[];
  tint: number;
  color: number;
  translucent: boolean;
}
/** Внешний вид палитры из файлов игры на этом ПК (ядро). */
export interface Look {
  textures: string[];
  blocks: BlockLook[];
  source: string;
  missing: number;
}

export type ReportReason = 'spam' | 'insult' | 'cheat' | 'scam' | 'nsfw' | 'other';
export const REPORT_REASONS: [ReportReason, string][] = [
  ['nsfw', 'Неприемлемая постройка'],
  ['insult', 'Оскорбления'],
  ['spam', 'Спам и реклама'],
  ['scam', 'Обман'],
  ['other', 'Другое'],
];

interface Backend {
  call<R>(cmd: string, args?: Record<string, unknown>): Promise<R>;
  api<R>(method: 'GET' | 'POST' | 'PUT' | 'DELETE', route: string, body?: object): Promise<R>;
}

const isTauri = typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;
let backend: Promise<Backend> | null = null;

function load(): Promise<Backend> {
  backend ??= isTauri
    ? import('@tauri-apps/api/core').then(({ invoke }) => ({
        call: <R>(cmd: string, args?: Record<string, unknown>) => invoke<R>(cmd, args),
        api: async <R>(method: 'GET' | 'POST' | 'PUT' | 'DELETE', route: string, body?: object) => {
          // Не-GET запросы сайт принимает только с JSON-телом.
          const r = await invoke<{ status: number; data: unknown }>('vorda_api', { method, route, body: body ?? (method === 'GET' ? undefined : {}) });
          if (r.status < 200 || r.status >= 300) {
            const d = r.data as { error?: unknown } | null;
            throw new Error(typeof d?.error === 'string' ? d.error : 'Сайт VORDA не ответил. Попробуй позже.');
          }
          return r.data as R;
        },
      }))
    : import('./mock').then((m) => m.mockBackend);
  return backend;
}

const B = () => load();
/** Тот же мост для «зала» Музея (hall.ts). */
export const museumBackend = B;

export const museum = {
  /** Снимки из игры на этом ПК, новые первыми. */
  localList: async () => (await B()).call<LocalBuild[]>('museum_local_list'),
  /** Снимок: разобранная постройка и base64 для загрузки на сайт. */
  async localOpen(id: string): Promise<{ build: Build; data: string }> {
    const data = await (await B()).call<string>('museum_local_read', { id });
    return { build: await decodeVmus(fromBase64(data)), data };
  },
  localRename: async (id: string, title: string) => (await B()).call<LocalBuild>('museum_local_rename', { id, title: title.normalize('NFC') }),
  localDelete: async (id: string) => (await B()).call<void>('museum_local_delete', { id }),
  textures: async (palette: string[], mc: string, slug?: string | null) => (await B()).call<Look>('museum_textures', { palette, mc, slug: slug ?? null }),

  mine: async () => (await B()).api<{ items: Card[]; limits: { builds: number; bytes: number; used: number } }>('GET', 'museum/mine'),
  friends: async () => (await (await B()).api<{ items: Card[] }>('GET', 'museum/friends')).items,
  popular: async () => (await (await B()).api<{ items: Card[] }>('GET', 'museum/public')).items,
  ofUser: async (userId: string) => (await (await B()).api<{ items: Card[] }>('GET', 'museum/user/' + encodeURIComponent(userId))).items,
  async open(id: string): Promise<{ card: Card; build: Build }> {
    const r = await (await B()).api<Card & { data: string }>('GET', 'museum/' + id);
    const { data, ...card } = r;
    return { card, build: await decodeVmus(fromBase64(data)) };
  },
  upload: async (data: string, title: string, visibility: Visibility, pack?: string | null) =>
    (await B()).api<{ id: string; duplicate?: boolean; review?: Card['review'] }>('POST', 'museum', { data, title: title.normalize('NFC'), visibility, pack: pack ?? undefined }),
  /** Файл постройки (base64) — для «Поставить себе»; просмотр не считается. */
  raw: async (id: string) => (await (await B()).api<{ data: string }>('GET', 'museum/' + id)).data,
  /** «Поставить себе»: схема .schem в папку сборки (WorldEdit, Litematica) — src-tauri/src/museum_schem.rs */
  exportSchem: async (slug: string, data: string, id: string) => (await B()).call<string[]>('museum_export_schem', { slug, data, id }),
  update: async (id: string, patch: { title?: string; visibility?: Visibility }) => (await B()).api<{ ok: true }>('PUT', 'museum/' + id, patch),
  remove: async (id: string) => (await B()).api<{ ok: true }>('DELETE', 'museum/' + id, {}),
  /** Открыл постройку — просмотр (превью в ленте не считаются). */
  view: async (id: string) => (await B()).api<{ views: number }>('POST', `museum/${id}/view`, {}),
  like: async (id: string, on: boolean) => (await B()).api<{ likes: number; liked: boolean }>(on ? 'POST' : 'DELETE', `museum/${id}/like`, {}),
  report: async (id: string, reason: ReportReason, note: string) => (await B()).api<{ ok: true }>('POST', `museum/${id}/report`, { reason, note }),
};

export type { Build };
