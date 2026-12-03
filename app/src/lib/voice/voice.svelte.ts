// Голосовой чат с друзьями и в пати (docs/features/voice.md): одно состояние на весь лаунчер.
// Без звонка — раз в 5 с спрашиваем сайт «мне звонят?» (только когда вошёл в аккаунт). В комнате — опрос 0,9–2,5 с:
// сигналы WebRTC, состав, «микрофон выключен». Звук — P2P (или TURN), сайт видит только сигналинг.
// Мод получает снимок раз в секунду (voice_overlay) и шлёт команды (vorda:voice:control): ответить, микрофон, PTT.
import { app } from '../state/app.svelte';
import { toasts } from '../state/toasts.svelte';
import { keepAwake } from '../state/awake';
import { sfx } from '../sound/audio';
import { AudioHub, MicError, callTone } from './audio';
import { voiceApi, VoiceError, type Control, type Member, type Ring, type Room } from './api';
import { cleanSettings, clampVolume, overlaySnapshot, peerTitle, pollDelay, transmitting, Vad, type Settings } from './engine';
import { VoicePeer, type Phase } from './rtc';

const KEY = 'vorda.voice.settings';
const loadSettings = (): Settings => {
  try {
    return cleanSettings(JSON.parse(localStorage.getItem(KEY) ?? '{}'));
  } catch {
    return cleanSettings({});
  }
};

class VoiceState {
  settings = $state<Settings>(loadSettings());
  room = $state.raw<Room | null>(null);
  rings = $state.raw<Ring[]>([]);
  /** Кто сейчас говорит (id → да), включая меня */
  speaking = $state<Record<string, boolean>>({});
  phases = $state<Record<string, Phase>>({});
  muted = $state(false);
  deaf = $state(false);
  pttDown = $state(false);
  /** Звук сейчас уходит собеседникам */
  talking = $state(false);
  micDb = $state(-100);
  micError = $state<string | null>(null);
  busy = $state(false);
  startedAt = $state<number | null>(null);
  /** Окно голосового свёрнуто в маленькую плашку */
  compact = $state(false);
  /** Сайт включил голос (VOICE_ENABLED). Нет — voice/* отвечает 404: голос нигде не показываем, перепроверяем раз в 10 мин. */
  available = $state(true);
  #checkedAt = 0;
  #relayWarned = false;
  /** Моя метка входа в комнату: сайт меняет её, когда я вернулся после обрыва — соединения пересоздаются. */
  #myJoinedAt: string | null = null;
  #joinedIds = new Set<string>();
  #endedSeen = new Set<string>();
  #backOffered = new Set<string>();
  #ringToneAt = 0;
  /** Игрок сам нажал «Выйти» — на 410 не пытаемся вернуться. */
  #leaving = false;

  #token: string | null = null;
  #after = 0;
  #hub: AudioHub | null = null;
  #track: MediaStreamTrack | null = null;
  #peers = new Map<string, { peer: VoicePeer; joinedAt: string | null }>();
  #ice: RTCIceServer[] | null = null;
  #vad = new Vad();
  #loop = false;
  #meter: ReturnType<typeof setInterval> | null = null;
  #overlayAt = 0;
  /** Отписка от команд мода — живёт всё время работы лаунчера (одна подписка на приложение). */
  unlisten: (() => void) | null = null;
  #lastRingIds = new Set<string>();

  get meId() {
    return app.account?.id ?? null;
  }
  get inRoom() {
    return !!this.room && !!this.#token;
  }
  /** Собеседники (без меня), в порядке комнаты */
  get others(): Member[] {
    return (this.room?.members ?? []).filter((m) => m.id !== this.meId);
  }
  get title() {
    return peerTitle(this.others.map((m) => m.nickname));
  }
  get phase(): 'idle' | 'ringing' | 'calling' | 'connected' {
    if (this.inRoom) return this.others.some((m) => m.state === 'joined') ? 'connected' : 'calling';
    return this.rings.length ? 'ringing' : 'idle';
  }

