// «Смотреть друга» (docs/features/watch.md): команды моста. Отдельный файл, как shop.ts: Commands расширяет WatchCommands.
// Сигналинг — сайт /api/watch/* (site/lib/watch.mjs), файл для Nexus и «слабый ли ПК» — ядро (src-tauri/src/watch.rs).
import type { AvatarId } from './types';

/** off — никому (по умолчанию); all — все друзья; chosen — только избранные; ask — по запросу */
export type WatchMode = 'off' | 'all' | 'chosen' | 'ask';
export interface WatchPrefs {
  mode: WatchMode;
  /** id друзей: «избранные» и «всегда разрешать» */
  chosen: string[];
  /** слабый ПК: «все друзья» сайт превращает в «по запросу», один зритель */
  weak: boolean;
}
/** Что зритель видит у друга: open — смотреть сразу, ask — попросить */
export type WatchAccess = 'open' | 'ask';
export type WatchState = 'asking' | 'ready' | 'live' | 'closed';
export interface WatchInboxItem {
  id: string;
  state: WatchState;
  viewer: { id: string; nickname: string; avatar: AvatarId | string | null };
  /** одноразовый токен стримера — приходит ровно один раз, когда сеанс стал ready */
  token?: string;
}
export interface WatchInbox {
  mode: WatchMode;
  sessions: WatchInboxItem[];
  maxViewers?: number;
}
export type WatchSignalKind = 'offer' | 'answer' | 'ice' | 'bye';
export interface WatchSignal {
  seq: number;
  from: 'streamer' | 'viewer';
  kind: WatchSignalKind;
  data: unknown;
}
export interface WatchOverlay {
  slug: string;
  viewers: number;
  hideNames: boolean;
  reactions: { id: string; nick: string; code: string; emoji: string }[];
}

export interface WatchCommands {
  watch_prefs_get: [void, WatchPrefs];
  watch_prefs_set: [Partial<WatchPrefs> & { mode: WatchMode }, WatchPrefs];
  watch_friends: [void, { id: string; watch: WatchAccess }[]];
  watch_inbox: [void, WatchInbox];
  watch_start: [{ friendId: string }, { id: string; state: WatchState; token: string }];
  watch_session: [{ id: string }, { id: string; state: WatchState; reason: string | null; role: 'streamer' | 'viewer' }];
  watch_answer: [{ id: string; accept: boolean; always?: boolean }, void];
  watch_signal: [{ id: string; token: string; kind: WatchSignalKind; data: unknown }, void];
  watch_poll: [{ id: string; token: string; after: number }, { state: WatchState; signals: WatchSignal[] }];
  watch_live: [{ id: string; token: string }, void];
  watch_stop: [{ id: string }, void];
  watch_stop_all: [void, void];
  /** STUN-адреса для WebRTC (сайт calls/ice, только stun:) — TURN не используем: трафик серверов */
  watch_ice: [void, RTCIceServer[]];
  /** ядро: <сборка>/config/vorda-watch.json для Nexus (viewers=0 — удалить) */
  watch_overlay: [WatchOverlay, void];
  /** ядро: FPS игры из <сборка>/.vorda/watch-fps.txt (Nexus пишет раз в секунду во время показа); null — нет */
  watch_game_fps: [{ slug: string }, number | null];
  /** ядро: пока показ разрешён и игра идёт — свёрнутый лаунчер не приостанавливается (иначе WebRTC встанет) */
  watch_keep_awake: [{ on: boolean }, void];
  /** ядро (webperm.rs): разрешить WebView2 один захват окна (`screen`, 30 с) или микрофон (`mic`, пока не выключат) */
  watch_arm: [{ kind: 'screen' | 'mic'; on: boolean }, void];
  /** ядро: слабый ли ПК (мало ОЗУ или нет аппаратного кодирования видео) */
  watch_device: [void, { weak: boolean; ramMb: number | null; gpu: string | null }];
}
