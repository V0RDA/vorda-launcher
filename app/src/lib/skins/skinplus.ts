// VORDA Skin+ в лаунчере: каталог мода (public/skinplus/catalog.json — тот же файл, что в jar), выбор игрока,
// перекраска, кадры лица и моргание, пределы и цены. Формулы — те же, что в моде (core/SkinPlus.java):
// shade, blink, texAt. Чистые функции — skinplus.test.ts. Формат — docs/reports/skins.md.
import type { Rarity, WItem } from '../workshop/catalog';

export type Vec3 = [number, number, number];
export interface Chunk {
  s: number;
  pal: number[][];
  vox: string;
  tint?: ([string, number] | null)[];
}
export interface Piece {
  bone: string;
  piece: string;
  parent?: string;
  pivot?: Vec3;
  rot?: Vec3;
  sway?: { hang: number; lag: number; max: number; bounce?: number };
  replaces?: boolean;
  mirror?: boolean;
  hideUnderHat?: boolean;
  chunk: Chunk;
}
interface Base {
  name: string;
  rarity: Rarity;
  price: number;
  about: string;
}
export interface PartDef extends Base {
  style?: string;
  slot?: string;
  voxels: number;
  pieces: Piece[];
}
export interface FaceDef extends Base {
  size: number;
  pal: number[][];
  tint: ([string, number] | null)[];
  frames: Record<string, [string, string, string]>;
  expressions: { id: string; name: string }[];
}
export interface BodyDef {
  name: string;
  about: string;
  slim: boolean | null;
  replaces: string[];
  pieces: { bone: string; box: [number, number, number, number, number, number]; proj: 'front' | 'normal' }[];
  rarity: Rarity;
  price: number;
}
export interface LookDef extends Base {
  style: string;
  slim: boolean;
  body: string;
  hair: string | null;
  face: string | null;
  expr: string;
  acc: string[];
  colors: Partial<Record<Role, string>>;
  skin: string;
  voxels: number;
  partsPrice: number;
}
export interface Catalog {
  schemaVersion: 1;
  minor: number;
  kind: 'vorda-skinplus-catalog';
  limits: { pieces: number; voxels: number; headPiece: number; otherPiece: number };
  hair: Record<string, PartDef>;
  acc: Record<string, PartDef>;
  faces: Record<string, FaceDef>;
  bodies: Record<string, BodyDef>;
  looks: Record<string, LookDef>;
}

export type Role = 'hair' | 'eyes' | 'accent' | 'skin';
export const ROLES: Role[] = ['hair', 'eyes', 'accent', 'skin'];
/** Выбор игрока — то, что уходит в игру (отдельный файл config/vorda-skinplus.json, не vorda-wardrobe.json) и другим игрокам: только id. */
export interface Selection {
  v: 1;
  look?: string;
  body: string;
  hair: string | null;
  face: string | null;
  expr: string;
  acc: string[];
  colors: Partial<Record<Role, string>>;
}
export const EMPTY: Selection = { v: 1, body: 'base', hair: null, face: null, expr: 'neutral', acc: [], colors: {} };
export const MAX_ACC = 4;

let cache: Promise<Catalog> | null = null;
export function loadCatalog(): Promise<Catalog> {
  cache ??= fetch('/skinplus/catalog.json').then((r) => {
    if (!r.ok) throw new Error('catalog ' + r.status);
    return r.json() as Promise<Catalog>;
  });
  return cache;
}

