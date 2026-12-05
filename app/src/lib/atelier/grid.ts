// «Ателье игроков»: чистая логика холста — кисть с зеркалом, линия между точками (быстрое движение мыши не оставляет
// дыр), заливка, история «отменить / вернуть», черновик, раскладка плаща 64×32. Без DOM — проверяется в grid.test.ts.
// Пиксель — 0xRRGGBB, -1 — прозрачно (только граффити). Раскладка плаща — та же, что на сайте
// (site/public/shared/atelier.mjs capeLayout): мод получает с сайта ровно то, что игрок видел на манекене.
import type { AtelierKind } from '../bridge/atelier';

export const SIZE: Record<AtelierKind, { w: number; h: number; alpha: boolean }> = {
  cape: { w: 10, h: 16, alpha: false },
  graffiti: { w: 16, h: 16, alpha: true },
};
export const CLEAR = -1;
/** Палитра по умолчанию (концепт Ателье 04.12): тёмные, холодные, зелень, тёплые, светлые. */
export const PALETTE = ['#0b0b0e', '#24182c', '#3a3f7a', '#5bc6fa', '#6be0c4', '#3f7f3a', '#ffd36b', '#f2a36c', '#ff6b3d', '#d84a4a', '#b79cff', '#f4efe6', '#8a5a35', '#6c7480'];

export const toNum = (hex: string): number => parseInt(hex.replace('#', '').slice(0, 6), 16) || 0;
export const toHex = (n: number): string => (n < 0 ? 'transparent' : '#' + n.toString(16).padStart(6, '0'));

/** Пустой холст: плащ — тёмно-синий фон (у плаща нет прозрачных клеток), граффити — прозрачный. */
export function blank(kind: AtelierKind): number[] {
  const { w, h, alpha } = SIZE[kind];
  return new Array(w * h).fill(alpha ? CLEAR : toNum('#24182c'));
}

/** Клетки, которые закрасит одно касание кисти (с зеркалом — ещё и отражённая по горизонтали). */
export function brushCells(i: number, w: number, mirror: boolean): number[] {
  const x = i % w, y = Math.floor(i / w);
  return mirror && x !== w - 1 - x ? [i, y * w + (w - 1 - x)] : [i];
}
export function paint(px: number[], w: number, i: number, color: number, mirror = false): number[] {
  const cells = brushCells(i, w, mirror);
  if (cells.every((c) => px[c] === color)) return px;
  const out = px.slice();
  for (const c of cells) out[c] = color;
  return out;
}
/** Клетки прямой между двумя (Брезенхэм) — включая концы. */
export function line(a: number, b: number, w: number): number[] {
  let x0 = a % w, y0 = Math.floor(a / w);
  const x1 = b % w, y1 = Math.floor(b / w);
  const dx = Math.abs(x1 - x0), dy = -Math.abs(y1 - y0), sx = x0 < x1 ? 1 : -1, sy = y0 < y1 ? 1 : -1;
  let e = dx + dy;
  const out: number[] = [];
  for (let n = 0; n < 64; n++) {
    out.push(y0 * w + x0);
    if (x0 === x1 && y0 === y1) break;
    const e2 = 2 * e;
    if (e2 >= dy) { e += dy; x0 += sx; }
    if (e2 <= dx) { e += dx; y0 += sy; }
  }
  return out;
}
/** Заливка связной области одного цвета (по 4 соседям). */
export function fill(px: number[], w: number, i: number, color: number): number[] {
  const from = px[i];
  if (from === undefined || from === color) return px;
  const h = px.length / w, out = px.slice(), stack = [i];
  while (stack.length) {
    const k = stack.pop()!;
    if (out[k] !== from) continue;
    out[k] = color;
    const x = k % w, y = Math.floor(k / w);
    if (x > 0) stack.push(k - 1);
    if (x < w - 1) stack.push(k + 1);
    if (y > 0) stack.push(k - w);
    if (y < h - 1) stack.push(k + w);
  }
  return out;
}

/** История холста: снимок кладётся перед каждым действием (мазок целиком — одно действие). До 60 шагов. */
export class History {
  private back: number[][] = [];
  private fwd: number[][] = [];
  constructor(private max = 60) {}
  push(snap: number[]) {
    this.back.push(snap.slice());
    if (this.back.length > this.max) this.back.shift();
    this.fwd = [];
  }
  undo(cur: number[]): number[] | null {
    const p = this.back.pop();
    if (!p) return null;
    this.fwd.push(cur.slice());
    return p;
  }
  redo(cur: number[]): number[] | null {
    const n = this.fwd.pop();
    if (!n) return null;
    this.back.push(cur.slice());
    return n;
  }
  get canUndo() { return this.back.length > 0; }
  get canRedo() { return this.fwd.length > 0; }
  clear() { this.back = []; this.fwd = []; }
}

/** Что не так с картинкой для отправки (как на сайте: не пустая, не одноцветная) или null. */
export function pictureProblem(px: number[]): string | null {
  const filled = px.filter((p) => p >= 0);
  if (filled.length < Math.ceil(px.length * 0.1)) return 'Картинка почти пустая — нарисуй что-нибудь.';
  if (new Set(filled).size < 2) return 'Одним цветом — это ещё не работа. Добавь рисунок.';
  return null;
}
/** Сколько автор получит с продажи (ворды, вниз). */
export const royalty = (price: number, share: number) => Math.floor((price * share) / 100);

/** Текстура плаща Minecraft 64×32 из рисунка 10×16 (как site/public/shared/atelier.mjs capeLayout). */
export function capeLayout(px: number[]): number[] {
  const out = new Array(64 * 32).fill(CLEAR);
  const set = (x: number, y: number, c: number) => { out[y * 64 + x] = c; };
  const dark = (c: number) => (Math.floor((c >> 16) * 0.7) << 16) | (Math.floor(((c >> 8) & 255) * 0.7) << 8) | Math.floor((c & 255) * 0.7);
  for (let y = 0; y < 16; y++) for (let x = 0; x < 10; x++) {
    const c = px[y * 10 + x];
    set(1 + x, 1 + y, c);
    set(12 + (9 - x), 1 + y, dark(c));
  }
  for (let x = 0; x < 10; x++) { set(1 + x, 0, px[x]); set(11 + x, 0, px[150 + x]); }
  for (let y = 0; y < 16; y++) { set(0, 1 + y, px[y * 10]); set(11, 1 + y, px[y * 10 + 9]); }
  return out;
}

// ---------- Черновик ----------
export interface Draft {
  kind: AtelierKind;
  px: number[];
  name: string;
  price: number;
}
/** Черновик из localStorage — или null, если он испорчен (размер, цвета). */
export function readDraft(raw: string | null, kind: AtelierKind): Draft | null {
  if (!raw) return null;
  try {
    const d = JSON.parse(raw) as Partial<Draft>;
    const { w, h, alpha } = SIZE[kind];
    if (d.kind !== kind || !Array.isArray(d.px) || d.px.length !== w * h) return null;
    if (!d.px.every((p) => Number.isInteger(p) && p <= 0xffffff && (p >= 0 || (alpha && p === CLEAR)))) return null;
    return { kind, px: d.px, name: typeof d.name === 'string' ? d.name.slice(0, 28) : '', price: typeof d.price === 'number' ? d.price : 0 };
  } catch {
    return null;
  }
}
export const draftKey = (kind: AtelierKind) => `vorda.atelier.draft.${kind}`;
