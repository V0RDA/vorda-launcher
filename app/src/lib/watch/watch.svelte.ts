// «Смотреть друга» (docs/features/watch.md): состояние на обеих сторонах.
// Стример: пока игра запущена (или включена тестовая картинка) и показ разрешён — раз в 3 с заглядывает в ящик сайта;
// на каждого зрителя — своё P2P-соединение с общим источником видео; лестница качества по FPS игры и getStats;
// файл для Nexus (чип «Тебя смотрят: N», тосты реакций, скрытие ников).
// Зритель: «Смотреть» → сеанс на сайте → ждём ответа (если «по запросу») → P2P → окно просмотра.
import { friendsHub } from '../friends/hub.svelte';
import { call, type AvatarId, type FriendRef, type WatchAccess, type WatchMode, type WatchPrefs } from '../bridge';
import { app } from '../state/app.svelte';
import { toasts } from '../state/toasts.svelte';
import { sleep } from '../state/sleep.svelte';
import { sfx } from '../sound/audio';
import { Governor, LADDER, LAST, median, startStep } from './quality';
import { closeText, emojiOf, Throttle, type Msg, type ReactionCode } from './proto';
import { StreamerPeer, ViewerPeer, type Phase } from './rtc';
import { maskChat, testSource, windowSource, type Source, type SourceKind } from './sources';

const LOCAL = 'vorda.watch.local';
interface Local {
  hideChat: boolean;
  hideNames: boolean;
  /** тестовая картинка вместо окна игры — для проверки без Minecraft */
  test: boolean;
}
const loadLocal = (): Local => {
  const d: Local = { hideChat: true, hideNames: false, test: false };
  try {
    return { ...d, ...JSON.parse(localStorage.getItem(LOCAL) ?? '{}') };
  } catch {
    return d;
  }
};

export interface Viewer {
  sessionId: string;
  id: string;
  nick: string;
  avatar: AvatarId;
  phase: Phase;
  voice: 'off' | 'asked' | 'on';
  peer: StreamerPeer | null;
}
export interface Request {
  sessionId: string;
  id: string;
  nick: string;
  avatar: AvatarId;
}
export interface View {
  friend: FriendRef & { linkGuests?: 'any' | 'licensed' | null };
  sessionId: string | null;
  phase: 'asking' | 'connecting' | 'live' | 'ended';
  text: string | null;
  quality: string | null;
  paused: boolean;
  pausedWhy: string | null;
  mini: boolean;
  stream: MediaStream | null;
  voice: 'off' | 'asked' | 'on' | 'declined';
  micOn: boolean;
  micDenied: boolean;
  stats: { fps: number | null; height: number | null } | null;
}
export interface Flying {
  id: number;
  emoji: string;
  x: number;
}

const avatarOf = (a: unknown): AvatarId => (['traveler', 'knight', 'mage', 'fox', 'creeper', 'ender'].includes(String(a)) ? (a as AvatarId) : 'traveler');
// Пауза циклов ящика и качества. В свёрнутом окне Chromium душит таймеры страницы (до раза в минуту через 5 мин),
// а сообщения от воркера приходят вовремя — иначе друг перестал бы видеть кнопку «Смотреть» посреди игры.
let worker: Worker | null | undefined;
const waiters = new Map<number, () => void>();
let waitId = 0;
function wait(ms: number): Promise<void> {
  if (worker === undefined) {
    try {
      const url = URL.createObjectURL(new Blob(['onmessage=e=>setTimeout(()=>postMessage(e.data[0]),e.data[1])'], { type: 'text/javascript' }));
      worker = new Worker(url);
      URL.revokeObjectURL(url);
      worker.onmessage = (e) => {
        waiters.get(e.data)?.();
        waiters.delete(e.data);
      };
    } catch {
      worker = null;
    }
  }
  return new Promise((r) => {
    if (!worker) return void setTimeout(r, ms);
    const id = ++waitId;
    waiters.set(id, r);
    worker.postMessage([id, ms]);
  });
}
const errText = (e: unknown) => (e instanceof Error ? e.message : String(e)).replace(/^\[[a-z_]+\]\s*/, '');
const errCode = (e: unknown) => /^\[([a-z_]+)\]/.exec(e instanceof Error ? e.message : String(e))?.[1] ?? null;