/* ---------- цвета ---------- */
export const hexToInt = (h: string) => parseInt(h.slice(1), 16);
export const intToHex = (n: number) => '#' + (n & 0xffffff).toString(16).padStart(6, '0');
/** Как SkinPlus.shade: k > 1 — светлее с уходом в белый. */
export function shade(rgb: number, k: number): number {
  let out = 0;
  for (const sh of [16, 8, 0]) {
    const v = (rgb >> sh) & 255;
    const n = k <= 1 ? v * k : v * k + (255 - v) * Math.min(1, k - 1) * 0.25;
    out |= Math.max(0, Math.min(255, Math.round(n))) << sh;
  }
  return out;
}
/** Палитра детали с перекраской ролей: [r, g, b, a, свечение, материал]. */
export function tintPal(ch: Chunk, colors: Partial<Record<Role, string>>): number[][] {
  return ch.pal.map((p, i) => {
    const t = ch.tint?.[i];
    const c = t && colors[t[0] as Role];
    if (!c) return p;
    const n = shade(hexToInt(c), t[1]);
    return [(n >> 16) & 255, (n >> 8) & 255, n & 255, ...p.slice(3)];
  });
}
/** Цвета по умолчанию у детали — цвета её палитры с ролью (для образа — его colors). */
export function colorsOf(sel: Selection, cat: Catalog): Partial<Record<Role, string>> {
  const look = sel.look ? cat.looks[sel.look] : null;
  return { ...(look?.colors ?? {}), ...sel.colors };
}

/* ---------- выбор ---------- */
export function fromLook(cat: Catalog, id: string): Selection {
  const l = cat.looks[id];
  return { v: 1, look: id, body: l.body, hair: l.hair, face: l.face, expr: l.expr, acc: [...l.acc], colors: { ...l.colors } };
}
const ID = /^[a-z0-9-]{1,40}$/;
const EXPR = /^[a-z]{1,16}$/;
const HEX = /^#[0-9a-fA-F]{6}$/;
/** Те же правила, что SkinPlus.validIds в моде: только id, ≤ 4 аксессуаров, цвета #rrggbb, ≤ 1024 символов. */
export function validIds(o: unknown): boolean {
  if (!o || typeof o !== 'object' || Array.isArray(o)) return false;
  if (JSON.stringify(o).length > 1024) return false;
  const r = o as Record<string, unknown>;
  if (r.v !== 1) return false;
  for (const [k, v] of Object.entries(r)) {
    if (k === 'v') continue;
    if (k === 'body' || k === 'hair' || k === 'face' || k === 'look') { if (typeof v !== 'string' || !ID.test(v)) return false; }
    else if (k === 'expr') { if (typeof v !== 'string' || !EXPR.test(v)) return false; }
    else if (k === 'acc') { if (!Array.isArray(v) || v.length > MAX_ACC || !v.every((x) => typeof x === 'string' && ID.test(x))) return false; }
    else if (k === 'colors') {
      if (!v || typeof v !== 'object' || Array.isArray(v)) return false;
      for (const [rk, rv] of Object.entries(v)) if (!ROLES.includes(rk as Role) || typeof rv !== 'string' || !HEX.test(rv)) return false;
    } else return false;
  }
  return true;
}
/** Поле для гардероба и сети: без пустых значений. */
export function toWire(sel: Selection): Record<string, unknown> {
  const o: Record<string, unknown> = { v: 1 };
  if (sel.look) o.look = sel.look;
  o.body = sel.body;
  if (sel.hair) o.hair = sel.hair;
  if (sel.face) o.face = sel.face;
  if (sel.expr && sel.expr !== 'neutral') o.expr = sel.expr;
  if (sel.acc.length) o.acc = sel.acc.slice(0, MAX_ACC);
  const colors = Object.fromEntries(Object.entries(sel.colors).filter(([, v]) => v && HEX.test(v)));
  if (Object.keys(colors).length) o.colors = colors;
  return o;
}

/** Пределы формата: детали и воксели выбора. */
export function budget(cat: Catalog, sel: Selection) {
  const parts = [sel.hair ? cat.hair[sel.hair] : null, ...sel.acc.map((a) => cat.acc[a])].filter(Boolean) as PartDef[];
  const voxels = parts.reduce((s, p) => s + p.voxels, 0), pieces = parts.reduce((s, p) => s + p.pieces.length, 0);
  return { voxels, pieces, ok: voxels <= cat.limits.voxels && pieces <= cat.limits.pieces && sel.acc.length <= MAX_ACC };
}

