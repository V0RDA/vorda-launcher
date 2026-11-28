// Соединение с одним собеседником (сетка «каждый с каждым»: в комнате до 8 человек — до 7 соединений, звук Opus
// ~16–40 кбит/с на каждого). Offer шлёт участник с меньшим id (engine.offerer), ICE-кандидаты пачками раз в 250 мс,
// чтобы не тратить лимит сигналов сайта. Соединение упало — offerer пробует перезапуск ICE (до 3 раз).
import { offerer, tuneOpus } from './engine';

export type Phase = 'new' | 'connecting' | 'connected' | 'failed' | 'closed';
export interface Hooks {
  signal(kind: 'offer' | 'answer' | 'ice', data: unknown): Promise<void>;
  track(stream: MediaStream): void;
  phase(p: Phase): void;
}

/** «raddr <мой адрес> rport <порт>» → нули: адрес нужен только для статистики, не для соединения. */
export const stripRaddr = (candidate: string) => candidate.replace(/ raddr \S+ rport \d+/,' raddr 0.0.0.0 rport 0');

export class VoicePeer {
  readonly pc: RTCPeerConnection;
  readonly isOfferer: boolean;
  phase: Phase = 'new';
  #pending: RTCIceCandidateInit[] = [];
  #outbox: RTCIceCandidateInit[] = [];
  #flush: ReturnType<typeof setTimeout> | null = null;
  #restarts = 0;
  #closed = false;

  constructor(
    me: string,
    readonly peerId: string,
    iceServers: RTCIceServer[],
    track: MediaStreamTrack,
    private hooks: Hooks,
    /** Незнакомец (лобби, друг друга): только через TURN — он не узнает мой IP (аудит G28-6). */
    readonly relay = false,
  ) {
    this.isOfferer = offerer(me, peerId) === me;
    this.pc = new RTCPeerConnection({ iceServers, bundlePolicy: 'max-bundle', rtcpMuxPolicy: 'require', iceTransportPolicy: relay ? 'relay' : 'all' });
    this.pc.addTransceiver(track, { direction: 'sendrecv' });
    this.pc.ontrack = (e) => this.hooks.track(e.streams[0] ?? new MediaStream([e.track]));
    this.pc.onicecandidate = (e) => {
      if (!e.candidate) return;
      const c = e.candidate.toJSON();
      // relay-кандидат несёт в raddr мой внешний адрес — незнакомцу он не нужен для соединения (сайт тоже вырезает)
      this.#outbox.push(this.relay && c.candidate ? { ...c, candidate: stripRaddr(c.candidate) } : c);
      this.#flush ??= setTimeout(() => void this.#send(), 250);
    };
    this.pc.onconnectionstatechange = () => {
      const s = this.pc.connectionState;
      const p: Phase = s === 'connected' ? 'connected' : s === 'failed' ? 'failed' : s === 'closed' ? 'closed' : 'connecting';
      this.#set(p);
      if (s === 'failed' && this.isOfferer && this.#restarts < 3) {
        this.#restarts++;
        void this.#offer(true);
      }
    };
  }

  #set(p: Phase) {
    if (this.phase === p) return;
    this.phase = p;
    this.hooks.phase(p);
  }

  async #send() {
    this.#flush = null;
    const candidates = this.#outbox.splice(0, 40);
    if (candidates.length && !this.#closed) await this.hooks.signal('ice', { candidates }).catch(() => undefined);
    if (this.#outbox.length) this.#flush = setTimeout(() => void this.#send(), 250);
  }

  async #offer(iceRestart = false) {
    const o = await this.pc.createOffer({ iceRestart });
    const sdp = tuneOpus(o.sdp ?? '');
    await this.pc.setLocalDescription({ type: 'offer', sdp });
    await this.hooks.signal('offer', { type: 'offer', sdp });
  }

  /** Начать: offerer шлёт предложение, второй ждёт. */
  async start() {
    this.#set('connecting');
    if (this.isOfferer) await this.#offer();
  }

  async onSignal(kind: string, data: unknown) {
    if (this.#closed) return;
    const d = (data ?? {}) as { type?: string; sdp?: string; candidates?: RTCIceCandidateInit[] };
    if (kind === 'offer' && !this.isOfferer && typeof d.sdp === 'string') {
      await this.pc.setRemoteDescription({ type: 'offer', sdp: d.sdp });
      await this.#drain();
      const a = await this.pc.createAnswer();
      const sdp = tuneOpus(a.sdp ?? '');
      await this.pc.setLocalDescription({ type: 'answer', sdp });
      await this.hooks.signal('answer', { type: 'answer', sdp });
    } else if (kind === 'answer' && this.isOfferer && typeof d.sdp === 'string' && this.pc.signalingState === 'have-local-offer') {
      await this.pc.setRemoteDescription({ type: 'answer', sdp: d.sdp });
      await this.#drain();
    } else if (kind === 'ice' && Array.isArray(d.candidates)) {
      for (const c of d.candidates.slice(0, 40)) {
        if (this.pc.remoteDescription) await this.pc.addIceCandidate(c).catch(() => undefined);
        else this.#pending.push(c);
      }
    }
  }

  async #drain() {
    for (const c of this.#pending.splice(0)) await this.pc.addIceCandidate(c).catch(() => undefined);
  }

  /** Сколько идёт через TURN (для подсказки «плохая сеть»): тип выбранной пары кандидатов. */
  async relayed(): Promise<boolean> {
    const stats = await this.pc.getStats().catch(() => null);
    if (!stats) return false;
    let pair: RTCIceCandidatePairStats | null = null;
    stats.forEach((s) => {
      if (s.type === 'candidate-pair' && (s as RTCIceCandidatePairStats).nominated && (s as RTCIceCandidatePairStats).state === 'succeeded') pair = s as RTCIceCandidatePairStats;
    });
    const local = pair ? (stats.get((pair as RTCIceCandidatePairStats).localCandidateId) as { candidateType?: string } | undefined) : undefined;
    return local?.candidateType === 'relay';
  }

  close() {
    this.#closed = true;
    if (this.#flush) clearTimeout(this.#flush);
    this.pc.ontrack = this.pc.onicecandidate = this.pc.onconnectionstatechange = null;
    this.pc.close();
    this.#set('closed');
  }
}