class Watch {
  /** функция включена сайтом (внутренний флаг WATCH_ENABLED); до ответа сайта — выключена */
  enabled = $state(false);
  prefs = $state<WatchPrefs | null>(null);
  local = $state<Local>(loadLocal());
  weak = $state(false);
  /** друг → можно ли его смотреть (сайт watch/friends) */
  access = $state<Record<string, WatchAccess>>({});

  // --- стример ---
  viewers = $state<Viewer[]>([]);
  requests = $state<Request[]>([]);
  /** зритель пришёл, а окно игры ещё не выбрано: нужен клик (жест) для getDisplayMedia */
  needSource = $state(false);
  quality = $state<string>(LADDER[0].label);
  paused = $state<string | null>(null);
  sourceKind = $state<SourceKind | null>(null);
  #source: Source | null = null;
  #ice: RTCIceServer[] | null = null;
  #gov: Governor | null = null;
  #fpsIdle: number[] = [];
  #reactions: { id: string; nick: string; code: ReactionCode; emoji: string; at: number }[] = [];
  #prev = new Map<string, { frames: number; encodeTotal: number; bytes: number; at: number }>();
  #pausedAt = 0;
  #running = false;

  // --- зритель ---
  view = $state<View | null>(null);
  flying = $state<Flying[]>([]);
  #viewer: ViewerPeer | null = null;
  #react = new Throttle(1500);
  #flyId = 0;

  /** Игра запущена (или включена тестовая картинка) — можно показывать. */
  get canStream() {
    return app.game.state === 'running' || this.local.test;
  }
  get slug() {
    return app.game.state === 'running' ? app.game.slug : null;
  }
  get live() {
    return this.viewers.filter((v) => v.phase === 'connected').length;
  }

  setLocal(p: Partial<Local>) {
    this.local = { ...this.local, ...p };
    try {
      localStorage.setItem(LOCAL, JSON.stringify(this.local));
    } catch {
      /* приватный режим */
    }
  }

  async init() {
    if (this.#running) return;
    this.#running = true;
    // Внутренний флаг до запуска: сайт отвечает «watch_disabled» (WATCH_ENABLED не задан) — функции нет совсем:
    // ни кнопок, ни настроек, ни файлов для Nexus. Сеть недоступна — пробуем ещё раз через минуту.
    let prefs: WatchPrefs | null = null;
    let attempt = 0;
    while (this.#running) {
      try {
        prefs = await call('watch_prefs_get');
        break;
      } catch (e) {
        if (errCode(e) === 'watch_disabled' || /Раздел не найден/.test(String(e))) {
          this.enabled = false;
          this.#running = false;
          return;
        }
        // при старте мост и вход могут быть ещё не готовы — первые повторы быстрые
        await wait([3_000, 10_000][attempt++] ?? 60_000);
      }
    }
    this.enabled = true;
    const device = await call('watch_device').catch(() => ({ weak: false, ramMb: null, gpu: null }));
    this.weak = device.weak;
    this.prefs = prefs;
    // слабый ПК — сайт должен знать: «все друзья» станет «по запросу», зритель один
    if (prefs && prefs.weak !== device.weak) this.prefs = await call('watch_prefs_set', { mode: prefs.mode, weak: device.weak }).catch(() => prefs);
    void this.#inboxLoop();
    void this.#qualityLoop();
    void this.#overlayLoop();
  }

  async setMode(mode: WatchMode, chosen?: string[]) {
    const prev = this.prefs;
    this.prefs = { mode, chosen: chosen ?? prev?.chosen ?? [], weak: this.weak };
    try {
      this.prefs = await call('watch_prefs_set', { mode, chosen: this.prefs.chosen, weak: this.weak });
      if (mode === 'off') this.stopAll(false);
    } catch (e) {
      this.prefs = prev;
      toasts.error('Не сохранилось', errText(e));
    }
  }

  async refreshAccess() {
    if (!this.enabled) return;
    const list = await call('watch_friends').catch(() => null);
    if (list) this.access = Object.fromEntries(list.map((x) => [x.id, x.watch]));
  }

  /* ================= стример ================= */

  async #iceServers() {
    this.#ice ??= await call('watch_ice').catch(() => []);
    return this.#ice;
  }

