// Голосовой чат: чистая логика без браузерных API (тестируется в vitest). Звук и WebRTC — audio.ts и rtc.ts,
// состояние — voice.svelte.ts, сайт — site/lib/voice.mjs, мост для мода — src-tauri/src/voice.rs.

/** Кто в паре шлёт offer: участник с меньшим id (так же считает сайт — иначе он откажет в сигнале). */
export const offerer = (a: string, b: string): string => (a < b ? a : b);

export type Mode = 'open' | 'ptt';

export interface Settings {
  /** open — микрофон открыт (с порогом шума), ptt — говорю, пока держу клавишу */
  mode: Mode;
  /** Клавиша push-to-talk в окне лаунчера (KeyboardEvent.code). В игре — клавиша мода. */
  pttKey: string;
  /** Встроенное шумоподавление WebRTC (подавляет вентилятор, клавиатуру, гул) */
  noiseSuppression: boolean;
  echoCancellation: boolean;
  autoGain: boolean;
  /** Порог «шумовых ворот» в режиме open, dBFS: тише — не передаём вовсе. */
  gateDb: number;
  /** Усиление своего микрофона, % */
  micGain: number;
  inputId: string | null;
  outputId: string | null;
  /** Общая громкость собеседников, % (как «Громкость» в старом лаунчере) */
  volume: number;
  /** Громкость каждого собеседника, % (по id игрока VORDA) */
  volumes: Record<string, number>;
  /** Звук входящего звонка */
  ringSound: boolean;
  /** Принимать звонки во время игры: свёрнутый лаунчер не засыпает (WebView остаётся в «дрёме», ~+100 МБ памяти). */
  ringInGame: boolean;
}

export const DEFAULTS: Settings = {
  mode: 'open',
  pttKey: 'KeyV',
  noiseSuppression: true,
  echoCancellation: true,
  autoGain: true,
  gateDb: -50,
  micGain: 100,
  inputId: null,
  outputId: null,
  volume: 100,
  volumes: {},
  ringSound: true,
  ringInGame: true,
};

export const VOLUME = { min: 0, max: 200, step: 5 } as const;
export const GATE = { min: -70, max: -20 } as const;
export const clampVolume = (v: number) => Math.round(Math.min(VOLUME.max, Math.max(VOLUME.min, Number.isFinite(v) ? v : 100)));

/** Настройки из localStorage: всё лишнее и битое отбрасывается. */
export function cleanSettings(raw: unknown): Settings {
  const r = (raw && typeof raw === 'object' ? raw : {}) as Record<string, unknown>;
  const num = (v: unknown, lo: number, hi: number, d: number) => (typeof v === 'number' && Number.isFinite(v) ? Math.min(hi, Math.max(lo, v)) : d);
  const bool = (v: unknown, d: boolean) => (typeof v === 'boolean' ? v : d);
  const dev = (v: unknown) => (typeof v === 'string' && v.length > 0 && v.length <= 200 ? v : null);
  const volumes: Record<string, number> = {};
  if (r.volumes && typeof r.volumes === 'object')
    for (const [k, v] of Object.entries(r.volumes as Record<string, unknown>).slice(0, 300))
      if (/^[A-Za-z0-9_-]{1,80}$/.test(k) && typeof v === 'number') volumes[k] = clampVolume(v);
  return {
    mode: r.mode === 'ptt' ? 'ptt' : 'open',
    pttKey: typeof r.pttKey === 'string' && /^[A-Za-z0-9]{2,20}$/.test(r.pttKey) ? r.pttKey : DEFAULTS.pttKey,
    noiseSuppression: bool(r.noiseSuppression, true),
    echoCancellation: bool(r.echoCancellation, true),
    autoGain: bool(r.autoGain, true),
    gateDb: num(r.gateDb, GATE.min, GATE.max, DEFAULTS.gateDb),
    micGain: num(r.micGain, 0, 200, 100),
    inputId: dev(r.inputId),
    outputId: dev(r.outputId),
    volume: num(r.volume, 0, 200, 100),
    volumes,
    ringSound: bool(r.ringSound, true),
    ringInGame: bool(r.ringInGame, true),
  };
}

