// Студия вдвоём: канал между лаунчерами. Сначала напрямую (WebRTC, канал данных под DTLS), сигналинг — через сайт
// (site lib/studio-duo.mjs). Не соединились за 12 с (строгий NAT) — запасной путь: сайт пересылает кадры, зашифрованные
// общим ключом ECDH→AES-GCM (wire.ts), сам их прочитать не может. Видео/файлы игры здесь не ходят — только правки.
//
// Хозяин: connectFriend → POST studio-duo/sessions → ждём ответа друга → Link.
// Гость: duoInbox → acceptInvite → Link (а копию сборки готовит guest.ts до входа).
import type { FriendRef } from '$lib/bridge';
import { invoke } from './api';
import type { Link } from './link';
import { parseMsg } from './logic';
import type { DuoSession } from './session.svelte';
import type { PackInfo } from './store.svelte';
import type { LinkPath, Msg } from './types';
import { Assembler, newKeys, open, seal, sharedKey, split, type KeyPair } from './wire';

type Reply<T> = { status: number; data: T };
async function api<T>(method: 'GET' | 'POST' | 'DELETE', route: string, body?: object): Promise<T> {
  const r = await invoke<Reply<T & { error?: string }>>('vorda_api', { method, route, body });
  if (r.status >= 300) throw new Error(r.data?.error ?? 'Сайт VORDA не ответил. Попробуй ещё раз.');
  return r.data;
}

export const DIRECT_WAIT_MS = 12_000;
export const ANSWER_WAIT_MS = 3 * 60_000;

interface Signal {
  seq: number;
  kind: 'key' | 'offer' | 'answer' | 'ice' | 'bye' | 'box';
  data: unknown;
}

export interface DuoInvite {
  id: string;
  from: FriendRef;
  pack: PackInfo;
  identity: Record<string, unknown> | null;
  recipe: Record<string, unknown> | null;
  at: number | string;
}

/** Канал до одного участника поверх сеанса сайта. */
class Channel implements Link {
  path: LinkPath = 'direct';
  #subs: ((m: Msg) => void)[] = [];
  #closers: ((why: string) => void)[] = [];
  #pc: RTCPeerConnection;
  #dc: RTCDataChannel;
  #keys: KeyPair | null = null;
  #key: CryptoKey | null = null;
  #after = 0;
  #sent = 0;
  #asm = new Assembler();
  #out: Promise<unknown> = Promise.resolve();
  #closed = false;
  #ready: (ok: boolean) => void = () => {};
  readonly ready: Promise<boolean>;

  constructor(
    readonly id: string,
    private token: string,
    iceServers: RTCIceServer[],
    readonly role: 'host' | 'guest',
  ) {
    this.ready = new Promise((r) => (this.#ready = r));
    this.#pc = new RTCPeerConnection({ iceServers, bundlePolicy: 'max-bundle' });
    this.#dc = this.#pc.createDataChannel('duo', { negotiated: true, id: 0, ordered: true });
    this.#dc.bufferedAmountLowThreshold = 1 << 20;
    this.#dc.onmessage = (e) => this.#frame(e.data);
    this.#dc.onopen = () => {
      if (this.path !== 'direct' || this.#closed) return;
      void api('POST', `studio-duo/sessions/${this.id}/live`, { token: this.token }).catch(() => undefined);
      this.#ready(true);
    };
    this.#dc.onclose = () => {
      if (this.path === 'direct') this.#shut('lost');
    };
    // друг закрыл окно или перезагрузил страницу без «пока»: канал данных об этом молчит, а соединение — нет
    // (тест на двух профилях, 08.12). «disconnected» бывает и на миг (смена сети) — ждём 10 с.
    let lost: ReturnType<typeof setTimeout> | null = null;
    this.#pc.onconnectionstatechange = () => {
      if (this.path !== 'direct' || this.#closed) return;
      const st = this.#pc.connectionState;
      if (lost) clearTimeout(lost);
      lost = null;
      if (st === 'failed' || st === 'closed') this.#shut('lost');
      else if (st === 'disconnected') lost = setTimeout(() => this.#pc.connectionState !== 'connected' && this.#shut('lost'), 10_000);
    };
    this.#pc.onicecandidate = (e) => {
      if (e.candidate && this.#dc.readyState !== 'open') void this.#signal('ice', e.candidate.toJSON());
    };
    void this.#start();
  }

  async #start() {
    this.#keys = await newKeys();
    await this.#signal('key', { pub: this.#keys.pub });
    void this.#poll();
  }

  #signal(kind: Signal['kind'], data: unknown) {
    return api('POST', `studio-duo/sessions/${this.id}/signal`, { token: this.token, kind, data }).catch((e: Error) => {
      if (kind !== 'ice') throw e;
    });
  }