  async #inboxLoop() {
    while (this.#running) {
      const busy = this.viewers.some((v) => v.phase === 'connecting') || this.requests.length > 0;
      await wait(busy ? 1500 : 3000);
      // пока показ разрешён и игра идёт, ядро не приостанавливает свёрнутый лаунчер (только дрёма)
      const awake = !!this.prefs && this.prefs.mode !== 'off' && app.game.state === 'running';
      if (awake !== this.#awake) {
        this.#awake = awake;
        void call('watch_keep_awake', { on: awake }).catch(() => undefined);
      }
      if (!this.prefs || this.prefs.mode === 'off' || !this.canStream) {
        // игра закрыта или показ выключен — сайту сообщаем: иначе брошенные сеансы держали бы места зрителей (R2-8)
        if (this.viewers.length || this.#source) this.stopAll(true);
        continue;
      }
      let inbox;
      try {
        inbox = await call('watch_inbox');
      } catch {
        continue;
      }
      const seen = new Set(inbox.sessions.map((s) => s.id));
      // запросы «по запросу»
      this.requests = inbox.sessions.filter((s) => s.state === 'asking').map((s) => ({ sessionId: s.id, id: s.viewer.id, nick: s.viewer.nickname, avatar: avatarOf(s.viewer.avatar) }));
      for (const r of this.requests) if (!this.#asked.has(r.sessionId)) this.#announce(r);
      // зритель закрыл сеанс или его закрыл сайт (удалил из друзей, блокировка, выключил показ)
      for (const v of this.viewers) if (!seen.has(v.sessionId)) this.#drop(v.sessionId);
      // новые готовые сеансы: токен приходит один раз
      for (const s of inbox.sessions) {
        if (s.state !== 'ready' || !s.token || this.viewers.some((v) => v.sessionId === s.id)) continue;
        this.viewers = [...this.viewers, { sessionId: s.id, id: s.viewer.id, nick: s.viewer.nickname, avatar: avatarOf(s.viewer.avatar), phase: 'connecting', voice: 'off', peer: null }];
        this.#pending.set(s.id, s.token);
        sfx('notify');
      }
      if (!this.#pending.size) continue;
      try {
        await this.#connectPending();
      } catch (e) {
        // соединение не создалось — не оставляем зрителя навсегда «подключающимся»: сайт закроет сеанс по таймауту
        console.warn('[watch] не удалось начать показ', e);
        for (const v of this.viewers) if (!v.peer && !this.#pending.has(v.sessionId)) this.#drop(v.sessionId);
      }
    }
  }

  #asked = new Set<string>();
  #awake = false;
  #pending = new Map<string, string>();

  #announce(r: Request) {
    this.#asked.add(r.sessionId);
    sfx('notify');
  }

  /** Источник: тестовая картинка или окно игры. Окно — только из клика игрока. */
  async ensureSource(fromClick: boolean): Promise<boolean> {
    if (this.#source) return true;
    try {
      let src: Source;
      if (this.local.test) src = testSource(app.account?.nick ?? 'VORDA');
      else if (fromClick) src = await windowSource();
      else {
        this.needSource = true;
        return false;
      }
      if (this.local.hideChat) src = maskChat(src);
      src.onended = () => {
        // игрок нажал «Прекратить доступ» или окно закрылось — это тоже «остановить»
        toasts.show({ title: 'Показ остановлен', text: 'Окно игры больше не показывается.', icon: 'eye' });
        this.stopAll(true);
      };
      this.#source = src;
      this.sourceKind = src.kind;
      this.needSource = false;
      return true;
    } catch (e) {
      const denied = e instanceof DOMException && (e.name === 'NotAllowedError' || e.name === 'AbortError');
      toasts.error(denied ? 'Окно не выбрано' : 'Не получилось показать окно', denied ? 'Друг не увидит игру, пока ты не выберешь окно Minecraft.' : errText(e));
      return false;
    }
  }

  /** Кнопка «Показать окно игры» на карточке «Тебя ждут» — жест игрока. */
  async pickSource() {
    if (await this.ensureSource(true)) await this.#connectPending();
  }

  async #connectPending() {
    if (!(await this.ensureSource(false))) return;
    const src = this.#source!;
    const track = src.stream.getVideoTracks()[0];
    const ice = await this.#iceServers();
    if (!this.#gov) {
      const base = median(this.#fpsIdle);
      this.#gov = new Governor(startStep(this.weak), base);
      this.quality = LADDER[this.#gov.step].label;
    }
    for (const [sessionId, token] of [...this.#pending]) {
      this.#pending.delete(sessionId);
      const v = this.viewers.find((x) => x.sessionId === sessionId);
      if (!v) continue;
      const peer = new StreamerPeer(sessionId, token, ice, this.#streamerHooks(sessionId), track, src.height, this.#gov.step);
      // канал данных открывается чуть позже соединения: состояние показа (качество, пауза) шлём, когда он готов
      peer.dc.addEventListener('open', () => peer.send({ t: 'state', quality: this.quality, paused: !!this.paused, why: this.paused ?? undefined }));
      this.#patch(sessionId, { peer });
    }
  }

  #streamerHooks(sessionId: string) {
    return {
      phase: (p: Phase) => {
        if (p === 'connected') {
          const v = this.viewers.find((x) => x.sessionId === sessionId);
          if (v) toasts.show({ title: `${v.nick} смотрит твою игру`, text: 'Остановить можно в любой момент — в «Друзьях» или в шапке.', icon: 'eye' });
          this.#patch(sessionId, { phase: p });
          this.#broadcastState();
        } else if (p === 'failed' || p === 'closed') this.#drop(sessionId);
        else this.#patch(sessionId, { phase: p });
      },
      message: (m: Msg) => this.#onViewerMsg(sessionId, m),
      track: (e: RTCTrackEvent) => {
        if (e.track.kind === 'audio') playAudio(sessionId, e.streams[0] ?? new MediaStream([e.track]));
      },
    };
  }

  #patch(sessionId: string, p: Partial<Viewer>) {
    this.viewers = this.viewers.map((v) => (v.sessionId === sessionId ? { ...v, ...p } : v));
  }

  #drop(sessionId: string) {
    const v = this.viewers.find((x) => x.sessionId === sessionId);
    if (!v) return;
    v.peer?.close(false);
    // соединение порвалось или зритель ушёл — закрываем сеанс и на сайте (повторное закрытие сайт игнорирует)
    void call('watch_stop', { id: sessionId }).catch(() => undefined);
    stopAudio(sessionId);
    this.viewers = this.viewers.filter((x) => x.sessionId !== sessionId);
    if (!this.viewers.length) this.#idle();
  }

  /** Зрителей больше нет: источник отпускаем (захват окна стоит денег), лестница начнётся заново. */
  #idle() {
    this.#source?.stop();
    this.#source = null;
    this.sourceKind = null;
    this.#gov = null;
    this.#prev.clear();
    this.paused = null;
    void call('watch_overlay', { slug: this.slug ?? '', viewers: 0, hideNames: false, reactions: [] }).catch(() => undefined);
  }

  #onViewerMsg(sessionId: string, m: Msg) {
    const v = this.viewers.find((x) => x.sessionId === sessionId);
    if (!v) return;
    if (m.t === 'reaction') {
      // ник — из сеанса на сайте, а не из сообщения
      const emoji = emojiOf(m.code);
      this.#reactions = [...this.#reactions.filter((r) => Date.now() - r.at < 10_000), { id: `${sessionId.slice(0, 8)}-${Date.now()}`, nick: v.nick, code: m.code, emoji, at: Date.now() }].slice(-10);
      toasts.show({ title: `${v.nick}: ${emoji}`, icon: 'heart', ms: 2500 });
      void this.#writeOverlay();
    } else if (m.t === 'voice-ask') {
      if (v.voice !== 'off') return;
      this.#patch(sessionId, { voice: 'asked' });
      toasts.show({
        title: `${v.nick} зовёт в голосовой`,
        text: 'Голос пойдёт напрямую, как и картинка.',
        icon: 'phone',
        ms: 15000,
        action: { label: 'Принять', run: () => void this.acceptVoice(sessionId) },
      });
    } else if (m.t === 'voice-off') {
      v.peer?.stopVoice();
      stopAudio(sessionId);
      this.#patch(sessionId, { voice: 'off' });
    }
  }

  async acceptVoice(sessionId: string) {
    const v = this.viewers.find((x) => x.sessionId === sessionId);
    if (!v?.peer) return;
    const mic = await v.peer.startVoice();
    v.peer.send({ t: 'voice-ok' });
    this.#patch(sessionId, { voice: 'on' });
    if (!mic) toasts.show({ title: 'Микрофон недоступен', text: `Ты слышишь ${v.nick}, а он тебя — нет. Проверь микрофон в Windows.`, icon: 'mute' });
  }

  declineVoice(sessionId: string) {
    const v = this.viewers.find((x) => x.sessionId === sessionId);
    v?.peer?.send({ t: 'voice-no' });
    this.#patch(sessionId, { voice: 'off' });
  }

  async answer(r: Request, accept: boolean, always = false) {
    this.requests = this.requests.filter((x) => x.sessionId !== r.sessionId);
    // «Разрешить» — это клик: сразу выбираем окно игры, пока у браузера есть жест
    if (accept && !(await this.ensureSource(true))) accept = false;
    await call('watch_answer', { id: r.sessionId, accept, always }).catch((e) => toasts.error('Не получилось ответить', errText(e)));
    if (accept && always && this.prefs) this.prefs = { ...this.prefs, chosen: [...new Set([...this.prefs.chosen, r.id])] };
  }

  kick(sessionId: string) {
    const v = this.viewers.find((x) => x.sessionId === sessionId);
    v?.peer?.close(true);
    if (!v?.peer) void call('watch_stop', { id: sessionId }).catch(() => undefined);
    this.#drop(sessionId);
  }

  /** «Остановить»: всё закрывается локально сразу, сайт узнаёт следом — остановка от него не зависит. */
  stopAll(tellSite = true) {
    for (const v of this.viewers) {
      v.peer?.close(false);
      stopAudio(v.sessionId);
    }
    this.viewers = [];
    this.requests = [];
    this.#pending.clear();
    this.needSource = false;
    this.#idle();
    if (tellSite) void call('watch_stop_all').catch(() => undefined);
  }

  #broadcastState() {
    for (const v of this.viewers) v.peer?.send({ t: 'state', quality: this.quality, paused: !!this.paused, why: this.paused ?? undefined });
  }