/** Среднеквадратичный уровень кадра (−1…1) в dBFS; тишина — −100. */
export function levelDb(samples: ArrayLike<number>): number {
  let sum = 0;
  for (let i = 0; i < samples.length; i++) sum += samples[i] * samples[i];
  const rms = Math.sqrt(sum / Math.max(1, samples.length));
  return rms > 1e-5 ? Math.max(-100, 20 * Math.log10(rms)) : -100;
}

/**
 * «Говорит» с гистерезисом: включается, когда уровень выше порога два кадра подряд (щелчок клавиатуры не мигает),
 * гаснет через `holdMs` тишины (паузы между словами не рвут фразу).
 */
export class Vad {
  speaking = false;
  #above = 0;
  #lastLoud = -Infinity;
  constructor(
    public thresholdDb = -50,
    public holdMs = 350,
  ) {}
  push(db: number, now: number): boolean {
    if (db >= this.thresholdDb) {
      this.#above++;
      this.#lastLoud = now;
      if (this.#above >= 2) this.speaking = true;
    } else {
      this.#above = 0;
      if (this.speaking && now - this.#lastLoud > this.holdMs) this.speaking = false;
    }
    return this.speaking;
  }
}

/** Передаём ли звук прямо сейчас. */
export function transmitting(s: { muted: boolean; mode: Mode; pttDown: boolean; speaking: boolean }): boolean {
  if (s.muted) return false;
  return s.mode === 'ptt' ? s.pttDown : s.speaking;
}

export interface MemberView {
  id: string;
  nickname: string;
  state: 'joined' | 'ringing' | 'dropped';
  muted: boolean;
  speaking: boolean;
}

/** Снимок для оверлея мода (voice_overlay → мост social.call). Формат — src-tauri/src/voice.rs. */
export function overlaySnapshot(s: {
  phase: 'idle' | 'ringing' | 'calling' | 'connected';
  peer: string;
  muted: boolean;
  deaf: boolean;
  ptt: boolean;
  talking: boolean;
  startedAt: number | null;
  members: MemberView[];
  meId: string | null;
}) {
  if (s.phase === 'idle') return { status: 'idle' };
  return {
    status: s.phase,
    peer: s.peer,
    muted: s.muted,
    deaf: s.deaf,
    ptt: s.ptt,
    talking: s.talking,
    startedAt: s.startedAt ?? undefined,
    members: s.members.filter((m) => m.id !== s.meId && m.state === 'joined').map((m) => ({ nick: m.nickname, speaking: m.speaking && !m.muted, muted: m.muted })),
  };
}

/** Подпись звонка для мода и плашки: «Борис», «Борис и Аля», «Борис, Аля и ещё 2». */
export function peerTitle(nicks: string[]): string {
  if (!nicks.length) return 'Голосовой';
  if (nicks.length === 1) return nicks[0];
  if (nicks.length === 2) return `${nicks[0]} и ${nicks[1]}`;
  return `${nicks[0]}, ${nicks[1]} и ещё ${nicks.length - 2}`;
}

/** Как часто спрашивать сайт: быстро, пока кто-то соединяется; спокойно в разговоре; редко без звонка. */
export function pollDelay(s: { inRoom: boolean; negotiating: boolean; ringing: boolean; hidden: boolean }): number {
  // 29.11: соединение — 350 мс (было 900), звонок — 1,2 с (было 2), ожидание — 3/6 с (было 5/8): звонок доходит быстрее
  if (s.inRoom) return s.negotiating ? 350 : 2500;
  if (s.ringing) return 1200;
  return s.hidden ? 6000 : 3000;
}

/** Opus для голоса: FEC (переживает потери), DTX (тишина почти не тратит трафик), моно, до 40 кбит/с. */
export function tuneOpus(sdp: string): string {
  const m = /a=rtpmap:(\d+) opus\/48000\/2/i.exec(sdp);
  if (!m) return sdp;
  const pt = m[1];
  const want = 'useinbandfec=1;usedtx=1;stereo=0;maxaveragebitrate=40000';
  const re = new RegExp(`a=fmtp:${pt} ([^\\r\\n]*)`);
  if (re.test(sdp))
    return sdp.replace(re, (_, params: string) => {
      const keep = params.split(';').filter((p) => p && !/^(useinbandfec|usedtx|stereo|maxaveragebitrate)=/.test(p.trim()));
      return `a=fmtp:${pt} ${[...keep, want].join(';')}`;
    });
  return sdp.replace(m[0], `${m[0]}\r\na=fmtp:${pt} ${want}`);
}
