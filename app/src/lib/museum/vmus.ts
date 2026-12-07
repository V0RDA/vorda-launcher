// «Музей построек»: строгий разбор файла VMUS v1 в лаунчере (docs/features/museum.md, §3). Тот же набор правил,
// что в моде (core/MuseumFormat.java), ядре (src-tauri/src/museum.rs) и на сайте (lib/museum-format.mjs); все четыре
// проверяются на общих образцах docs/features/museum-samples/. Распаковка — потоком, ровно в ожидаемый размер.

export const VMUS = { version: 1, maxSide: 64, maxPalette: 4096, maxFile: 300_000, maxPacked: 262_144, maxEntry: 200, maxTitleBytes: 96, maxTitleChars: 48 } as const;

export interface Build {
  sx: number;
  sy: number;
  sz: number;
  title: string;
  mc: string;
  palette: string[];
  /** (y * sz + z) * sx + x; 0 — воздух */
  indices: Uint8Array | Uint16Array;
  blocks: number;
}

export class VmusError extends Error {}
const bad = (m: string): never => {
  throw new VmusError(m);
};
const BROKEN = 'Файл постройки повреждён.';

const NS = /^[a-z0-9_.-]{1,32}$/,
  PATH = /^[a-z0-9_./-]{1,64}$/,
  WORD = /^[a-z0-9_]{1,32}$/,
  MC = /^[0-9a-z.-]{1,16}$/;
// eslint-disable-next-line no-control-regex
const CTRL = /[\u0000-\u001f\u007f-\u009f​-‏‪-‮⁠-⁩﻿]/;

export function validState(s: string): boolean {
  if (typeof s !== 'string' || s.length < 3 || s.length > VMUS.maxEntry) return false;
  for (let i = 0; i < s.length; i++) {
    const c = s.charCodeAt(i);
    if (c < 0x21 || c > 0x7e) return false;
  }
  let head = s,
    props: string | null = null;
  const open = s.indexOf('[');
  if (open >= 0) {
    if (!s.endsWith(']')) return false;
    head = s.slice(0, open);
    props = s.slice(open + 1, -1);
  }
  const colon = head.indexOf(':');
  if (colon < 0) return false;
  const ns = head.slice(0, colon),
    path = head.slice(colon + 1);
  if (!NS.test(ns) || !PATH.test(path) || path.includes('..') || path.startsWith('/') || path.endsWith('/') || path.includes('//')) return false;
  if (props === null) return true;
  const pairs = props.split(',');
  if (!props || pairs.length > 16) return false;
  let prev = '';
  for (const p of pairs) {
    const eq = p.indexOf('=');
    if (eq < 0) return false;
    const k = p.slice(0, eq),
      v = p.slice(eq + 1);
    if (!WORD.test(k) || !WORD.test(v) || k <= prev) return false;
    prev = k;
  }
  return true;
}

/** Название: NFC, одиночные пробелы, без «невидимых» символов, ≤ 48 символов и ≤ 96 байт. */
export function cleanTitle(t: string): string {
  const s = String(t ?? '')
    .normalize('NFC')
    .replace(/\s+/g, ' ')
    .trim();
  if (CTRL.test(s)) bad('В названии есть недопустимые символы.');
  if ([...s].length > VMUS.maxTitleChars || new TextEncoder().encode(s).length > VMUS.maxTitleBytes) bad('Название длиннее 48 символов.');
  return s;
}

let CRC: Uint32Array | null = null;
export function crc32(b: Uint8Array, to: number): number {
  if (!CRC) {
    CRC = new Uint32Array(256);
    for (let n = 0; n < 256; n++) {
      let c = n;
      for (let k = 0; k < 8; k++) c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1;
      CRC[n] = c >>> 0;
    }
  }
  let c = 0xffffffff;
  for (let i = 0; i < to; i++) c = CRC[(c ^ b[i]) & 0xff] ^ (c >>> 8);
  return (c ^ 0xffffffff) >>> 0;
}

async function inflateExact(bytes: Uint8Array, want: number): Promise<Uint8Array> {
  const out = new Uint8Array(want);
  let at = 0;
  const reader = new Blob([bytes as BlobPart]).stream().pipeThrough(new DecompressionStream('deflate')).getReader();
  try {
    for (;;) {
      let chunk: ReadableStreamReadResult<Uint8Array>;
      try {
        chunk = await reader.read();
      } catch {
        return bad(BROKEN);
      }
      if (chunk.done) break;
      if (at + chunk.value.length > want) bad('Постройка распаковывается больше заявленного размера.');
      out.set(chunk.value, at);
      at += chunk.value.length;
    }
  } finally {
    reader.cancel().catch(() => {});
  }
  if (at !== want) bad(BROKEN);
  return out;
}

