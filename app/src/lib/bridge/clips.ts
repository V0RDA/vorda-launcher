// «Кинолента» (docs/features/clips.md): моменты из игры → вертикальный ролик 9:16.
// В Tauri — команды ядра `clips_*` (app/src-tauri/src/clips), в браузере — мок (`clips-mock.ts`).
import { isTauri } from './index';

export type MomentKind = 'boss' | 'rare_kill' | 'death' | 'find' | 'advancement' | 'record' | 'manual';
export type BeatStyle = 'auto' | 'pulse' | 'drift' | 'epic';

export interface Rendered {
  at: string;
  bytes: number;
  seconds: number;
  caption: string;
}
export interface MomentItem {
  id: string;
  type: MomentKind;
  caption: string;
  at: string;
  /** Сборка, где случился момент */
  pack: string;
  pinned: boolean;
  bytes: number;
  /** Длина сырой записи, с */
  seconds: number;
  hasRaw: boolean;
  hasThumb: boolean;
  rendered: Rendered | null;
  minecraft: string;
}
export interface ClipsStatus {
  ready: boolean;
  reason: string | null;
  ffmpeg: string | null;
  ffmpegVersion: string | null;
  encoder: string | null;
  usedBytes: number;
  limitBytes: number;
  count: number;
}
export interface ClipsEvents {
  boss: boolean;
  rareKill: boolean;
  death: boolean;
  find: boolean;
  advancement: boolean;
  record: boolean;
}
export interface ClipsSettings {
  enabled: boolean;
  quality: 'auto' | '720' | '1080';
  blurNames: boolean;
  events: ClipsEvents;
  limitMb: number;
  style: BeatStyle;
  length: number;
  invite: boolean;
  fullHd: boolean;
}
export interface RenderOptions {
  style?: BeatStyle;
  length?: number;
  caption?: string;
  inviteCode?: string | null;
  blurNames?: boolean;
  fullHd?: boolean;
}
export interface RenderProgress {
  id: string;
  progress: number;
}

export interface ClipsApi {
  status(): Promise<ClipsStatus>;
  /** Забирает новые моменты из сборок и отдаёт галерею (новые сверху). */
  list(): Promise<MomentItem[]>;
  settings(patch?: Partial<Omit<ClipsSettings, 'events'>> & { events?: Partial<ClipsEvents> }): Promise<ClipsSettings>;
  render(id: string, options: RenderOptions): Promise<MomentItem>;
  cancel(id: string): Promise<boolean>;
  onProgress(cb: (p: RenderProgress) => void): Promise<() => void>;
  /** blob: URL превью или готового ролика (вызвавший освобождает его через URL.revokeObjectURL). */
  media(id: string, kind: 'thumb' | 'video'): Promise<string>;
  /** «Сохранить» → путь в Видео\VORDA */
  exportClip(id: string): Promise<string>;
  reveal(id: string): Promise<void>;
  copy(id: string): Promise<void>;
  remove(id: string): Promise<void>;
  pin(id: string, pinned: boolean): Promise<void>;
  /** Код живой ссылки-приглашения игрока («Приглашение по ссылке»), если она есть. */
  latestInvite(): Promise<string | null>;
}

async function invoke<T>(cmd: string, args: Record<string, unknown> = {}): Promise<T> {
  const core = await import('@tauri-apps/api/core');
  try {
    return await core.invoke<T>(cmd, args);
  } catch (e) {
    throw new Error(typeof e === 'string' ? e : (e as Error)?.message ?? 'Что-то пошло не так.');
  }
}

const tauriApi: ClipsApi = {
  status: () => invoke('clips_status'),
  list: () => invoke('clips_list'),
  settings: (patch) => invoke('clips_settings', { patch: patch ?? null }),
  render: (id, options) => invoke('clips_render', { id, options }),
  cancel: (id) => invoke('clips_cancel', { id }),
  async onProgress(cb) {
    const { listen } = await import('@tauri-apps/api/event');
    return listen<RenderProgress>('vorda:clips:progress', (e) => cb(e.payload));
  },
  async media(id, kind) {
    const bytes = await invoke<ArrayBuffer>('clips_media', { id, kind });
    return URL.createObjectURL(new Blob([bytes], { type: kind === 'thumb' ? 'image/jpeg' : 'video/mp4' }));
  },
  exportClip: (id) => invoke('clips_export', { id }),
  reveal: (id) => invoke('clips_reveal', { id }),
  copy: (id) => invoke('clips_copy', { id }),
  remove: (id) => invoke('clips_delete', { id }),
  pin: (id, pinned) => invoke('clips_pin', { id, pinned }),
  async latestInvite() {
    try {
      const r = await invoke<{ status: number; data: { items?: { code: string; state: string }[] } }>('vorda_api', { method: 'GET', route: 'invite-links' });
      return r.status === 200 ? (r.data.items?.find((i) => i.state === 'live')?.code ?? null) : null;
    } catch {
      return null;
    }
  },
};

let impl: Promise<ClipsApi> | null = null;
export function clipsApi(): Promise<ClipsApi> {
  impl ??= isTauri ? Promise.resolve(tauriApi) : import('./clips-mock').then((m) => m.mockClips);
  return impl;
}
