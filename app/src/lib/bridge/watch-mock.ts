// «Смотреть друга» в браузерном моке: те же правила, что у сайта (site/lib/watch.mjs), но «сервер» — общий localStorage.
// Так две вкладки одного адреса соединяются настоящим WebRTC: вкладка `?mockAs=u2` — это друг lisichka (стример),
// обычная вкладка — ты (зритель). Видео идёт напрямую между вкладками, «сервер» видит только SDP и ICE.
import type * as W from './watch';
import { FRIENDS } from './mock-data';

type Handlers = { [K in keyof W.WatchCommands]: (a: W.WatchCommands[K][0]) => Promise<W.WatchCommands[K][1]> | W.WatchCommands[K][1] };

const KEY = 'vorda.mock.watch';
const params = typeof location === 'undefined' ? new URLSearchParams() : new URLSearchParams(location.search);
/** Кто я в этой вкладке: id друга из моков (u1…) или «me» */
export const MOCK_ME = params.get('mockAs') ?? 'me';
const LIMITS = { viewers: 3, viewersWeak: 1, askTtl: 60_000, readyTtl: 120_000, liveStale: 30_000, signals: 64, signalBytes: 16384 };

interface Sess {
  id: string;
  streamer: string;
  viewer: string;
  state: W.WatchState;
  reason: string | null;
  vt: string | null;
  st: string | null;
  claimed: boolean;
  created: number;
  updated: number;
}
interface Store {
  prefs: Record<string, { mode: W.WatchMode; chosen: string[]; weak: boolean; liveAt: number | null }>;
  sessions: Record<string, Sess>;
  signals: Record<string, { seq: number; from: string; kind: W.WatchSignalKind; data: unknown }[]>;
}
const read = (): Store => {
  try {
    const s = JSON.parse(localStorage.getItem(KEY) ?? '');
    if (s && typeof s === 'object') return s as Store;
  } catch {
    /* пусто */
  }
  return { prefs: {}, sessions: {}, signals: {} };
};
const write = (s: Store) => {
  try {
    localStorage.setItem(KEY, JSON.stringify(s));
  } catch {
    /* приватный режим */
  }
};
/** Чтение-изменение-запись одним куском: между вкладками гонки маловероятны, для ручной проверки хватает. */
function tx<R>(fn: (s: Store, now: number) => R): R {
  const s = read(),
    now = Date.now();
  for (const x of Object.values(s.sessions)) {
    if ((x.state === 'asking' && now - x.created > LIMITS.askTtl) || (x.state === 'ready' && now - x.updated > LIMITS.readyTtl)) close(s, x, 'timeout', now);
  }
  const r = fn(s, now);
  write(s);
  return r;
}
function close(s: Store, x: Sess, reason: string, now: number) {
  if (x.state === 'closed') return;
  Object.assign(x, { state: 'closed', reason, vt: null, st: null, updated: now });
  delete s.signals[x.id];
}
const nickOf = (id: string) => (id === 'me' ? 'Ты' : (FRIENDS.find((f) => f.id === id)?.nick ?? id));
const avatarOf = (id: string) => (id === 'me' ? 'traveler' : (FRIENDS.find((f) => f.id === id)?.avatar ?? 'traveler'));
// В моке «я» дружу со всеми из списка, а они — только со мной
const friends = (a: string, b: string) => a !== b && (a === 'me' || b === 'me') && [a, b].every((x) => x === 'me' || FRIENDS.some((f) => f.id === x));
const fail = (code: string, text: string): never => {
  throw new Error(`[${code}] ${text}`);
};
const rnd = () => 'wt_' + Array.from(crypto.getRandomValues(new Uint8Array(24)), (b) => b.toString(16).padStart(2, '0')).join('');
function prefsOf(s: Store, id: string) {
  return s.prefs[id] ?? { mode: 'off' as const, chosen: [], weak: false, liveAt: null };
}
function access(p: Store['prefs'][string], viewer: string, now: number): W.WatchAccess | null {
  if (p.mode === 'off' || !p.liveAt || now - p.liveAt > LIMITS.liveStale) return null;
  if (p.chosen.includes(viewer)) return 'open';
  if (p.mode === 'all') return p.weak ? 'ask' : 'open';
  if (p.mode === 'ask') return 'ask';
  return null;
}
function mine(s: Store, id: string) {
  const x = s.sessions[id];
  if (!x || (x.streamer !== MOCK_ME && x.viewer !== MOCK_ME)) fail('watch_gone', 'Сеанс не найден.');
  return x!;
}