export async function decodeVmus(b: Uint8Array): Promise<Build> {
  if (!(b instanceof Uint8Array)) bad(BROKEN);
  if (b.length > VMUS.maxFile) bad('Файл постройки больше 300 КБ.');
  if (b.length < 20) bad(BROKEN);
  if (b[0] !== 0x56 || b[1] !== 0x4d || b[2] !== 0x55 || b[3] !== 0x53) bad('Это не файл постройки VORDA.');
  if (b[4] !== VMUS.version) bad('Постройка сохранена в новой версии формата. Обнови лаунчер.');
  const end = b.length - 4;
  if (crc32(b, end) !== (b[end] | (b[end + 1] << 8) | (b[end + 2] << 16) | (b[end + 3] << 24)) >>> 0 || b[5] !== 0) bad(BROKEN);
  const sx = b[6],
    sy = b[7],
    sz = b[8];
  for (const s of [sx, sy, sz]) if (s < 1 || s > VMUS.maxSide) bad('Постройка больше 64 блоков по одной из сторон.');
  let at = 9;
  const need = (n: number) => {
    if (at + n > end) bad(BROKEN);
  };
  need(2);
  const n = b[at] | (b[at + 1] << 8);
  at += 2;
  if (n < 1 || n > VMUS.maxPalette) bad('В постройке слишком много разных блоков.');
  need(1);
  const tl = b[at++];
  if (tl > VMUS.maxTitleBytes) bad(BROKEN);
  need(tl);
  let title = '';
  try {
    title = new TextDecoder('utf-8', { fatal: true }).decode(b.subarray(at, at + tl));
  } catch {
    bad(BROKEN);
  }
  at += tl;
  if (cleanTitle(title) !== title) bad(BROKEN);
  need(1);
  const ml = b[at++];
  need(ml);
  const mc = String.fromCharCode(...b.subarray(at, at + ml));
  at += ml;
  if (!MC.test(mc)) bad(BROKEN);
  const palette: string[] = [],
    seen = new Set<string>();
  for (let i = 0; i < n; i++) {
    need(1);
    const l = b[at++];
    need(l);
    const s = String.fromCharCode(...b.subarray(at, at + l));
    at += l;
    if (!validState(s) || seen.has(s)) bad('В постройке есть блок с недопустимым именем.');
    seen.add(s);
    palette.push(s);
  }
  if (palette[0] !== 'minecraft:air') bad(BROKEN);
  need(4);
  const pl = (b[at] | (b[at + 1] << 8) | (b[at + 2] << 16) | (b[at + 3] << 24)) >>> 0;
  at += 4;
  if (pl < 1 || pl > VMUS.maxPacked || at + pl !== end) bad(BROKEN);
  const w = n <= 256 ? 1 : 2,
    count = sx * sy * sz;
  const raw = await inflateExact(b.subarray(at, at + pl), count * w);
  const indices = w === 1 ? raw : new Uint16Array(count);
  if (w === 2) for (let i = 0; i < count; i++) indices[i] = raw[i * 2] | (raw[i * 2 + 1] << 8);
  let blocks = 0;
  for (let i = 0; i < count; i++) {
    const v = indices[i];
    if (v >= n) bad(BROKEN);
    if (v) blocks++;
  }
  if (!blocks) bad('Постройка пустая.');
  return { sx, sy, sz, title, mc, palette, indices, blocks };
}

export function fromBase64(s: string): Uint8Array {
  if (typeof s !== 'string' || s.length > 420_000 || !/^[A-Za-z0-9+/]*={0,2}$/.test(s)) bad(BROKEN);
  const bin = atob(s);
  const out = new Uint8Array(bin.length);
  for (let i = 0; i < bin.length; i++) out[i] = bin.charCodeAt(i);
  return out;
}

export function fingerprint(m: Pick<Build, 'sx' | 'sy' | 'sz' | 'palette' | 'indices'>): string {
  let h = 0x811c9dc5;
  const count = m.sx * m.sy * m.sz;
  for (let i = 0; i < count; i++) {
    const v = m.palette[m.indices[i]];
    for (let j = 0; j < v.length; j++) {
      h ^= v.charCodeAt(j);
      h = Math.imul(h, 0x01000193) >>> 0;
    }
    h ^= 0x0a;
    h = Math.imul(h, 0x01000193) >>> 0;
  }
  return h.toString(16).padStart(8, '0');
}