  /** Запуск (App.svelte): слушаем мод и начинаем спрашивать сайт про звонки. */
  async init() {
    if (this.#loop) return;
    this.#loop = true;
    this.unlisten = await voiceApi.listen((c) => void this.#control(c));
    window.addEventListener('keydown', this.#keydown);
    window.addEventListener('keyup', this.#keyup);
    window.addEventListener('blur', this.#blur);
    void this.#run();
  }

  saveSettings(patch: Partial<Settings>) {
    const before = this.settings;
    this.settings = cleanSettings({ ...before, ...patch });
    localStorage.setItem(KEY, JSON.stringify(this.settings));
    this.#vad.thresholdDb = this.settings.gateDb;
    this.#hub?.setMicGain(this.settings.micGain);
    if (patch.outputId !== undefined) void this.#hub?.setOutput(this.settings.outputId);
    if (patch.volume !== undefined) this.#hub?.setMaster(this.settings.volume);
    // смена микрофона или обработки звука — пересоздать поток и заменить дорожку во всех соединениях
    if (this.inRoom && (['inputId', 'noiseSuppression', 'echoCancellation', 'autoGain'] as const).some((k) => k in patch && patch[k] !== before[k])) void this.#reopenMic();
  }

  setVolume(id: string, v: number) {
    const volume = clampVolume(v);
    this.saveSettings({ volumes: { ...this.settings.volumes, [id]: volume } });
    this.#hub?.setVolume(id, volume);
  }
  volumeOf(id: string) {
    return this.settings.volumes[id] ?? 100;
  }

  // ---------------------------------------------------------------- действия игрока

  async call(friendIds: string[], fromGame = false) {
    if (!this.available) {
      toasts.show({ title: 'Голосовой скоро', text: 'Звонки друзьям включатся вместе с обновлением сайта VORDA.', icon: 'phone' });
      return;
    }
    if (!app.account) {
      toasts.error('Войди в аккаунт VORDA', 'Голосовой — между аккаунтами VORDA: войди в Настройках → Аккаунт.');
      return;
    }
    if (this.busy) return;
    this.busy = true;
    try {
      if (this.inRoom && this.room?.kind === 'call') {
        for (const id of friendIds) await voiceApi.invite(this.room.id, id);
        toasts.ok('Зовём в голосовой', 'Друг увидит звонок в лаунчере и в игре.');
        return;
      }
      // 29.11 (владелец: «долго подключаются»): микрофон, комната и ICE-серверы — параллельно, а не по очереди
      const [, r] = await Promise.all([this.#prepareMic(), voiceApi.call(friendIds), this.#prefetchIce()]);
      await this.#enter(r.room, r.token, fromGame);
      sfx('open');
    } catch (e) {
      this.#fail(e);
    } finally {
      this.busy = false;
    }
  }

  async joinLobby(lobbyId: string) {
    if (this.busy) return;
    this.busy = true;
    try {
      const [, r] = await Promise.all([this.#prepareMic(), voiceApi.lobby(lobbyId), this.#prefetchIce()]);
      await this.#enter(r.room, r.token);
      sfx('ready');
    } catch (e) {
      this.#fail(e);
    } finally {
      this.busy = false;
    }
  }

  async answer(ring: Ring, accept: boolean, fromGame = false) {
    this.rings = this.rings.filter((r) => r.roomId !== ring.roomId);
    if (!accept) {
      void voiceApi.answer(ring.roomId, false).catch(() => undefined);
      sfx('close');
      return;
    }
    if (this.busy) return;
    this.busy = true;
    try {
      if (this.inRoom) await this.leave(true);
      const [, r] = await Promise.all([this.#prepareMic(), voiceApi.answer(ring.roomId, true), this.#prefetchIce()]);
      if (r.room && r.token) await this.#enter(r.room, r.token, fromGame);
      sfx('ready');
    } catch (e) {
      this.#fail(e);
    } finally {
      this.busy = false;
    }
  }

  toggleMute() {
    this.muted = !this.muted;
    sfx(this.muted ? 'off' : 'on');
    this.#applySending();
  }
  toggleDeaf() {
    this.deaf = !this.deaf;
    // «Выключить звук» выключает и микрофон, как везде
    if (this.deaf) this.muted = true;
    this.#hub?.setDeaf(this.deaf);
    sfx(this.deaf ? 'off' : 'on');
    this.#applySending();
  }
  ptt(down: boolean) {
    if (this.pttDown === down) return;
    this.pttDown = down;
    this.#applySending();
  }

  async leave(quiet = false) {
    this.#leaving = true;
    const room = this.room;
    this.#token = null;
    this.room = null;
    this.startedAt = null;
    for (const { peer } of this.#peers.values()) peer.close();
    this.#peers.clear();
    this.phases = {};
    this.speaking = {};
    this.#hub?.close();
    this.#hub = null;
    this.#track = null;
    this.talking = false;
    this.pttDown = false;
    if (this.#meter) clearInterval(this.#meter);
    this.#meter = null;
    void voiceApi.armMic(false);
    void keepAwake('voice', false);
    void voiceApi.overlay({ status: 'idle' });
    this.#myJoinedAt = null;
    this.#joinedIds.clear();
    if (room) await voiceApi.leave(room.id).catch(() => undefined);
    if (!quiet) callTone('end');
  }

  /** Проверка микрофона в настройках: включает микрофон без комнаты, показывает уровень. */
  async testMic(on: boolean) {
    if (!on) {
      if (!this.inRoom) {
        this.#hub?.close();
        this.#hub = null;
        if (this.#meter) clearInterval(this.#meter);
        this.#meter = null;
        void voiceApi.armMic(false);
        this.micDb = -100;
      }
      return;
    }
    try {
      await this.#prepareMic();
      this.#startMeter();
    } catch (e) {
      this.#fail(e);
    }
  }

  // ---------------------------------------------------------------- внутреннее

  async #prepareMic() {
    this.micError = null;
    await voiceApi.armMic(true);
    if (!this.#hub) this.#hub = new AudioHub();
    await this.#hub.resume();
    void this.#hub.setOutput(this.settings.outputId);
    this.#hub.setMaster(this.settings.volume);
    if (!this.#hub.micOn) this.#track = await this.#hub.openMic(this.settings);
  }

  async #reopenMic() {
    if (!this.#hub) return;
    try {
      this.#track = await this.#hub.openMic(this.settings);
      for (const { peer } of this.#peers.values()) {
        await peer.setTrack(this.#track);
      }
      this.#applySending();
    } catch (e) {
      this.#fail(e);
    }
  }

  /**
   * fromGame — звонок начат или принят командой из игры (мост call). Любой мод сборки может слать эти команды
   * (аудит G28-7), поэтому микрофон тогда выключен: включить его — кнопкой в лаунчере или в оверлее VORDA Nexus.
   */
  async #enter(room: Room, token: string, fromGame = false) {
    this.#token = token;
    this.#after = 0;
    this.room = room;
    this.startedAt = Date.now();
    this.muted = fromGame;
    if (fromGame) toasts.show({ title: 'Голосовой из игры', text: 'Микрофон пока выключен — включи его в оверлее VORDA Nexus или здесь.', icon: 'phone' });
    this.deaf = false;
    this.#hub?.setDeaf(false);
    this.#myJoinedAt = room.members.find((m) => m.id === this.meId)?.joinedAt ?? null;
    this.#joinedIds = new Set(room.members.filter((m) => m.state === 'joined' && m.id !== this.meId).map((m) => m.id));
    this.#leaving = false;
    this.#ice ??= await voiceApi.ice();
    void keepAwake('voice', true);
    this.#startMeter();
    this.#reconcile(room);
    // сразу спросить сайт о сигналах, не дожидаясь следующего круга опроса
    this.#nudge();
  }

  /** ICE-серверы заранее (их выдаёт сайт); ошибка не мешает — #enter спросит ещё раз. */
  async #prefetchIce() {
    if (!this.#ice) this.#ice = await voiceApi.ice().catch(() => null) ?? null;
  }

  #wake: (() => void) | null = null;
  /** Разбудить цикл опроса сейчас (вход в комнату, ответ на звонок, отправка сигнала). */
  #nudge() {
    const w = this.#wake;
    this.#wake = null;
    w?.();
  }
  #sleep(ms: number) {
    return new Promise<void>((resolve) => {
      const t = setTimeout(() => { this.#wake = null; resolve(); }, ms);
      this.#wake = () => { clearTimeout(t); resolve(); };
    });
  }

  #startMeter() {
    if (this.#meter) return;
    this.#vad.thresholdDb = this.settings.gateDb;
    // 60 мс: «кто говорит» и ворота микрофона. Это дёшево: 512 отсчётов на человека.
    this.#meter = setInterval(() => {
      const hub = this.#hub;
      if (!hub) return;
      const now = performance.now();
      this.micDb = hub.micDb();
      this.#vad.push(this.micDb, now);
      this.#applySending();
      if (!this.inRoom) return;
      const next: Record<string, boolean> = {};
      if (this.meId) next[this.meId] = this.talking;
      for (const m of this.others) next[m.id] = !m.muted && !this.deaf && hub.peerDb(m.id) > -55;
      if (Object.keys(next).some((k) => next[k] !== this.speaking[k]) || Object.keys(next).length !== Object.keys(this.speaking).length) this.speaking = next;
      if (now - this.#overlayAt > 1000) this.#pushOverlay();
    }, 60);
  }

  #applySending() {
    const on = this.inRoom && transmitting({ muted: this.muted, mode: this.settings.mode, pttDown: this.pttDown, speaking: this.#vad.speaking });
    this.talking = on;
    this.#hub?.setSending(on);
  }

  #pushOverlay() {
    this.#overlayAt = performance.now();
    const phase = this.phase;
    const ring = this.rings[0];
    void voiceApi.overlay(
      overlaySnapshot({
        phase,
        peer: phase === 'ringing' && ring ? ring.from.nickname : this.title,
        muted: this.muted,
        deaf: this.deaf,
        ptt: this.settings.mode === 'ptt',
        talking: this.talking,
        startedAt: this.startedAt,
        meId: this.meId,
        members: (this.room?.members ?? []).map((m) => ({ id: m.id, nickname: m.nickname, state: m.state, muted: m.muted, speaking: !!this.speaking[m.id] })),
      }),
    );
  }

  /** Соединения по составу комнаты: новые — создать, ушедшие (или перезашедшие) — закрыть. */
  #reconcile(room: Room) {
    const me = this.meId;
    if (!me || !this.#track || !this.#ice) return;
    const joined = new Map(room.members.filter((m) => m.state === 'joined' && m.id !== me).map((m) => [m.id, m]));
    for (const [id, p] of this.#peers) {
      const m = joined.get(id);
      if (!m || m.joinedAt !== p.joinedAt) {
        p.peer.close();
        this.#peers.delete(id);
        this.#hub?.removePeer(id);
        const { [id]: _, ...rest } = this.phases;
        this.phases = rest;
      }
    }
    for (const m of joined.values()) {
      if (this.#peers.has(m.id)) continue;
      const roomId = room.id;
      // Незнакомец (лобби, друг друга): только через TURN. Нет TURN у сайта — соединиться нельзя, честно говорим.
      const relay = m.relay === true;
      if (relay && !this.#ice.some((s) => (Array.isArray(s.urls) ? s.urls : [s.urls]).some((u) => /^turns?:/.test(u)))) {
        this.phases = { ...this.phases, [m.id]: 'failed' };
        if (!this.#relayWarned) {
          this.#relayWarned = true;
          toasts.error('Не соединиться', `С ${m.nickname} — только через сервер-посредник VORDA, а он сейчас недоступен.`);
        }
        continue;
      }
      const peer = new VoicePeer(me, m.id, this.#ice, this.#track, {
        signal: async (kind, data) => {
          if (this.#token && this.room?.id === roomId) await voiceApi.signal(roomId, this.#token, m.id, kind, data);
        },
        track: (stream) => this.#hub?.addPeer(m.id, stream, this.volumeOf(m.id)),
        phase: (p) => {
          this.phases = { ...this.phases, [m.id]: p };
          if (p === 'connected') sfx('notify', true);
        },
      }, relay);
      this.#peers.set(m.id, { peer, joinedAt: m.joinedAt });
      void peer.start().catch(() => undefined);
    }
  }

  async #run() {
    while (this.#loop) {
      const negotiating = [...this.#peers.values()].some(({ peer }) => peer.phase !== 'connected');
      await this.#sleep(pollDelay({ inRoom: this.inRoom, negotiating, ringing: this.rings.length > 0, hidden: document.hidden }));
      // Свёрнутый лаунчер не засыпает, пока идёт разговор, и — если игрок разрешил — пока идёт игра (звонок дойдёт до мода).
      void keepAwake('voice', this.inRoom || (this.available && this.settings.ringInGame && !!app.account && app.game.state === 'running'));
      if (!app.account) {
        if (this.inRoom) await this.leave(true);
        this.rings = [];
        continue;
      }
      if (!this.available && Date.now() - this.#checkedAt < 600_000) continue;
      try {
        if (this.inRoom && this.room && this.#token) await this.#pollRoom(this.room.id, this.#token);
        else await this.#pollState();
      } catch (e) {
        if (e instanceof VoiceError && (e.status === 410 || e.status === 404 || e.code === 'voice_token')) {
          // Связь пропадала дольше, чем ждёт сайт, или токен устарел — пробуем вернуться в ту же комнату
          const room = this.room;
          if (this.inRoom && room && !this.#leaving && (await this.#rejoin(room.id, true))) continue;
          if (this.inRoom) {
            toasts.show({ title: 'Голосовой закончился', text: e.message, icon: 'phone' });
            await this.leave();
          }
        }
        // сеть пропала — попробуем на следующем круге
      }
    }
  }

  async #pollState() {
    this.#checkedAt = Date.now();
    let s: Awaited<ReturnType<typeof voiceApi.state>>;
    try {
      s = await voiceApi.state();
    } catch (e) {
      // «Раздел не найден» — голос выключен на сайте (VOICE_ENABLED); сеть пропала — это не он
      if (e instanceof VoiceError && e.status === 404) this.available = false;
      throw e;
    }
    this.available = true;
    for (const b of s.back ?? []) {
      if (this.#backOffered.has(b.roomId) || this.inRoom) continue;
      this.#backOffered.add(b.roomId);
      toasts.show({
        title: 'Связь с голосовым прервалась',
        text: 'Комната ещё ждёт тебя несколько минут.',
        icon: 'phone',
        action: { label: 'Вернуться', run: () => void this.#rejoin(b.roomId, false) },
      });
    }
    const fresh = s.rings.filter((r) => !this.#lastRingIds.has(r.roomId));
    this.rings = s.rings;
    this.#lastRingIds = new Set(s.rings.map((r) => r.roomId));
    // Мелодия входящего — как в старом лаунчере, повторяется, пока звонят (до 45 с, сайт сам гасит звонок)
    if (this.rings.length && this.settings.ringSound && Date.now() - this.#ringToneAt > 2500) {
      this.#ringToneAt = Date.now();
      callTone('ring');
    }
    for (const r of fresh) {
      void flashWindow();
      toasts.show({
        title: `${r.from.nickname} зовёт в голосовой`,
        text: r.inside > 1 ? `Там уже ${r.inside}.` : 'Ответить можно и из игры.',
        icon: 'phone',
        action: { label: 'Ответить', run: () => void this.answer(r, true) },
      });
    }
    if (this.rings.length || fresh.length) this.#pushOverlay();
  }

  /** Вернуться в комнату после обрыва. silent — само, без тостов об ошибке. */
  async #rejoin(roomId: string, silent: boolean): Promise<boolean> {
    try {
      if (!silent) await this.#prepareMic();
      const r = await voiceApi.rejoin(roomId);
      if (!this.#hub || !this.#track) await this.#prepareMic();
      for (const { peer } of this.#peers.values()) peer.close();
      for (const id of this.#peers.keys()) this.#hub?.removePeer(id);
      this.#peers.clear();
      await this.#enter(r.room, r.token);
      toasts.show({ title: 'Связь восстановлена', text: 'Ты снова в голосовом.', icon: 'phone' });
      return true;
    } catch (e) {
      if (!silent) this.#fail(e);
      return false;
    }
  }

  /** Кто вошёл, вышел, отклонил или не ответил — мелодия и понятная надпись (как в старом лаунчере). */
  #notice(room: Room) {
    const now = new Set(room.members.filter((m) => m.state === 'joined' && m.id !== this.meId).map((m) => m.id));
    if ([...now].some((id) => !this.#joinedIds.has(id))) callTone('join');
    else if ([...this.#joinedIds].some((id) => !now.has(id))) callTone('leave');
    this.#joinedIds = now;
    for (const e of room.ended ?? []) {
      const key = room.id + ':' + e.id + ':' + e.state;
      if (this.#endedSeen.has(key)) continue;
      this.#endedSeen.add(key);
      toasts.show({ title: e.state === 'declined' ? `${e.nickname} отклонил звонок` : `${e.nickname} не ответил`, icon: 'phone' });
    }
  }

  async #pollRoom(roomId: string, token: string) {
    const r = await voiceApi.poll(roomId, token, this.#after, this.muted);
    if (this.room?.id !== roomId) return;
    this.room = r.room;
    const mine = r.room.members.find((m) => m.id === this.meId)?.joinedAt ?? null;
    if (this.#myJoinedAt && mine && mine !== this.#myJoinedAt) {
      // сайт вернул меня после обрыва — у остальных я «новый», пересоздаём все соединения
      for (const { peer } of this.#peers.values()) peer.close();
      for (const id of this.#peers.keys()) this.#hub?.removePeer(id);
      this.#peers.clear();
      toasts.show({ title: 'Связь восстановлена', text: 'Ты снова в голосовом.', icon: 'phone' });
    }
    this.#myJoinedAt = mine;
    this.#notice(r.room);
    this.#reconcile(r.room);
    for (const sig of r.signals) {
      this.#after = Math.max(this.#after, sig.seq);
      await this.#peers.get(sig.from)?.peer.onSignal(sig.kind, sig.data).catch(() => undefined);
    }
    // звонок, где все ушли, сайт закрывает сам; здесь — понятная надпись
    if (r.room.kind === 'call' && !r.room.members.some((m) => m.id !== this.meId)) {
      toasts.show({ title: 'Голосовой закончился', text: r.room.ended?.length ? 'Никто не ответил.' : 'Собеседники вышли.', icon: 'phone' });
      await this.leave();
    }
  }

  async #control(c: Control) {
    if (c.action === 'ptt') return this.ptt(c.down);
    if (c.action === 'mute') return this.toggleMute();
    if (c.action === 'deafen') return this.toggleDeaf();
    if (c.action === 'hangup') return this.leave();
    if (c.action === 'accept' && this.rings[0]) return this.answer(this.rings[0], true, true);
    if (c.action === 'decline' && this.rings[0]) return this.answer(this.rings[0], false);
    if (c.action === 'start') return this.call([c.userId], true);
  }

  #fail(e: unknown) {
    const text = e instanceof MicError || e instanceof VoiceError || e instanceof Error ? e.message : 'Не получилось — попробуй ещё раз.';
    if (e instanceof MicError) this.micError = text;
    toasts.error('Голосовой', text);
    if (!this.inRoom) {
      this.#hub?.close();
      this.#hub = null;
    }
  }

  // клавиша push-to-talk в окне лаунчера (в игре — клавиша мода через мост)
  #keydown = (e: KeyboardEvent) => {
    if (this.settings.mode !== 'ptt' || e.code !== this.settings.pttKey || e.repeat || !this.inRoom) return;
    const t = e.target as HTMLElement | null;
    if (t && (t.tagName === 'INPUT' || t.tagName === 'TEXTAREA' || t.isContentEditable)) return;
    this.ptt(true);
  };
  #keyup = (e: KeyboardEvent) => {
    if (e.code === this.settings.pttKey) this.ptt(false);
  };
  #blur = () => this.ptt(false);
}

/** Входящий звонок, а окно лаунчера свёрнуто или сзади — мигнуть на панели задач (если Tauri разрешает). */
async function flashWindow() {
  if (typeof window === 'undefined' || !('__TAURI_INTERNALS__' in window) || document.hasFocus()) return;
  try {
    const { getCurrentWindow, UserAttentionType } = await import('@tauri-apps/api/window');
    await getCurrentWindow().requestUserAttention(UserAttentionType.Informational);
  } catch {
    /* нет разрешения — хватит звука, тоста и мода */
  }
}

export const voice = new VoiceState();
