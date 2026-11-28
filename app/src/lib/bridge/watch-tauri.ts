// «Смотреть друга»: адаптер к ядру и сайту. Сигналинг — vorda_api → playvorda.ru/api/watch/* (site/lib/watch.mjs);
// файл для Nexus, FPS игры и «слабый ли ПК» — команды ядра watch_* (src-tauri/src/watch.rs).
import type * as W from './watch';
import { keepAwake } from '../state/awake';

type Api = <R>(method: 'GET' | 'POST' | 'PUT' | 'DELETE', route: string, body?: object) => Promise<{ status: number; data: R }>;
type Call = <R>(cmd: string, args?: Record<string, unknown>) => Promise<R>;
type Handlers = { [K in keyof W.WatchCommands]: (a: W.WatchCommands[K][0]) => Promise<W.WatchCommands[K][1]> };

const FALLBACK_STUN: RTCIceServer[] = [{ urls: ['stun:stun.cloudflare.com:3478', 'stun:stun.l.google.com:19302'] }];
const SID = /^[A-Za-z0-9_-]{1,80}$/;
const sid = (id: string) => {
  if (!SID.test(id)) throw new Error('Сеанс просмотра не найден.');
  return id;
};

export function watchTauri(call: Call, api: Api): Handlers {
  // Сайт отвечает {error, code}: показываем его русский текст, код кладём в начало для логики интерфейса
  const req = async <R>(method: 'GET' | 'POST' | 'PUT' | 'DELETE', route: string, body?: object): Promise<R> => {
    // DELETE и POST — всегда с JSON-телом: сайт без него отвечает 415
    const r = await api<R & { error?: string; code?: string }>(method, 'watch/' + route, method === 'GET' ? undefined : (body ?? {}));
    if (r.status >= 400) {
      const d = (r.data ?? {}) as { error?: string; code?: string };
      throw new Error((d.code ? `[${d.code}] ` : '') + (d.error ?? 'Не получилось — попробуй ещё раз.'));
    }
    return r.data;
  };
  return {
    watch_prefs_get: () => req('GET', 'prefs'),
    watch_prefs_set: (p) => req('PUT', 'prefs', p),
    watch_friends: async () => (await req<{ items: { id: string; watch: W.WatchAccess }[] }>('GET', 'friends')).items ?? [],
    watch_inbox: () => req('GET', 'inbox'),
    watch_start: ({ friendId }) => req('POST', 'sessions', { friendId }),
    watch_session: ({ id }) => req('GET', `sessions/${sid(id)}`),
    watch_answer: async ({ id, accept, always }) => void (await req('POST', `sessions/${sid(id)}/answer`, { accept, always: !!always })),
    watch_signal: async ({ id, token, kind, data }) => void (await req('POST', `sessions/${sid(id)}/signal`, { token, kind, data })),
    watch_poll: ({ id, token, after }) => req('POST', `sessions/${sid(id)}/poll`, { token, after }),
    watch_live: async ({ id, token }) => void (await req('POST', `sessions/${sid(id)}/live`, { token })),
    watch_stop: async ({ id }) => void (await req('DELETE', `sessions/${sid(id)}`)),
    watch_stop_all: async () => void (await req('DELETE', 'sessions')),
    async watch_ice() {
      // STUN берём у сайта (свой, если настроен); TURN-адреса отбрасываем: видео не должно идти через сервер
      const r = await api<{ iceServers?: RTCIceServer[]; servers?: RTCIceServer[] }>('GET', 'calls/ice').catch(() => null);
      const list = (r && r.status < 300 ? (r.data?.iceServers ?? r.data?.servers ?? []) : []) as RTCIceServer[];
      const stun = list
        .map((s) => ({ urls: (Array.isArray(s.urls) ? s.urls : [s.urls]).filter((u) => typeof u === 'string' && u.startsWith('stun:')) }))
        .filter((s) => s.urls.length);
      return stun.length ? stun : FALLBACK_STUN;
    },
    watch_overlay: (o) => call('watch_overlay', { overlay: o }),
    watch_game_fps: ({ slug }) => call<number | null>('watch_game_fps', { slug }).catch(() => null),
    // ошибка взведения не мешает попытке: WebView2 тогда сам откажет, и игрок увидит понятный текст
    watch_arm: async ({ kind, on }) => void (await call('watch_arm', { kind, on }).catch(() => undefined)),
    // флаг «не засыпать» общий с голосовым (state/awake.ts): причины складываются, никто не выключит чужое
    watch_keep_awake: async ({ on }) => keepAwake('watch', on),
    watch_device: () => call<{ weak: boolean; ramMb: number | null; gpu: string | null }>('watch_device').catch(() => ({ weak: false, ramMb: null, gpu: null })),
  };
}
