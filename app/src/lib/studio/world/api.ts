// Студия: world — вызовы ядра (src-tauri/src/studio_world.rs: studio_world_*), в браузерном превью — мок (mock.ts).
// Общие файлы моста не трогаем: вызовы модуля живут здесь (как у publish), чтобы сессии Студии не правили одни строки.
import { isTauri } from '$lib/bridge';
import { decodeVmuw, type WorldPreview } from '$lib/museum/world';
import { b64 } from './map';
import { createMock } from './mock';
import type { Picked, PlayPrep, PreviewRaw, SaveReport, SourceKind, WorldConfig, WorldState } from './types';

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
  save: (slug: string, config: WorldConfig) => invoke<SaveReport>('studio_world_save', { slug, config }),
  play: (slug: string, choice: 'keep' | 'new' | null) => invoke<PlayPrep>('studio_world_play', { slug, choice }),
  undo: (slug: string) => invoke<string>('studio_world_undo', { slug }),
  remove: (slug: string) => invoke<string>('studio_world_remove', { slug }),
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