/* ---------- витрина: вещи Мастерской ---------- */
export type Sub = 'look' | 'hair' | 'face' | 'body' | 'acc';
/** Ключ вещи на сайте и в Мастерской: skin:plus-<id> (slot skin, sub — вид). */
export const keyOf = (id: string) => `skin:plus-${id}`;
export function items(cat: Catalog): WItem[] {
  const mk = (id: string, d: Base, sub: Sub): WItem => ({
    key: keyOf(id), slot: 'skin', id: 'plus-' + id, name: d.name, rarity: d.rarity, sub, m: 'skinplus', p: id, kind: null,
    source: d.price > 0 ? 'shop' : 'free', price: d.price > 0 ? d.price : null, how: null, streak: null, soon: false, duo: false, small: false,
    aura: null, owned: d.price === 0, origin: null, ref: null, about: d.about, pose: 0,
  });
  return [
    ...Object.entries(cat.looks).map(([id, d]) => mk(id, d, 'look')),
    ...Object.entries(cat.hair).map(([id, d]) => mk(id, d, 'hair')),
    ...Object.entries(cat.faces).map(([id, d]) => mk(id, d, 'face')),
    ...Object.entries(cat.acc).map(([id, d]) => mk(id, d, 'acc')),
  ];
}
/**
 * Что купить для выбора: образ целиком (если выбран и его части не поменяны) или платные части по отдельности.
 * owned — ключи купленного.
 */
export function toBuy(cat: Catalog, sel: Selection, owned: Set<string>): string[] {
  const look = sel.look ? cat.looks[sel.look] : null;
  const same = look && look.hair === sel.hair && look.face === sel.face && look.acc.join() === sel.acc.join();
  if (look && same) return look.price > 0 && !owned.has(keyOf(sel.look!)) ? [keyOf(sel.look!)] : [];
  // образ, если он куплен, открывает свои части
  const fromLook = new Set<string>();
  for (const [id, l] of Object.entries(cat.looks)) if (owned.has(keyOf(id))) [l.hair, l.face, ...l.acc].forEach((p) => p && fromLook.add(p));
  const need: string[] = [];
  const add = (id: string | null, d: Base | undefined) => { if (id && d && d.price > 0 && !owned.has(keyOf(id)) && !fromLook.has(id)) need.push(keyOf(id)); };
  add(sel.hair, sel.hair ? cat.hair[sel.hair] : undefined);
  add(sel.face, sel.face ? cat.faces[sel.face] : undefined);
  for (const a of sel.acc) add(a, cat.acc[a]);
  return need;
}
/**
 * VORDA Skin+ входит в VORDA+ (решение владельца 22.11): с активной подпиской все платные вещи Skin+ — свои, отдельно
 * их не купить. Сайт кладёт их и в токен прав (мод видит). Без подписки — то, что куплено раньше, остаётся своим.
 */
export function withPlus(owned: Set<string>, cat: Catalog | null, plus: boolean): Set<string> {
  if (!plus || !cat) return owned;
  return new Set([...owned, ...items(cat).map((i) => i.key)]);
}

export function priceOf(cat: Catalog, keys: string[]): number {
  let sum = 0;
  for (const k of keys) {
    const id = k.replace('skin:plus-', '');
    sum += (cat.looks[id] ?? cat.hair[id] ?? cat.faces[id] ?? cat.acc[id])?.price ?? 0;
  }
  return sum;
}