  /** Ящик сайта: до соединения — часто; напрямую — раз в 20 с (держит сеанс живым, ловит «пока»); по ретранслятору — 0,5 с. */
  async #poll() {
    while (!this.#closed) {
      try {
        const r = await api<{ state: string; msgs: Signal[] }>('POST', `studio-duo/sessions/${this.id}/poll`, { token: this.token, after: this.#after });
        if (r.state === 'closed') return this.#shut('closed');
        for (const s of r.msgs) {
          this.#after = Math.max(this.#after, s.seq);
          await this.#onSignal(s);
        }
      } catch (e) {
        if (/duo_gone|duo_token|not_friend/.test((e as Error).message)) return this.#shut('closed');
      }
      const direct = this.#dc.readyState === 'open' && this.path === 'direct';
      await new Promise((r) => setTimeout(r, direct ? 20_000 : 500));
    }
  }

  async #onSignal(s: Signal) {
    const d = s.data as Record<string, unknown> | null;
    if (s.kind === 'bye') return this.#shut('closed');
    if (s.kind === 'key' && typeof d?.pub === 'string' && this.#keys && !this.#key) {
      this.#key = await sharedKey(this.#keys, d.pub, this.id);
      // обе стороны на месте: хозяин предлагает соединение; не вышло за 12 с — ретранслятор
      if (this.role === 'host') {
        await this.#pc.setLocalDescription(await this.#pc.createOffer());
        await this.#signal('offer', { type: 'offer', sdp: this.#pc.localDescription!.sdp });
      }
      setTimeout(() => {
        if (this.#dc.readyState !== 'open' && !this.#closed) {
          this.path = 'relay';
          this.#pc.close();
          this.#ready(true);
        }
      }, DIRECT_WAIT_MS);
      return;
    }
    if (s.kind === 'offer' && this.role === 'guest' && typeof d?.sdp === 'string' && !this.#pc.remoteDescription) {
      await this.#pc.setRemoteDescription({ type: 'offer', sdp: d.sdp });
      await this.#pc.setLocalDescription(await this.#pc.createAnswer());
      await this.#signal('answer', { type: 'answer', sdp: this.#pc.localDescription!.sdp });
      return;
    }
    if (s.kind === 'answer' && this.role === 'host' && typeof d?.sdp === 'string' && this.#pc.signalingState === 'have-local-offer') {
      await this.#pc.setRemoteDescription({ type: 'answer', sdp: d.sdp });
      return;
    }
    if (s.kind === 'ice' && d && typeof d.candidate === 'string') {
      await this.#pc.addIceCandidate(d as RTCIceCandidateInit).catch(() => undefined);
      return;
    }
    if (s.kind === 'box' && typeof s.data === 'string' && this.#key) {
      const frame = await open(this.#key, s.data, this.role === 'host' ? 'g2h' : 'h2g');
      if (frame) this.#frame(frame);
    }
  }

  #frame(frame: unknown) {
    const raw = this.#asm.push(frame);
    if (raw === null) return;
    const m = parseMsg(raw);
    if (m) for (const s of this.#subs) s(m);
  }

  send(m: Msg) {
    if (this.#closed) return;
    const frames = split(JSON.stringify(m), ++this.#sent);
    this.#out = this.#out.then(async () => {
      for (const f of frames) {
        if (this.#closed) return;
        if (this.path === 'direct' && this.#dc.readyState === 'open') {
          if (this.#dc.bufferedAmount > 4 << 20) await new Promise((r) => (this.#dc.onbufferedamountlow = r));
          this.#dc.send(f);
        } else if (this.#key) {
          const box = await seal(this.#key, f, this.role === 'host' ? 'h2g' : 'g2h');
          // сайт пускает ≤ 120 кусков в минуту и ≤ 8 МБ неподтверждённых: упёрлись — ждём, а не рвём связь
          for (let tries = 0; ; tries++) {
            try {
              await this.#signal('box', box);
              break;
            } catch (e) {
              if (tries > 30 || !/Слишком часто|Слишком много запросов|не успевает принимать/.test((e as Error).message)) throw e;
              await new Promise((r) => setTimeout(r, 2000));
            }
          }
        }
      }
    }).catch(() => this.#shut('lost'));
  }

  onMessage(cb: (m: Msg) => void) {
    this.#subs.push(cb);
  }
  onClose(cb: (why: string) => void) {
    this.#closers.push(cb);
  }

  #shut(why: string) {
    if (this.#closed) return;
    this.#closed = true;
    this.#ready(false);
    try {
      this.#dc.close();
      this.#pc.close();
    } catch {
      /* уже закрыто */
    }
    for (const c of this.#closers) c(why);
  }

  close(why = 'left') {
    if (this.#closed) return;
    // напрямую — «пока» сразу по каналу: при закрытии окна запрос к сайту может не успеть
    if (this.path === 'direct' && this.#dc.readyState === 'open') {
      try {
        const bye: Msg = { t: 'bye', nick: '', why: why === 'kicked' || why === 'closed' || why === 'pack' ? why : 'left' };
        for (const f of split(JSON.stringify(bye), ++this.#sent)) this.#dc.send(f);
      } catch {
        /* канал уже рвётся */
      }
    }
    void this.#signal('bye', { why }).catch(() => undefined).then(() => api('DELETE', `studio-duo/sessions/${this.id}`).catch(() => undefined));
    this.#shut(why);
  }
}

/** Хозяин зовёт друга. null — друг не ответил или отказался (тост покажет store). */
export async function connectFriend(host: DuoSession, friend: FriendRef, pack: PackInfo): Promise<Link | null> {
  const [identity, recipe] = await Promise.all([
    invoke<Record<string, unknown> | null>('pack_identity', { slug: host.slug }).catch(() => null),
    invoke<Record<string, unknown> | null>('pack_invite_recipe', { slug: host.slug }).catch(() => null),
  ]);
  const s = await api<{ id: string; token: string; iceServers: RTCIceServer[] }>('POST', 'studio-duo/sessions', { friendId: friend.id, pack, identity, recipe });
  // ждём, пока друг ответит: его ключ придёт в ящик
  const t0 = Date.now();
  for (;;) {
    const v = await api<{ state: string; reason: string | null }>('GET', `studio-duo/sessions/${s.id}`).catch(() => null);
    if (v?.state === 'ready' || v?.state === 'live') break;
    if (v?.state === 'closed' || Date.now() - t0 > ANSWER_WAIT_MS) {
      await api('DELETE', `studio-duo/sessions/${s.id}`).catch(() => undefined);
      return null;
    }
    await new Promise((r) => setTimeout(r, 1500));
  }
  const ch = new Channel(s.id, s.token, s.iceServers ?? [], 'host');
  return (await ch.ready) ? ch : null;
}

/** Приглашения в Студию ко мне. */
export async function duoInbox(): Promise<DuoInvite[]> {
  const r = await api<{ items?: DuoInvite[] }>('GET', 'studio-duo/inbox').catch(() => null);
  return Array.isArray(r?.items) ? r.items : [];
}

export async function declineInvite(id: string) {
  await api('POST', `studio-duo/sessions/${id}/answer`, { accept: false }).catch(() => undefined);
}

/** Гость принял: канал до хозяина. Копию сборки готовит guest.ts заранее. */
export async function acceptInvite(inv: DuoInvite): Promise<Link | null> {
  const s = await api<{ token: string; iceServers: RTCIceServer[] }>('POST', `studio-duo/sessions/${inv.id}/answer`, { accept: true });
  const ch = new Channel(inv.id, s.token, s.iceServers ?? [], 'guest');
  return (await ch.ready) ? ch : null;
}
