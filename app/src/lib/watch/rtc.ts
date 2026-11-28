// «Смотреть друга»: WebRTC между лаунчерами. Стример всегда предлагает (offer), зритель отвечает.
// Сигналинг до соединения — через сайт (watch_signal / watch_poll); как только соединились — watch_live: токены сгорают,
// ящик на сайте чистится, дальше всё (реакции, голос, перезапуск переговоров) идёт по зашифрованному каналу данных.
// Шифрование DTLS-SRTP в WebRTC обязательно; сайт и parseMsg не принимают описаний без DTLS-отпечатка.
import { call, type WatchSignal } from '../bridge';
import { parseMsg, type Msg } from './proto';
import { encodingFor } from './quality';

export type Phase = 'connecting' | 'connected' | 'failed' | 'closed';
export interface PeerHooks {
  phase(p: Phase, why?: string): void;
  message(m: Msg): void;
  /** зритель: пришла картинка; оба: пришёл звук голоса */
  track?(e: RTCTrackEvent): void;
}

/** Сколько ждать прямого соединения, прежде чем сказать «не получилось напрямую». TURN не используем. */
export const CONNECT_TIMEOUT_MS = 30_000;

/** H.264 первым (на Windows Chromium кодирует его через Media Foundation: NVENC / AMF / QuickSync), затем VP8. */
export function preferH264(tr: RTCRtpTransceiver) {
  const caps = typeof RTCRtpSender !== 'undefined' && RTCRtpSender.getCapabilities ? RTCRtpSender.getCapabilities('video') : null;
  if (!caps || !tr.setCodecPreferences) return;
  const rank = (c: RTCRtpCodec) => {
    const m = c.mimeType.toLowerCase();
    if (m === 'video/h264') return (c.sdpFmtpLine ?? '').includes('packetization-mode=1') ? 0 : 1;
    if (m === 'video/vp8') return 2;
    if (m === 'video/rtx' || m === 'video/red' || m === 'video/ulpfec') return 4;
    return 3;
  };
  try {
    tr.setCodecPreferences([...caps.codecs].sort((a, b) => rank(a) - rank(b)));
  } catch {
    /* браузер отказался — пусть выбирает сам */
  }
}

abstract class Peer {
  readonly pc: RTCPeerConnection;
  readonly dc: RTCDataChannel;
  #after = 0;
  #polling = false;
  #liveSent = false;
  #pendingIce: RTCIceCandidateInit[] = [];
  #timer: ReturnType<typeof setTimeout> | null = null;
  #closed = false;
  connected = false;

  constructor(
    readonly id: string,
    protected token: string,
    iceServers: RTCIceServer[],
    protected hooks: PeerHooks,
  ) {
    this.pc = new RTCPeerConnection({ iceServers, bundlePolicy: 'max-bundle', iceCandidatePoolSize: 0 });
    // один и тот же канал на обеих сторонах, без отдельных переговоров
    this.dc = this.pc.createDataChannel('watch', { negotiated: true, id: 0, ordered: true });
    this.dc.onmessage = (e) => {
      const m = parseMsg(e.data);
      if (!m) return;
      if (m.t === 'sdp') void this.onRemoteSdp(m.d);
      else if (m.t === 'ice') void this.pc.addIceCandidate(m.d).catch(() => undefined);
      else if (m.t === 'bye') this.close(false, 'stopped');
      else this.hooks.message(m);
    };
    this.pc.onicecandidate = (e) => {
      if (!e.candidate) return;
      const c = e.candidate.toJSON();
      // до соединения — через сайт, после — по каналу данных (если вдруг понадобится)
      if (this.connected && this.dc.readyState === 'open') this.send({ t: 'ice', d: c });
      else if (!this.#liveSent) void call('watch_signal', { id: this.id, token: this.token, kind: 'ice', data: c }).catch(() => undefined);
    };
    this.pc.ontrack = (e) => this.hooks.track?.(e);
    this.pc.onconnectionstatechange = () => {
      const s = this.pc.connectionState;
      if (s === 'connected' && !this.connected) {
        this.connected = true;
        if (this.#timer) clearTimeout(this.#timer);
        this.#polling = false;
        this.#liveSent = true;
        void call('watch_live', { id: this.id, token: this.token }).catch(() => undefined);
        this.hooks.phase('connected');
      } else if (s === 'failed') this.close(false, this.connected ? 'lost' : 'p2p');
      else if (s === 'closed') this.close(false);
    };
    this.#timer = setTimeout(() => {
      if (!this.connected) this.close(true, 'p2p');
    }, CONNECT_TIMEOUT_MS);
    this.hooks.phase('connecting');
  }

