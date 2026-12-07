// Студия: world — вызовы ядра (src-tauri/src/studio_world.rs: studio_world_*), в браузерном превью — мок (mock.ts).
// Общие файлы моста не трогаем: вызовы модуля живут здесь (как у publish), чтобы сессии Студии не правили одни строки.
import { isTauri } from '$lib/bridge';
import { decodeVmuw, type WorldPreview } from '$lib/museum/world';
import type { Look } from '$lib/museum/api';
import { b64 } from './map';
import { createMock } from './mock';
import type { ItemPage, Picked, PlayPrep, PreviewRaw, SaveReport, SourceKind, WorldConfig, WorldState } from './types';

type Invoke = <T>(cmd: string, args?: Record<string, unknown>) => Promise<T>;
let invokeP: Promise<Invoke> | null = null;
const invoke: Invoke = async (cmd, args) => {
  invokeP ??= import('@tauri-apps/api/core').then((m) => m.invoke as Invoke);
  try {
    return await (await invokeP)(cmd, args);
  } catch (e) {
    const text = typeof e === 'string' ? e : e instanceof Error ? e.message : 'Что-то пошло не так.';
    throw new Error(/^unknown command/.test(text) ? 'Этого ещё нет в твоей версии лаунчера.' : text);
  }
};

export interface Preview {
  world: WorldPreview;
  origin: [number, number, number];
  size: [number, number, number];
}

const tauri = {
  get: (slug: string) => invoke<WorldState>('studio_world_get', { slug }),
  pick: (slug: string, kind: SourceKind, reference: string, name: string, data: string | null) => invoke<Picked>('studio_world_pick', { slug, kind, reference, name, data }),
  async preview(slug: string, kind: 'world' | 'structure', world: string | null, rotation: number): Promise<Preview> {
    const r = await invoke<PreviewRaw>('studio_world_preview', { slug, kind, world, rotation });
    return { world: await decodeVmuw(b64(r.vmuw)), origin: r.origin, size: r.size };
  },
  /** Блоки ванили и модов сборки (только существующие) — для выбора в 3D-редакторе */
  async blocks(slug: string): Promise<string[]> {
    const r = await invoke<PreviewRaw>('studio_world_preview', { slug, kind: 'blocks', world: null, rotation: 0 });
    return r.blocks ?? [];
  },
  /** Вид блоков палитры для 3D-правки: текстуры игры и модов сборки на этом ПК (как у Музея). */
  async look(slug: string, palette: string[]): Promise<Look | null> {
    const r = await invoke<PreviewRaw>('studio_world_preview', { slug, kind: 'look', world: palette.join('\n'), rotation: 0 });
    return r.look ?? null;
  },
  save: (slug: string, config: WorldConfig) => invoke<SaveReport>('studio_world_save', { slug, config }),
  play: (slug: string, choice: 'keep' | 'new' | null) => invoke<PlayPrep>('studio_world_play', { slug, choice }),
  undo: (slug: string) => invoke<string>('studio_world_undo', { slug }),
  remove: (slug: string) => invoke<string>('studio_world_remove', { slug }),
  // Каталог предметов сборки — общий в ядре Студии (поиск с опечатками, русские названия, кэш иконок в .vorda)
  items: (slug: string, text: string, offset = 0, limit = 40) => invoke<ItemPage>('studio_quests_items', { slug, text, filter: '', offset, limit }),
  names: (slug: string, ids: string[]) => invoke<Record<string, string>>('studio_quests_names', { slug, ids }),
  icons: (slug: string, ids: string[]) => invoke<Record<string, string>>('studio_quests_icons', { slug, ids }),
};

export type WorldApi = typeof tauri;

let mock: ReturnType<typeof createMock> | null = null;
export const api: WorldApi = isTauri ? tauri : ((mock ??= createMock()) as unknown as WorldApi);

/** Файл из <input type="file"> → base64 (WebView не отдаёт путь к файлу). */
export async function fileBase64(file: File): Promise<string> {
  const buf = new Uint8Array(await file.arrayBuffer());
  let bin = '';
  for (let i = 0; i < buf.length; i += 0x8000) bin += String.fromCharCode(...buf.subarray(i, i + 0x8000));
  return btoa(bin);
}

// Иконки и названия предметов: общий кэш панели, просим пачками (ядро отдаёт до 120 за раз).
// undefined — ещё не просили, null — просили, ждём или иконки нет.
const icons = new Map<string, string | null>();
const names = new Map<string, string>();
const asked = new Set<string>();
let queue = new Set<string>();
let timer: ReturnType<typeof setTimeout> | null = null;
const waiters = new Set<() => void>();
const ID = /^[a-z0-9_.-]+:[a-z0-9_./-]+$/;

export const iconOf = (id: string): string | null | undefined => icons.get(id);
export const nameOf = (id: string): string | undefined => names.get(id);
export function rememberNames(map: Record<string, string>): void {
  for (const [k, v] of Object.entries(map)) if (v) names.set(k, v);
}

/** Попросить иконки и названия; `done` — когда пачка пришла */
export function wantItems(slug: string, ids: Iterable<string>, done: () => void): void {
  let any = false;
  for (const id of ids) {
    if (!asked.has(id) && ID.test(id)) {
      asked.add(id);
      queue.add(id);
      any = true;
    }
  }
  if (!any) return;
  waiters.add(done);
  timer ??= setTimeout(() => void flush(slug), 30);
}

async function flush(slug: string): Promise<void> {
  timer = null;
  const batch = [...queue].slice(0, 120);
  const unnamed = batch.filter((id) => !names.has(id));
  const [ic, nm] = await Promise.all([
    api.icons(slug, batch).catch(() => ({}) as Record<string, string>),
    unnamed.length ? api.names(slug, unnamed).catch(() => ({}) as Record<string, string>) : Promise.resolve({} as Record<string, string>),
  ]);
  for (const id of batch) {
    icons.set(id, ic[id] ?? null);
    queue.delete(id);
  }
  rememberNames(nm);
  const ws = [...waiters];
  waiters.clear();
  ws.forEach((w) => w());
  if (queue.size) timer ??= setTimeout(() => void flush(slug), 30);
}
