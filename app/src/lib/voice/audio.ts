// Звук голосового: свой микрофон (шумоподавление WebRTC + «шумовые ворота» + усиление) и собеседники (громкость
// каждого до 200 %, «кто говорит», выход на выбранное устройство). Один AudioContext на всё.
import { levelDb, type Settings } from './engine';

const FRAME = 512;

export class MicError extends Error {
  constructor(public kind: 'denied' | 'missing' | 'busy' | 'other') {
    super(
      kind === 'denied'
        ? 'Нет доступа к микрофону. Разреши его в Windows: Параметры → Конфиденциальность → Микрофон → «Разрешить классическим приложениям».'
        : kind === 'missing'
          ? 'Микрофон не найден. Подключи его и выбери в настройках голосового.'
          : kind === 'busy'
            ? 'Микрофон занят другой программой. Закрой её или выбери другой микрофон.'
            : 'Не получилось включить микрофон.',
    );
  }
}

export class AudioHub {
  readonly ctx: AudioContext;
  #master: GainNode;
  #buf = new Float32Array(FRAME);
  // свой микрофон
  #stream: MediaStream | null = null;
  #src: MediaStreamAudioSourceNode | null = null;
  #gain: GainNode | null = null;
  #meter: AnalyserNode | null = null;
  #out: MediaStreamAudioDestinationNode | null = null;
  // собеседники
  #peers = new Map<string, { el: HTMLAudioElement; src: MediaStreamAudioSourceNode | null; gain: GainNode | null; meter: AnalyserNode | null; volume: number }>();
  #deaf = false;

  constructor() {
    this.ctx = new AudioContext({ latencyHint: 'interactive' });
    this.#master = this.ctx.createGain();
    this.#master.connect(this.ctx.destination);
  }