/* ---------- лицо и моргание ---------- */
/** Кадр лица size×size RGBA (как SkinPlus.faceFrame): роли skin/eyes/hair перекрашиваются. */
export function faceFrame(f: FaceDef, expr: string, phase: number, colors: Partial<Record<Role, string>>, skinTone: number | null): Uint8ClampedArray {
  const frames = f.frames[expr] ?? f.frames.neutral;
  const idx = bytes(frames[Math.max(0, Math.min(2, phase))]);
  const pal = f.pal.map((p, i) => {
    const t = f.tint[i];
    if (!t) return p;
    const base = t[0] === 'skin' ? skinTone : colors[t[0] as Role] ? hexToInt(colors[t[0] as Role]!) : null;
    if (base === null || base === undefined) return p;
    const n = shade(base, t[1]);
    return [(n >> 16) & 255, (n >> 8) & 255, n & 255, p[3]];
  });
  const out = new Uint8ClampedArray(idx.length * 4);
  idx.forEach((c, i) => out.set([pal[c][0], pal[c][1], pal[c][2], pal[c][3]], i * 4));
  return out;
}
/** Фаза моргания 0/1/2 — как SkinPlus.blink (окна по 4 с, сдвиг по seed). */
export function blink(seed: number, ms: number): number {
  const bucket = Math.floor(ms / 4000);
  let ph = phaseIn(seed, bucket, ms);
  if (ph === 0) ph = phaseIn(seed, bucket - 1, ms);
  return ph;
}
function rnd(seed: number, n: number) {
  let h = (Math.imul(seed | 0, 0x9e3779b1) ^ Math.imul(n | 0, 0x85ebca6b)) >>> 0;
  h ^= h >>> 15; h = Math.imul(h, 0x2c1b3c6d) >>> 0; h ^= h >>> 12;
  return (h >>> 0) / 4294967296;
}
function phaseIn(seed: number, bucket: number, ms: number) {
  const start = bucket * 4000 + Math.floor(rnd(seed, bucket) * 3000);
  let ph = phaseAt(ms - start);
  if (ph === 0 && rnd(seed ^ 0x5bd1e995, bucket) < 0.15) ph = phaseAt(ms - start - 320);
  return ph;
}
const phaseAt = (t: number) => (t < 0 ? 0 : t < 50 ? 1 : t < 150 ? 2 : t < 210 ? 1 : 0);
/** Тон кожи со скина: среднее щёк лица 8×8 (строка 5, столбцы 1 и 6), как SkinPlus.skinTone. */
export function skinTone(rgba: Uint8ClampedArray): number | null {
  const at = (x: number, y: number) => (y * 64 + x) * 4;
  const a = at(9, 13), b = at(14, 13);
  if (rgba[a + 3] < 128 || rgba[b + 3] < 128) return null;
  return (((rgba[a] + rgba[b]) >> 1) << 16) | (((rgba[a + 1] + rgba[b + 1]) >> 1) << 8) | ((rgba[a + 2] + rgba[b + 2]) >> 1);
}

/**
 * Перекраска кожи скина в тон target (27.11: «цвет кожи не меняется» — раньше тон красил только веки на лице).
 * Кожа — пиксели, близкие к тону щёк (tone) по оттенку и насыщенности, светлота в пределах 0,45–1,6 от тона; их
 * светотень сохраняется (новый = target × яркость пикселя / яркость тона). Одежда, глаза, волосы не трогаются.
 * Меняет data на месте, возвращает число перекрашенных пикселей.
 */
export function recolorSkin(data: Uint8ClampedArray, tone: number, target: number): number {
  const t = [(tone >> 16) & 255, (tone >> 8) & 255, tone & 255], n = [(target >> 16) & 255, (target >> 8) & 255, target & 255];
  const L = (r: number, g: number, b: number) => 0.299 * r + 0.587 * g + 0.114 * b;
  const lt = Math.max(1, L(t[0], t[1], t[2]));
  // оттенок как доли каналов: кожа разной светлоты имеет близкие доли
  const share = (r: number, g: number, b: number) => { const s = r + g + b || 1; return [r / s, g / s, b / s]; };
  const ts = share(t[0], t[1], t[2]);
  let count = 0;
  for (let i = 0; i < data.length; i += 4) {
    if (data[i + 3] < 128) continue;
    const r = data[i], g = data[i + 1], b = data[i + 2];
    const k = L(r, g, b) / lt;
    if (k < 0.45 || k > 1.6) continue;
    const s = share(r, g, b);
    if (Math.abs(s[0] - ts[0]) + Math.abs(s[1] - ts[1]) + Math.abs(s[2] - ts[2]) > 0.09) continue;
    data[i] = Math.min(255, Math.round(n[0] * k));
    data[i + 1] = Math.min(255, Math.round(n[1] * k));
    data[i + 2] = Math.min(255, Math.round(n[2] * k));
    count++;
  }
  return count;
}