/** Последнее, что лаунчер записал бы для Nexus, — для ручной проверки: __vordaWatch.overlay */
export const mockOverlay: { last: W.WatchOverlay | null } = { last: null };

/** Внутренний флаг, как WATCH_ENABLED на сайте: в моке включается `?watch=1` или localStorage vorda.flags.watch = 1. */
const flagOn = () => {
  try {
    return params.get('watch') === '1' || localStorage.getItem('vorda.flags.watch') === '1';
  } catch {
    return false;
  }
};

export const watchMock: Handlers = {
  watch_prefs_get: () => {
    if (!flagOn()) fail('watch_disabled', 'Раздел не найден.');
    return tx((s) => ({ mode: prefsOf(s, MOCK_ME).mode, chosen: prefsOf(s, MOCK_ME).chosen, weak: prefsOf(s, MOCK_ME).weak }));
  },
  watch_prefs_set: ({ mode, chosen, weak }) =>
    tx((s, now) => {
      const p = prefsOf(s, MOCK_ME);
      const next = { mode, chosen: (chosen ?? p.chosen).filter((id) => friends(MOCK_ME, id)), weak: weak ?? p.weak, liveAt: p.liveAt };
      s.prefs[MOCK_ME] = next;
      for (const x of Object.values(s.sessions)) if (x.streamer === MOCK_ME && x.state !== 'closed' && (mode === 'off' || !access({ ...next, liveAt: now }, x.viewer, now))) close(s, x, 'stopped', now);
      return { mode: next.mode, chosen: next.chosen, weak: next.weak };
    }),
  watch_friends: () =>
    tx((s, now) =>
      Object.entries(s.prefs)
        .filter(([id]) => friends(MOCK_ME, id))
        .map(([id, p]) => ({ id, watch: access(p, MOCK_ME, now) }))
        .filter((x): x is { id: string; watch: W.WatchAccess } => !!x.watch),
    ),
  watch_inbox: () =>
    tx((s, now) => {
      const p = prefsOf(s, MOCK_ME);
      if (p.mode === 'off') return { mode: 'off' as const, sessions: [] };
      s.prefs[MOCK_ME] = { ...p, liveAt: now };
      const sessions = Object.values(s.sessions)
        .filter((x) => x.streamer === MOCK_ME && x.state !== 'closed')
        .map((x) => {
          const item: W.WatchInboxItem = { id: x.id, state: x.state, viewer: { id: x.viewer, nickname: nickOf(x.viewer), avatar: avatarOf(x.viewer) } };
          if (x.state === 'ready' && !x.claimed) {
            x.st = item.token = rnd();
            x.claimed = true;
            x.updated = now;
          }
          return item;
        });
      return { mode: p.mode, sessions, maxViewers: p.weak ? LIMITS.viewersWeak : LIMITS.viewers };
    }),
  watch_start: ({ friendId }) =>
    tx((s, now) => {
      if (!friends(MOCK_ME, friendId)) fail('not_friend', 'Смотреть можно только друзей.');
      const p = prefsOf(s, friendId),
        how = access(p, MOCK_ME, now);
      if (!how) fail('watch_off', 'Друг сейчас не показывает игру.');
      for (const x of Object.values(s.sessions)) if (x.viewer === MOCK_ME && x.state !== 'closed') close(s, x, 'replaced', now);
      const active = Object.values(s.sessions).filter((x) => x.streamer === friendId && x.state !== 'closed').length;
      if (active >= (p.weak ? LIMITS.viewersWeak : LIMITS.viewers)) fail('watch_full', 'У друга уже максимум зрителей.');
      const id = crypto.randomUUID(),
        token = rnd(),
        state: W.WatchState = how === 'open' ? 'ready' : 'asking';
      s.sessions[id] = { id, streamer: friendId, viewer: MOCK_ME, state, reason: null, vt: token, st: null, claimed: false, created: now, updated: now };
      return { id, state, token };
    }),
  watch_session: ({ id }) =>
    tx((s) => {
      const x = mine(s, id);
      return { id, state: x.state, reason: x.reason, role: x.streamer === MOCK_ME ? ('streamer' as const) : ('viewer' as const) };
    }),
  watch_answer: ({ id, accept, always }) =>
    tx((s, now) => {
      const x = mine(s, id);
      if (x.streamer !== MOCK_ME) fail('not_streamer', 'Отвечает только тот, кого смотрят.');
      if (x.state !== 'asking') fail('watch_answered', 'Запрос уже обработан.');
      if (!accept) return close(s, x, 'declined', now);
      const p = prefsOf(s, MOCK_ME);
      if (always && !p.chosen.includes(x.viewer)) s.prefs[MOCK_ME] = { ...p, chosen: [...p.chosen, x.viewer] };
      Object.assign(x, { state: 'ready', updated: now });
    }),
  watch_signal: ({ id, token, kind, data }) =>
    tx((s, now) => {
      const x = mine(s, id);
      if (x.state !== 'ready') fail('watch_gone', 'Показ закончился.');
      if (token !== (x.viewer === MOCK_ME ? x.vt : x.st)) fail('watch_token', 'Сеанс просмотра недействителен.');
      if ((kind === 'offer' && x.streamer !== MOCK_ME) || (kind === 'answer' && x.viewer !== MOCK_ME)) fail('bad_signal', 'Не тот отправитель.');
      if (JSON.stringify(data).length > LIMITS.signalBytes) fail('signal_big', 'Сигнал слишком большой.');
      const list = (s.signals[id] ??= []);
      if (list.length >= LIMITS.signals) fail('signal_limit', 'Слишком много сигналов.');
      list.push({ seq: list.length + 1, from: MOCK_ME, kind, data });
      x.updated = now;
      if (kind === 'bye') close(s, x, x.streamer === MOCK_ME ? 'stopped' : 'left', now);
    }),
  watch_poll: ({ id, token, after }) =>
    tx((s) => {
      const x = mine(s, id);
      if (x.state === 'closed') fail('watch_gone', 'Показ закончился.');
      if (x.state !== 'ready') fail('watch_asking', 'Друг ещё не ответил.');
      if (token !== (x.viewer === MOCK_ME ? x.vt : x.st)) fail('watch_token', 'Сеанс просмотра недействителен.');
      const signals = (s.signals[id] ?? []).filter((g) => g.seq > after && g.from !== MOCK_ME).map((g) => ({ ...g, from: g.from === x.streamer ? ('streamer' as const) : ('viewer' as const) }));
      return { state: x.state, signals };
    }),
  watch_live: ({ id }) =>
    tx((s, now) => {
      const x = mine(s, id);
      if (x.state === 'ready') Object.assign(x, { state: 'live', vt: null, st: null, updated: now });
      delete s.signals[id];
    }),
  watch_stop: ({ id }) =>
    tx((s, now) => {
      const x = mine(s, id);
      close(s, x, x.streamer === MOCK_ME ? 'stopped' : 'left', now);
    }),
  watch_stop_all: () =>
    tx((s, now) => {
      for (const x of Object.values(s.sessions)) if (x.streamer === MOCK_ME) close(s, x, 'stopped', now);
    }),
  // вкладки одной машины соединяются и без STUN (host-кандидаты)
  watch_ice: () => [],
  watch_overlay: (o) => {
    mockOverlay.last = o;
  },
  // имитация FPS игры: ?mockFps=144 — база; во время показа «просаживается» на ?mockFpsDrop процентов
  watch_game_fps: () => {
    const base = Number(params.get('mockFps') ?? 0);
    if (!base) return null;
    const drop = Number(params.get('mockFpsDrop') ?? 0) / 100;
    const live = (mockOverlay.last?.viewers ?? 0) > 0;
    return Math.round(base * (live ? 1 - drop : 1) + (Math.random() - 0.5) * 2);
  },
  watch_keep_awake: () => undefined,
  watch_arm: () => undefined,
  watch_device: () => ({ weak: params.get('mockWeak') === '1', ramMb: 16384, gpu: 'Тестовая видеокарта' }),
};
