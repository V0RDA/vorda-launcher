// Голосовой: мост к ядру и сайту. Отдельный модуль (как у Музея), чтобы не трогать общий types.ts:
// в Tauri — vorda_api (белый список ядра → site/lib/voice.mjs), voice_overlay и событие vorda:voice:control
// (src-tauri/src/voice.rs), микрофон — watch_arm('mic'); в браузере — мок без сети.
import type { AvatarId } from '../bridge';

export interface Member {
  id: string;
  nickname: string;
  avatar: AvatarId | null;
  avatarUrl: string | null;
  /** dropped — у участника пропала связь, комната ждёт его 5 минут */
  state: 'joined' | 'ringing' | 'dropped';
  muted: boolean;
  joinedAt: string | null;
  /** С этим участником — только через relay (TURN): вы не друзья или это лобби (сайт, G28-6) */
  relay?: boolean;
}
export interface Room {
  id: string;
  kind: 'call' | 'lobby';
  lobbyId: string | null;
  state: 'open' | 'closed';
  max: number;
  ownerId: string;
  members: Member[];
  /** Кто только что отклонил звонок или не ответил (сайт, последние 60 с) */
  ended?: { id: string; nickname: string; state: 'declined' | 'missed' }[];
}
export interface Ring {
  roomId: string;
  kind: 'call' | 'lobby';
  inside: number;
  from: { id: string; nickname: string; avatar: AvatarId | null; avatarUrl: string | null };
}
export interface Signal {
  seq: number;
  from: string;
  kind: 'offer' | 'answer' | 'ice' | 'bye';
  data: unknown;
}
export type Control = { action: 'accept' | 'decline' | 'mute' | 'hangup' | 'deafen' } | { action: 'ptt'; down: boolean } | { action: 'start'; userId: string };

/** Ошибка сайта: текст для человека + код для логики. */
export class VoiceError extends Error {
  constructor(
    message: string,
    public code: string | null,
    public status: number,
  ) {
    super(message);
  }
}

interface Backend {
  api<R>(method: 'GET' | 'POST', route: string, body?: object): Promise<R>;
  call<R>(cmd: string, args?: Record<string, unknown>): Promise<R>;
  listen(cb: (c: Control) => void): Promise<() => void>;
}

const isTauri = typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;
let backend: Promise<Backend> | null = null;
const FALLBACK_STUN: RTCIceServer[] = [{ urls: ['stun:stun.cloudflare.com:3478', 'stun:stun.l.google.com:19302'] }];

function load(): Promise<Backend> {
  backend ??= isTauri
    ? Promise.all([import('@tauri-apps/api/core'), import('@tauri-apps/api/event')]).then(([{ invoke }, { listen }]) => ({
        call: <R>(cmd: string, args?: Record<string, unknown>) => invoke<R>(cmd, args),
        api: async <R>(method: 'GET' | 'POST', route: string, body?: object) => {
          const r = await invoke<{ status: number; data: unknown }>('vorda_api', { method, route, body: method === 'GET' ? undefined : (body ?? {}) });
          if (r.status < 200 || r.status >= 300) {
            const d = (r.data ?? {}) as { error?: unknown; code?: unknown };
            throw new VoiceError(typeof d.error === 'string' ? d.error : 'Сайт VORDA не ответил. Попробуй позже.', typeof d.code === 'string' ? d.code : null, r.status);
          }
          return r.data as R;
        },
        listen: async (cb: (c: Control) => void) => listen<Control>('vorda:voice:control', (e) => cb(e.payload)),
      }))
    : import('./mock').then((m) => m.mockBackend);
  return backend;
}

const B = () => load();
const rid = (id: string) => {
  if (!/^[A-Za-z0-9_-]{1,60}$/.test(id)) throw new VoiceError('Комната не найдена.', 'voice_gone', 404);
  return id;
};

export const voiceApi = {
  state: async () => (await B()).api<{ room: Room | null; rings: Ring[]; back?: { roomId: string; kind: 'call' | 'lobby' }[] }>('GET', 'voice/state'),
  /** Вернуться в комнату после обрыва, когда токен потерян (перезапуск лаунчера) */
  rejoin: async (roomId: string) => (await B()).api<{ room: Room; token: string }>('POST', `voice/rooms/${rid(roomId)}/rejoin`, {}),
  call: async (friendIds: string[]) => (await B()).api<{ room: Room; token: string }>('POST', 'voice/rooms', { friendIds }),
  lobby: async (lobbyId: string) => (await B()).api<{ room: Room; token: string }>('POST', 'voice/rooms/lobby', { lobbyId }),
  answer: async (roomId: string, accept: boolean) => (await B()).api<{ room?: Room; token?: string }>('POST', `voice/rooms/${rid(roomId)}/answer`, { accept }),
  invite: async (roomId: string, friendId: string) => (await B()).api<{ room: Room }>('POST', `voice/rooms/${rid(roomId)}/invite`, { friendId }),
  poll: async (roomId: string, token: string, after: number, muted: boolean) =>
    (await B()).api<{ room: Room; signals: Signal[] }>('POST', `voice/rooms/${rid(roomId)}/poll`, { token, after, muted }),
  signal: async (roomId: string, token: string, to: string, kind: string, data: unknown) =>
    void (await (await B()).api('POST', `voice/rooms/${rid(roomId)}/signal`, { token, to, kind, data })),
  leave: async (roomId: string) => void (await (await B()).api('POST', `voice/rooms/${rid(roomId)}/leave`, {})),
  /** STUN и TURN сайта (calls/ice). Для голоса TURN нужен: звук лёгкий, а без него за строгим NAT не соединиться. */
  async ice(): Promise<RTCIceServer[]> {
    const r = await (await B()).api<{ iceServers?: RTCIceServer[] }>('GET', 'calls/ice').catch(() => null);
    const list = (r?.iceServers ?? []).filter((s) => (Array.isArray(s.urls) ? s.urls : [s.urls]).every((u) => typeof u === 'string' && /^(stun|turn|turns):/.test(u)));
    return list.length ? list : FALLBACK_STUN;
  },
  overlay: async (state: object) => (await B()).call<void>('voice_overlay', { state }).catch(() => undefined),
  armMic: async (on: boolean) => (await B()).call<void>('watch_arm', { kind: 'mic', on }).catch(() => undefined),
  listen: async (cb: (c: Control) => void) => (await B()).listen(cb),
};