/* ---------- UV формы тела (SkinPlus.texAt) ---------- */
const BONE_PART: Record<string, [number, number, number]> = {
  belly: [1, 0, 12], chest: [1, 0, 6], head: [0, 0, 0], rightArm: [2, 0, 0], rightForearm: [2, -1, 4], rightHand: [2, -1, 8],
  leftArm: [3, 0, 0], leftForearm: [3, 1, 4], leftHand: [3, 1, 8], rightLeg: [4, 0, 0], rightShin: [4, 0, 6], rightFoot: [4, 0, 10],
  leftLeg: [5, 0, 0], leftShin: [5, 0, 6], leftFoot: [5, 0, 10],
};
const PART = [[0, 0, 8, 8, 8, -4, -8, -4], [16, 16, 8, 12, 4, -4, 0, -2], [40, 16, 4, 12, 4, -3, -2, -2], [32, 48, 4, 12, 4, -1, -2, -2], [0, 16, 4, 12, 4, -2, 0, -2], [16, 48, 4, 12, 4, -2, 0, -2]];
/** Грани: 0 −x, 1 +x, 2 верх, 3 низ, 4 перёд (−z), 5 зад. */
export function texAt(bone: string, slim: boolean, face: number, x: number, y: number, z: number): [number, number] {
  const bp = BONE_PART[bone], P = PART[bp[0]];
  const w = slim && (bp[0] === 2 || bp[0] === 3) ? 3 : P[2], h = P[3], d = P[4];
  const x0 = P[5] + (slim && bp[0] === 2 ? 1 : 0), y0 = P[6], z0 = P[7], e = 0.001;
  const cl = (v: number, a: number, b: number) => Math.max(a, Math.min(b, v));
  const px = cl(x + bp[1], x0 + e, x0 + w - e) - x0, py = cl(y + bp[2], y0 + e, y0 + h - e) - y0, pz = cl(z, z0 + e, z0 + d - e) - z0;
  const [u, v] = P;
  switch (face) {
    case 0: return [u + (d - pz), v + d + py];
    case 1: return [u + d + w + pz, v + d + py];
    case 2: return [u + d + px, v + (d - pz)];
    case 3: return [u + d + w + px, v + pz];
    case 4: return [u + d + px, v + d + py];
    default: return [u + 2 * d + w + (w - px), v + d + py];
  }
}

export function bytes(b64: string): Uint8Array {
  const s = atob(b64);
  const out = new Uint8Array(s.length);
  for (let i = 0; i < s.length; i++) out[i] = s.charCodeAt(i);
  return out;
}

/* ---------- сохранение (мок, до поля skinPlus в Look): localStorage ---------- */
const STORE = 'vorda.skinplus';
export function loadSaved(): Selection | null {
  try {
    const o = JSON.parse(localStorage.getItem(STORE) ?? 'null');
    return validIds(o) ? { ...EMPTY, ...o, acc: o.acc ?? [], colors: o.colors ?? {} } : null;
  } catch {
    return null;
  }
}
export function save(sel: Selection) {
  try {
    localStorage.setItem(STORE, JSON.stringify(toWire(sel)));
  } catch {
    /* приватный режим — не страшно, выбор остаётся до перезапуска */
  }
}