  send(m: Msg) {
    if (this.dc.readyState === 'open') this.dc.send(JSON.stringify(m));
  }

  protected abstract onSignal(s: WatchSignal): Promise<void>;
  protected abstract onRemoteSdp(d: { type: 'offer' | 'answer'; sdp: string }): Promise<void>;

  protected async addIce(c: RTCIceCandidateInit) {
    if (!this.pc.remoteDescription) this.#pendingIce.push(c);
    else await this.pc.addIceCandidate(c).catch(() => undefined);
  }
  protected async flushIce() {
    for (const c of this.#pendingIce.splice(0)) await this.pc.addIceCandidate(c).catch(() => undefined);
  }

  /** Опрос ящика сайта до соединения: 0,7 с первые 10 с, затем 1,5 с (POST-лимит сайта — 90 в минуту). */
  protected async poll() {
    if (this.#polling) return;
    this.#polling = true;
    const t0 = Date.now();
    while (this.#polling && !this.#closed) {
      try {
        const r = await call('watch_poll', { id: this.id, token: this.token, after: this.#after });
        for (const s of r.signals) {
          this.#after = Math.max(this.#after, s.seq);
          if (s.kind === 'bye') return this.close(false, 'stopped');
          await this.onSignal(s);
        }
      } catch (e) {
        const text = e instanceof Error ? e.message : String(e);
        // сеанс закрыт или токен сгорел — дальше ждать нечего
        if (/watch_gone|watch_token|not_friend/.test(text) && !this.connected) return this.close(false, 'gone');
      }
      await new Promise((r) => setTimeout(r, Date.now() - t0 < 10_000 ? 700 : 1500));
    }
  }

  /** микрофон этой стороны в голосовом; null — голос выключен */
  protected mic: MediaStreamTrack | null = null;

  setMic(on: boolean) {
    if (this.mic) this.mic.enabled = on;
  }

  /** Голосовой выключен или показ закрыт: микрофон гасим и снимаем разрешение ядра (webperm.rs). */
  stopVoice() {
    if (!this.mic) return;
    this.mic.stop();
    for (const s of this.pc.getSenders()) if (s.track === this.mic) void s.replaceTrack(null).catch(() => undefined);
    this.mic = null;
    void call('watch_arm', { kind: 'mic', on: false }).catch(() => undefined);
  }

  close(notify = true, why?: string) {
    if (this.#closed) return;
    this.#closed = true;
    this.#polling = false;
    if (this.#timer) clearTimeout(this.#timer);
    try {
      this.send({ t: 'bye' });
    } catch {
      /* канал уже закрыт */
    }
    this.stopVoice();
    this.pc.close();
    if (notify) void call('watch_stop', { id: this.id }).catch(() => undefined);
    this.hooks.phase(why === 'p2p' || why === 'lost' || why === 'gone' ? 'failed' : 'closed', why);
  }

  get closed() {
    return this.#closed;
  }
}

/** Стример: одно соединение на зрителя, общий источник видео. */
export class StreamerPeer extends Peer {
  readonly video: RTCRtpSender;

  constructor(id: string, token: string, iceServers: RTCIceServer[], hooks: PeerHooks, track: MediaStreamTrack, sourceHeight: number, step: number) {
    super(id, token, iceServers, hooks);
    const tr = this.pc.addTransceiver(track, { direction: 'sendonly', streams: [new MediaStream([track])], sendEncodings: [encodingFor(step, sourceHeight)] });
    preferH264(tr);
    this.video = tr.sender;
    // игра — это движение: при нехватке канала лучше меньше кадров, чем мыло
    track.contentHint = 'motion';
    void this.start();
  }

  async start() {
    const offer = await this.pc.createOffer();
    await this.pc.setLocalDescription(offer);
    await call('watch_signal', { id: this.id, token: this.token, kind: 'offer', data: { type: 'offer', sdp: this.pc.localDescription!.sdp } });
    void this.poll();
  }

  protected async onSignal(s: WatchSignal) {
    const d = s.data as { type?: string; sdp?: string } & RTCIceCandidateInit;
    if (s.kind === 'answer' && d?.type === 'answer' && typeof d.sdp === 'string' && !this.pc.remoteDescription) {
      await this.pc.setRemoteDescription({ type: 'answer', sdp: d.sdp });
      await this.flushIce();
    } else if (s.kind === 'ice' && typeof d?.candidate === 'string') await this.addIce(d);
  }

  protected async onRemoteSdp(d: { type: 'offer' | 'answer'; sdp: string }) {
    // при перезапуске переговоров стример только принимает ответ
    if (d.type === 'answer' && this.pc.signalingState === 'have-local-offer') await this.pc.setRemoteDescription(d);
  }

  async setQuality(step: number, sourceHeight: number) {
    const p = this.video.getParameters();
    if (!p.encodings?.length) return;
    Object.assign(p.encodings[0], encodingFor(step, sourceHeight));
    await this.video.setParameters(p).catch(() => undefined);
  }

  /** Заменить источник (например, игрок выбрал окно заново) — без переподключения. */
  replaceVideo(track: MediaStreamTrack | null) {
    return this.video.replaceTrack(track);
  }

  /** Голос: стример добавляет микрофон и сам перезапускает переговоры по каналу данных. */
  async startVoice(): Promise<boolean> {
    let mic: MediaStreamTrack | null = null;
    try {
      await call('watch_arm', { kind: 'mic', on: true });
      mic = (await navigator.mediaDevices.getUserMedia({ audio: { echoCancellation: true, noiseSuppression: true, autoGainControl: true } })).getAudioTracks()[0];
    } catch {
      mic = null;
      void call('watch_arm', { kind: 'mic', on: false }).catch(() => undefined);
    }
    this.mic = mic;
    const tr = this.pc.addTransceiver('audio', { direction: mic ? 'sendrecv' : 'recvonly' });
    if (mic) await tr.sender.replaceTrack(mic);
    const offer = await this.pc.createOffer();
    await this.pc.setLocalDescription(offer);
    this.send({ t: 'sdp', d: { type: 'offer', sdp: this.pc.localDescription!.sdp } });
    return !!mic;
  }

  /** Срез статистики для лестницы качества. */
  async sample(): Promise<{ loss: number; limit: 'none' | 'cpu' | 'bandwidth' | 'other'; encodeMs: number | null; frames: number; encodeTotal: number; encoder: string | null; codec: string | null; bitrate: number | null; bytes: number; at: number }> {
    const stats = await this.video.getStats();
    let loss = 0,
      limit: 'none' | 'cpu' | 'bandwidth' | 'other' = 'none',
      frames = 0,
      encodeTotal = 0,
      encoder: string | null = null,
      codecId: string | null = null,
      bytes = 0,
      at = Date.now();
    const codecs = new Map<string, string>();
    stats.forEach((r) => {
      if (r.type === 'outbound-rtp' && r.kind === 'video') {
        limit = (['none', 'cpu', 'bandwidth'].includes(r.qualityLimitationReason) ? r.qualityLimitationReason : 'other') as typeof limit;
        frames = r.framesEncoded ?? 0;
        encodeTotal = r.totalEncodeTime ?? 0;
        encoder = r.encoderImplementation ?? null;
        codecId = r.codecId ?? null;
        bytes = r.bytesSent ?? 0;
        at = r.timestamp ?? at;
      } else if (r.type === 'remote-inbound-rtp' && r.kind === 'video') loss = Math.max(0, Math.min(1, r.fractionLost ?? 0));
      else if (r.type === 'codec') codecs.set(r.id, r.mimeType);
    });
    return { loss, limit, encodeMs: null, frames, encodeTotal, encoder, codec: codecId ? (codecs.get(codecId) ?? null) : null, bitrate: null, bytes, at };
  }
}

/** Зритель: принимает видео, отвечает на предложение, слушает голос. */
export class ViewerPeer extends Peer {
  micDenied = false;
  /** зритель сам нажал «Позвать в голосовой» (askVoice); без этого микрофон не берём и звук стримера не принимаем */
  voiceWanted = false;

  constructor(id: string, token: string, iceServers: RTCIceServer[], hooks: PeerHooks) {
    super(id, token, iceServers, hooks);
    void this.poll();
  }

  protected async onSignal(s: WatchSignal) {
    const d = s.data as { type?: string; sdp?: string } & RTCIceCandidateInit;
    if (s.kind === 'offer' && d?.type === 'offer' && typeof d.sdp === 'string' && !this.pc.remoteDescription) {
      await this.pc.setRemoteDescription({ type: 'offer', sdp: d.sdp });
      await this.flushIce();
      const answer = await this.pc.createAnswer();
      await this.pc.setLocalDescription(answer);
      await call('watch_signal', { id: this.id, token: this.token, kind: 'answer', data: { type: 'answer', sdp: this.pc.localDescription!.sdp } });
    } else if (s.kind === 'ice' && typeof d?.candidate === 'string') await this.addIce(d);
  }

  /**
   * Перезапуск переговоров от стримера (голос): берём микрофон в ту же аудиодорожку и отвечаем по каналу данных.
   * Только если зритель сам позвал в голосовой: предложение с аудио без просьбы — данные от другой стороны, а не согласие
   * (аудит R2-3). Тогда дорожка «inactive»: ни микрофона, ни звука.
   */
  protected async onRemoteSdp(d: { type: 'offer' | 'answer'; sdp: string }) {
    if (d.type !== 'offer') return;
    await this.pc.setRemoteDescription(d);
    const audio = this.pc.getTransceivers().find((t) => t.receiver.track?.kind === 'audio' && t.currentDirection !== 'stopped');
    if (audio && !this.voiceWanted) audio.direction = 'inactive';
    else if (audio && !this.mic) {
      this.micDenied = false;
      try {
        await call('watch_arm', { kind: 'mic', on: true });
        this.mic = (await navigator.mediaDevices.getUserMedia({ audio: { echoCancellation: true, noiseSuppression: true, autoGainControl: true } })).getAudioTracks()[0];
        audio.direction = 'sendrecv';
        await audio.sender.replaceTrack(this.mic);
      } catch {
        void call('watch_arm', { kind: 'mic', on: false }).catch(() => undefined);
        this.micDenied = true;
        audio.direction = 'recvonly';
      }
    }
    const answer = await this.pc.createAnswer();
    await this.pc.setLocalDescription(answer);
    this.send({ t: 'sdp', d: { type: 'answer', sdp: this.pc.localDescription!.sdp } });
    // «голос включён» от стримера приходит раньше, чем Windows ответит про микрофон: сообщаем ещё раз, уже с micDenied
    if (this.voiceWanted) this.hooks.message({ t: 'voice-ok' });
  }

  /** Для индикатора связи: получено кадров и текущая ширина. */
  async sample() {
    const stats = await this.pc.getStats();
    let fps: number | null = null,
      width: number | null = null,
      height: number | null = null,
      lost = 0,
      got = 0;
    stats.forEach((r) => {
      if (r.type === 'inbound-rtp' && r.kind === 'video') {
        fps = r.framesPerSecond ?? null;
        width = r.frameWidth ?? null;
        height = r.frameHeight ?? null;
        lost = r.packetsLost ?? 0;
        got = r.packetsReceived ?? 0;
      }
    });
    return { fps, width, height, loss: got + lost ? lost / (got + lost) : 0 };
  }
}