  get live() {
    return this.ctx.state === 'running';
  }
  async resume() {
    if (this.ctx.state !== 'running') await this.ctx.resume().catch(() => undefined);
    // Не запустился (нет жеста пользователя) — играем собеседников через <audio> напрямую.
    for (const p of this.#peers.values()) this.#route(p);
  }

  /** Включить микрофон. Повторный вызов с новыми настройками пересоздаёт поток. Возвращает дорожку для WebRTC. */
  async openMic(s: Settings): Promise<MediaStreamTrack> {
    this.closeMic();
    let stream: MediaStream;
    try {
      stream = await navigator.mediaDevices.getUserMedia({
        audio: {
          deviceId: s.inputId ? { exact: s.inputId } : undefined,
          noiseSuppression: s.noiseSuppression,
          echoCancellation: s.echoCancellation,
          autoGainControl: s.autoGain,
          channelCount: 1,
        },
        video: false,
      });
    } catch (e) {
      const n = (e as DOMException)?.name;
      throw new MicError(n === 'NotAllowedError' || n === 'SecurityError' ? 'denied' : n === 'NotFoundError' || n === 'OverconstrainedError' ? 'missing' : n === 'NotReadableError' ? 'busy' : 'other');
    }
    this.#stream = stream;
    this.#src = this.ctx.createMediaStreamSource(stream);
    this.#gain = this.ctx.createGain();
    this.#gain.gain.value = s.micGain / 100;
    this.#meter = this.ctx.createAnalyser();
    this.#meter.fftSize = FRAME;
    this.#out = this.ctx.createMediaStreamDestination();
    this.#src.connect(this.#gain);
    this.#gain.connect(this.#meter);
    this.#gain.connect(this.#out);
    const track = this.#out.stream.getAudioTracks()[0];
    track.enabled = false;
    return track;
  }

  /** Передавать ли звук (ворота/PTT/«микрофон выключен»): выключенная дорожка шлёт тишину, DTX её почти не тратит. */
  setSending(on: boolean) {
    const t = this.#out?.stream.getAudioTracks()[0];
    if (t && t.enabled !== on) t.enabled = on;
  }
  setMicGain(pct: number) {
    if (this.#gain) this.#gain.gain.value = Math.max(0, pct) / 100;
  }
  /** Уровень своего микрофона, dBFS (до ворот — чтобы показать в настройках, что микрофон слышит). */
  micDb(): number {
    if (!this.#meter || !this.live) return -100;
    this.#meter.getFloatTimeDomainData(this.#buf);
    return levelDb(this.#buf);
  }
  get micOn() {
    return !!this.#stream;
  }
  closeMic() {
    this.#stream?.getTracks().forEach((t) => t.stop());
    this.#src?.disconnect();
    this.#gain?.disconnect();
    this.#stream = null;
    this.#src = null;
    this.#gain = null;
    this.#meter = null;
    this.#out = null;
  }

  #route(p: { el: HTMLAudioElement; src: MediaStreamAudioSourceNode | null; gain: GainNode | null; volume: number }) {
    if (this.live && p.src && p.gain) {
      // Громкость до 200 % — через WebAudio; сам <audio> молчит (он нужен, чтобы WebRTC-поток пошёл в WebAudio).
      p.el.muted = true;
      p.gain.gain.value = this.#deaf ? 0 : p.volume / 100;
    } else {
      p.el.muted = this.#deaf;
      p.el.volume = Math.min(1, p.volume / 100);
    }
  }

  addPeer(id: string, stream: MediaStream, volume: number) {
    this.removePeer(id);
    const el = new Audio();
    el.autoplay = true;
    el.srcObject = stream;
    let src: MediaStreamAudioSourceNode | null = null,
      gain: GainNode | null = null,
      meter: AnalyserNode | null = null;
    try {
      src = this.ctx.createMediaStreamSource(stream);
      gain = this.ctx.createGain();
      meter = this.ctx.createAnalyser();
      meter.fftSize = FRAME;
      src.connect(meter);
      src.connect(gain);
      gain.connect(this.#master);
    } catch {
      src = gain = meter = null;
    }
    const p = { el, src, gain, meter, volume };
    this.#peers.set(id, p);
    this.#route(p);
    void el.play().catch(() => undefined);
  }
  setVolume(id: string, volume: number) {
    const p = this.#peers.get(id);
    if (!p) return;
    p.volume = volume;
    this.#route(p);
  }
  peerDb(id: string): number {
    const p = this.#peers.get(id);
    if (!p?.meter || !this.live) return -100;
    p.meter.getFloatTimeDomainData(this.#buf);
    return levelDb(this.#buf);
  }
  removePeer(id: string) {
    const p = this.#peers.get(id);
    if (!p) return;
    p.el.pause();
    p.el.srcObject = null;
    p.src?.disconnect();
    p.gain?.disconnect();
    this.#peers.delete(id);
  }
  /** Общая громкость собеседников, % (0–200). */
  setMaster(pct: number) {
    this.#master.gain.value = Math.max(0, pct) / 100;
  }
  setDeaf(on: boolean) {
    this.#deaf = on;
    for (const p of this.#peers.values()) this.#route(p);
  }
  /** Выход на выбранное устройство (наушники/колонки); не поддерживается — остаётся системный. */
  async setOutput(deviceId: string | null) {
    const sink = deviceId ?? '';
    const ctx = this.ctx as AudioContext & { setSinkId?: (id: string) => Promise<void> };
    await ctx.setSinkId?.(sink).catch(() => undefined);
    for (const p of this.#peers.values()) await (p.el as HTMLAudioElement & { setSinkId?: (id: string) => Promise<void> }).setSinkId?.(sink).catch(() => undefined);
  }
  close() {
    this.closeMic();
    for (const id of [...this.#peers.keys()]) this.removePeer(id);
    void this.ctx.close().catch(() => undefined);
  }
}

// Мелодии звонка — как в старом лаунчере: короткие синусы, без файлов.
const TONES = { ring: [740, 988, 740, 988], join: [523, 784], leave: [659, 440], end: [494, 330] } as const;
let toneCtx: AudioContext | null = null;
export function callTone(kind: keyof typeof TONES, step = 0.12, level = 0.06) {
  try {
    toneCtx ??= new AudioContext();
    void toneCtx.resume().catch(() => undefined);
    let at = toneCtx.currentTime + 0.01;
    for (const f of TONES[kind]) {
      const o = toneCtx.createOscillator(),
        g = toneCtx.createGain();
      o.type = 'sine';
      o.frequency.value = f;
      g.gain.setValueAtTime(0, at);
      g.gain.linearRampToValueAtTime(level, at + 0.02);
      g.gain.exponentialRampToValueAtTime(1e-4, at + step);
      o.connect(g).connect(toneCtx.destination);
      o.start(at);
      o.stop(at + step + 0.02);
      at += step * 0.9;
    }
  } catch {
    /* без звука — не страшно */
  }
}

/** Микрофоны и выходы звука для настроек (названия есть только после разрешения микрофона). */
export async function devices(): Promise<{ inputs: MediaDeviceInfo[]; outputs: MediaDeviceInfo[] }> {
  const all = await navigator.mediaDevices?.enumerateDevices?.().catch(() => [] as MediaDeviceInfo[]) ?? [];
  return { inputs: all.filter((d) => d.kind === 'audioinput'), outputs: all.filter((d) => d.kind === 'audiooutput') };
}
