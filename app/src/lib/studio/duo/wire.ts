// Студия вдвоём: как сообщение идёт по проводу. Без сети и Svelte — проверяется тестами.
//  • Нарезка: канал данных WebRTC и ретранслятор сайта берут куски ≤ 60 КБ; снимок сборки при входе бывает в мегабайты.
//  • Шифрование ретранслятора: ключи ECDH P-256 у каждого свои, обмен публичными через сигналинг, общий ключ AES-GCM
//    (HKDF, соль — id сеанса). Сайт пересылает только шифр — прочитать правки он не может. Прямой канал уже под DTLS.
import { MSG_LIMIT } from './logic';

export const CHUNK = 60_000;

/** Кадр: «id|номер|всего|кусок». id — счётчик отправителя. */
export function split(raw: string, id: number, size = CHUNK): string[] {
  const n = Math.max(1, Math.ceil(raw.length / size));
  const out: string[] = [];
  for (let i = 0; i < n; i++) out.push(`${id}|${i}|${n}|${raw.slice(i * size, (i + 1) * size)}`);
  return out;
}

/** Сборка кадров обратно. Чужие данные: номера проверяем, недособранных держим не больше 4, общий размер — до MSG_LIMIT. */
export class Assembler {
  #parts = new Map<string, { n: number; got: number; chunks: string[]; size: number }>();
  constructor(private max = MSG_LIMIT) {}

  push(frame: unknown): string | null {
    if (typeof frame !== 'string') return null;
    const m = /^(\d{1,12})\|(\d{1,6})\|(\d{1,6})\|/.exec(frame);
    if (!m) return null;
    const [head, id, si, sn] = m;
    const i = Number(si);
    const n = Number(sn);
    if (n < 1 || i >= n || n * CHUNK > this.max + CHUNK) return null;
    const body = frame.slice(head.length);
    if (n === 1) return body;
    let p = this.#parts.get(id);
    if (!p) {
      if (this.#parts.size >= 4) this.#parts.delete(this.#parts.keys().next().value!);
      p = { n, got: 0, chunks: new Array(n), size: 0 };
      this.#parts.set(id, p);
    }
    if (p.n !== n || p.chunks[i] !== undefined) return null;
    p.chunks[i] = body;
    p.got++;
    p.size += body.length;
    if (p.size > this.max) {
      this.#parts.delete(id);
      return null;
    }
    if (p.got < n) return null;
    this.#parts.delete(id);
    return p.chunks.join('');
  }
}

// ------------------------------------------------------------------ шифрование ретранслятора

const b64u = (b: ArrayBuffer | Uint8Array) => {
  const u = b instanceof Uint8Array ? b : new Uint8Array(b);
  let s = '';
  for (let i = 0; i < u.length; i += 0x8000) s += String.fromCharCode(...u.subarray(i, i + 0x8000));
  return btoa(s).replace(/\+/g, '-').replace(/\//g, '_').replace(/=+$/, '');
};
const unb64u = (s: string) => {
  const b = atob(s.replace(/-/g, '+').replace(/_/g, '/'));
  const u = new Uint8Array(b.length);
  for (let i = 0; i < b.length; i++) u[i] = b.charCodeAt(i);
  return u;
};

export interface KeyPair {
  pair: CryptoKeyPair;
  /** публичный ключ для сигналинга (base64url, 65 байт raw) */
  pub: string;
}

export async function newKeys(): Promise<KeyPair> {
  const pair = await crypto.subtle.generateKey({ name: 'ECDH', namedCurve: 'P-256' }, false, ['deriveBits']);
  return { pair, pub: b64u(await crypto.subtle.exportKey('raw', pair.publicKey)) };
}

/** Общий ключ сеанса из своей пары и чужого публичного. Соль — id сеанса: ключ не годится для другого сеанса. */
export async function sharedKey(mine: KeyPair, theirPub: string, sessionId: string): Promise<CryptoKey> {
  if (!/^[A-Za-z0-9_-]{80,100}$/.test(theirPub)) throw new Error('Ключ друга повреждён.');
  const their = await crypto.subtle.importKey('raw', unb64u(theirPub), { name: 'ECDH', namedCurve: 'P-256' }, false, []);
  const bits = await crypto.subtle.deriveBits({ name: 'ECDH', public: their }, mine.pair.privateKey, 256);
  const hk = await crypto.subtle.importKey('raw', bits, 'HKDF', false, ['deriveKey']);
  return crypto.subtle.deriveKey(
    { name: 'HKDF', hash: 'SHA-256', salt: new TextEncoder().encode(`vorda-studio-duo:${sessionId}`), info: new TextEncoder().encode('relay v1') },
    hk,
    { name: 'AES-GCM', length: 256 },
    false,
    ['encrypt', 'decrypt'],
  );
}

/** Отпечаток пары ключей — одинаковый у обоих: можно сверить голосом («у меня 4F-21-9A»), если хочется. */
export async function keyCheck(a: string, b: string): Promise<string> {
  const [x, y] = [a, b].sort();
  const d = new Uint8Array(await crypto.subtle.digest('SHA-256', new TextEncoder().encode(`${x}.${y}`)));
  return [...d.slice(0, 3)].map((n) => n.toString(16).padStart(2, '0').toUpperCase()).join('-');
}

/** Зашифровать кадр: base64url(iv 12 байт ‖ шифр). AAD — направление, чтобы кадр нельзя было вернуть отправителю. */
export async function seal(key: CryptoKey, text: string, dir: 'h2g' | 'g2h'): Promise<string> {
  const iv = crypto.getRandomValues(new Uint8Array(12));
  const ct = await crypto.subtle.encrypt({ name: 'AES-GCM', iv, additionalData: new TextEncoder().encode(dir) }, key, new TextEncoder().encode(text));
  const out = new Uint8Array(12 + ct.byteLength);
  out.set(iv);
  out.set(new Uint8Array(ct), 12);
  return b64u(out);
}

export async function open(key: CryptoKey, box: string, dir: 'h2g' | 'g2h'): Promise<string | null> {
  try {
    const u = unb64u(box);
    if (u.length < 13 + 16) return null;
    const pt = await crypto.subtle.decrypt({ name: 'AES-GCM', iv: u.subarray(0, 12), additionalData: new TextEncoder().encode(dir) }, key, u.subarray(12));
    return new TextDecoder().decode(pt);
  } catch {
    return null;
  }
}