  async #qualityLoop() {
    while (this.#running) {
      await wait(2000);
      const slug = this.slug;
      const fps = slug ? await call('watch_game_fps', { slug }).catch(() => null) : null;
      const peers = this.viewers.map((v) => v.peer).filter((p): p is StreamerPeer => !!p && p.connected);
      if (!peers.length) {
        // база FPS — до начала показа, медиана последних ~10 с
        if (fps) this.#fpsIdle = [...this.#fpsIdle.slice(-4), fps];
        continue;
      }
      const gov = this.#gov;
      const src = this.#source;
      if (!gov || !src) continue;
      // худший зритель решает за всех: один источник, одна ступень
      let loss = 0,
        limit: 'none' | 'cpu' | 'bandwidth' | 'other' = 'none',
        encodeMs: number | null = null;
      for (const p of peers) {
        const s = await p.sample().catch(() => null);
        if (!s) continue;
        loss = Math.max(loss, s.loss);
        if (s.limit === 'cpu' || (s.limit === 'bandwidth' && limit !== 'cpu')) limit = s.limit;
        const prev = this.#prev.get(p.id);
        if (prev && s.frames > prev.frames) encodeMs = Math.max(encodeMs ?? 0, ((s.encodeTotal - prev.encodeTotal) * 1000) / (s.frames - prev.frames));
        this.#prev.set(p.id, { frames: s.frames, encodeTotal: s.encodeTotal, bytes: s.bytes, at: s.at });
      }
      const v = gov.push({ at: Date.now(), gameFps: fps, loss, limit, encodeMs });
      if (v.kind === 'down' || v.kind === 'up') {
        this.quality = LADDER[gov.step].label;
        for (const p of peers) await p.setQuality(gov.step, src.height);
        this.#broadcastState();
      } else if (v.kind === 'pause' && !this.paused) {
        this.paused = 'Игре не хватает мощности — показ на паузе';
        this.#pausedAt = Date.now();
        src.stream.getVideoTracks().forEach((t) => (t.enabled = false));
        this.#broadcastState();
      }
      // через 30 с паузы пробуем снова на самой лёгкой ступени
      if (this.paused && Date.now() - this.#pausedAt > 30_000) {
        this.paused = null;
        gov.step = LAST;
        src.stream.getVideoTracks().forEach((t) => (t.enabled = true));
        this.#broadcastState();
      }
    }
  }

  async #writeOverlay() {
    const slug = this.slug;
    if (!slug) return;
    const now = Date.now();
    await call('watch_overlay', {
      slug,
      viewers: this.live,
      hideNames: this.local.hideNames,
      reactions: this.#reactions.filter((r) => now - r.at < 10_000).map(({ id, nick, code, emoji }) => ({ id, nick, code, emoji })),
    }).catch(() => undefined);
  }

  /** Файл для Nexus живёт 6 с (until), обновляем каждые 2 с, пока кто-то смотрит. */
  async #overlayLoop() {
    while (this.#running) {
      await wait(2000);
      if (this.live > 0) await this.#writeOverlay();
    }
  }

  /* ================= зритель ================= */

  async openWatch(friend: View['friend']) {
    if (this.view && this.view.friend.id === friend.id && this.view.phase !== 'ended') {
      this.view = { ...this.view, mini: false };
      return;
    }
    this.closeView();
    this.view = { friend, sessionId: null, phase: 'connecting', text: null, quality: null, paused: false, pausedWhy: null, mini: false, stream: null, voice: 'off', micOn: true, micDenied: false, stats: null };
    sfx('open');
    let s;
    try {
      s = await call('watch_start', { friendId: friend.id });
    } catch (e) {
      const code = errCode(e);
      if (code === 'watch_off') delete this.access[friend.id];
      return this.#end(errText(e));
    }
    if (!this.view || this.view.friend.id !== friend.id) return void call('watch_stop', { id: s.id }).catch(() => undefined);
    this.view = { ...this.view, sessionId: s.id, phase: s.state === 'asking' ? 'asking' : 'connecting' };
    // «по запросу»: ждём ответа друга до минуты
    if (s.state === 'asking') {
      const t0 = Date.now();
      while (this.view?.sessionId === s.id && Date.now() - t0 < 65_000) {
        await wait(1500);
        const r = await call('watch_session', { id: s.id }).catch(() => null);
        if (!r || this.view?.sessionId !== s.id) return;
        if (r.state === 'ready') break;
        if (r.state === 'closed') return this.#end(closeText(r.reason));
      }
      if (this.view?.sessionId !== s.id) return;
      if (this.view.phase === 'asking') this.view = { ...this.view, phase: 'connecting' };
    }
    const ice = await this.#iceServers();
    if (this.view?.sessionId !== s.id) return;
    this.#viewer = new ViewerPeer(s.id, s.token, ice, {
      phase: (p, why) => {
        if (this.view?.sessionId !== s.id) return;
        if (p === 'connected') {
          this.view = { ...this.view, phase: 'live' };
          void this.#viewerStats(s.id);
        } else if (p === 'failed' || p === 'closed') this.#end(closeText(why === 'p2p' ? 'p2p' : why === 'gone' ? 'stopped' : (why ?? 'stopped')));
      },
      message: (m) => this.#onStreamerMsg(s.id, m),
      track: (e) => {
        if (this.view?.sessionId !== s.id) return;
        if (e.track.kind === 'video') this.view = { ...this.view, stream: e.streams[0] ?? new MediaStream([e.track]) };
        // звук стримера — только в голосовом, о котором зритель сам попросил
        else if (this.#viewer?.voiceWanted) playAudio(s.id, e.streams[0] ?? new MediaStream([e.track]));
      },
    });
  }

  async #viewerStats(id: string) {
    while (this.view?.sessionId === id && this.view.phase === 'live' && this.#viewer) {
      const s = await this.#viewer.sample().catch(() => null);
      if (s && this.view?.sessionId === id) this.view = { ...this.view, stats: { fps: s.fps, height: s.height } };
      // смотреть — это не простой: лаунчер не засыпает посреди показа
      sleep.poke();
      await wait(2000);
    }
  }

  #onStreamerMsg(id: string, m: Msg) {
    if (this.view?.sessionId !== id) return;
    if (m.t === 'state') this.view = { ...this.view, quality: m.quality, paused: m.paused, pausedWhy: m.why ?? null };
    // «голос включён» без просьбы зрителя — игнорируем
    else if (m.t === 'voice-ok' && !this.#viewer?.voiceWanted) return;
    else if (m.t === 'voice-ok') this.view = { ...this.view, voice: 'on', micDenied: this.#viewer?.micDenied ?? false };
    else if (m.t === 'voice-no') {
      if (this.#viewer) this.#viewer.voiceWanted = false;
      this.view = { ...this.view, voice: 'declined' };
    }
  }

  #end(text: string) {
    if (!this.view) return;
    if (this.view.sessionId) {
      stopAudio(this.view.sessionId);
      void call('watch_stop', { id: this.view.sessionId }).catch(() => undefined);
    }
    this.#viewer?.close(false);
    this.#viewer = null;
    this.view = { ...this.view, phase: 'ended', text, stream: null };
  }

  closeView() {
    if (!this.view) return;
    const id = this.view.sessionId;
    if (this.#viewer) this.#viewer.close(true);
    else if (id) void call('watch_stop', { id }).catch(() => undefined);
    if (id) stopAudio(id);
    this.#viewer = null;
    this.view = null;
  }

  toggleMini() {
    if (this.view) this.view = { ...this.view, mini: !this.view.mini };
  }

  react(code: ReactionCode) {
    if (!this.#viewer || this.view?.phase !== 'live' || !this.#react.take(Date.now())) return false;
    this.#viewer.send({ t: 'reaction', code });
    const f = { id: ++this.#flyId, emoji: emojiOf(code), x: 10 + Math.random() * 80 };
    this.flying = [...this.flying.slice(-8), f];
    setTimeout(() => (this.flying = this.flying.filter((x) => x.id !== f.id)), 2200);
    return true;
  }

  askVoice() {
    if (!this.#viewer || !this.view || this.view.phase !== 'live') return;
    if (this.view.voice === 'on') {
      // повторное нажатие — выключить голос
      this.#viewer.send({ t: 'voice-off' });
      this.#viewer.voiceWanted = false;
      this.#viewer.stopVoice();
      if (this.view.sessionId) stopAudio(this.view.sessionId);
      this.view = { ...this.view, voice: 'off' };
      return;
    }
    // согласие на микрофон — только этот клик (аудит R2-3)
    this.#viewer.voiceWanted = true;
    this.#viewer.send({ t: 'voice-ask' });
    this.view = { ...this.view, voice: 'asked' };
  }

  toggleMic() {
    if (!this.view || this.view.voice !== 'on') return;
    const on = !this.view.micOn;
    this.#viewer?.setMic(on);
    this.view = { ...this.view, micOn: on };
  }

  /** 04.12 (правило владельца): к другу в мир — только по приглашению: просим его позвать */
  join() {
    const f = this.view?.friend;
    if (!f) return;
    void friendsHub.askInvite(f);
  }
}

/* Голос: по <audio> на сеанс, вне компонентов — живёт, пока идёт разговор, даже если окно свернули. */
const audios = new Map<string, HTMLAudioElement>();
function playAudio(id: string, stream: MediaStream) {
  let el = audios.get(id);
  if (!el) {
    el = new Audio();
    el.autoplay = true;
    audios.set(id, el);
  }
  el.srcObject = stream;
  void el.play().catch(() => undefined);
}
function stopAudio(id: string) {
  const el = audios.get(id);
  if (!el) return;
  el.srcObject = null;
  audios.delete(id);
}

export const watch = new Watch();
if (import.meta.env.DEV && typeof window !== 'undefined') Object.assign(window, { __vordaWatch: watch });

/** Открыть просмотр друга из списка друзей. */
export const openWatch = (f: View['friend']) => watch.openWatch(f);
