// Крылья без своей модели мода (27.11, «Радужные» и «Пустоты»): раньше рисовались плоскими SVG-«бантиками» сбоку
// у руки. Теперь берётся воксельная модель той же формы (wings:<m>, по умолчанию angel) и перекрашивается:
// радуга — полосами вдоль крыла, «пустота» — тёмное тело и светящийся контур; остальное — по палитре вещи.
// Получается обычная модель мода: крепится к спине, объёмная, машет (VoxPart), миниатюра — как у остальных.
// Чистые функции — procWings.test.ts.
import { bytes, type VChunk, type VModel } from './vox';
import { palette } from './palettes';

const hex = (h: string): [number, number, number] => {
  const n = parseInt(h.replace('#', '').slice(0, 6), 16);
  return [(n >> 16) & 255, (n >> 8) & 255, n & 255];
};
const lerp = (a: number[], b: number[], t: number) => a.map((v, i) => Math.round(v + (b[i] - v) * t));
const lum = (p: number[]) => (0.299 * p[0] + 0.587 * p[1] + 0.114 * p[2]) / 255;
function hsl(h: number, s: number, l: number): [number, number, number] {
  const f = (n: number) => {
    const k = (n + h / 30) % 12, a = s * Math.min(l, 1 - l);
    return Math.round(255 * (l - a * Math.max(-1, Math.min(k - 3, 9 - k, 1))));
  };
  return [f(0), f(8), f(4)];
}

/** Перекраска одного куска: новая палитра и индексы цветов; координаты и маски граней — те же. */
export function recolorChunk(ch: VChunk, scheme: string): VChunk {
  const b = bytes(ch.vox);
  let lo = 1, hi = 0, x0 = 127, x1 = -128;
  const i8 = (v: number) => (v > 127 ? v - 256 : v);
  for (let i = 0; i + 4 < b.length; i += 5) {
    const L = lum(ch.pal[b[i + 3]] ?? [200, 200, 200]);
    lo = Math.min(lo, L);
    hi = Math.max(hi, L);
    x0 = Math.min(x0, i8(b[i]));
    x1 = Math.max(x1, i8(b[i]));
  }
  const pal: number[][] = [], index = new Map<string, number>();
  const put = (c: number[]) => {
    const k = c.join(',');
    let n = index.get(k);
    if (n === undefined) index.set(k, (n = pal.length)), pal.push(c);
    return n;
  };
  const [c1, c2, c3] = palette(scheme, 'white').map(hex);
  const out = new Uint8Array(b.length);
  out.set(b);
  for (let i = 0; i + 4 < b.length; i += 5) {
    const t = hi > lo ? (lum(ch.pal[b[i + 3]] ?? [200, 200, 200]) - lo) / (hi - lo) : 1;
    // вдоль крыла: в кусках мода основание — у меньшего x, кончик — у большего (вторая половина — зеркало узла)
    const along = x1 > x0 ? (i8(b[i]) - x0) / (x1 - x0) : 0;
    let c: number[];
    if (scheme === 'rainbow') c = [...hsl(Math.min(5, Math.floor(along * 6)) * 54, 0.82, 0.36 + 0.3 * t), 255, 0];
    else if (scheme === 'void') c = t < 0.18 ? [...c3, 255, 1] : [...lerp(c2, c1, Math.min(1, t * 1.3)), 255, 0];
    else c = [...(t < 0.5 ? lerp(c2, c1, t * 2) : lerp(c1, c3, (t - 0.5) * 2)), 255, 0];
    out[i + 3] = put(c);
  }
  let s = '';
  for (let i = 0; i < out.length; i++) s += String.fromCharCode(out[i]);
  return { ...ch, pal, vox: btoa(s) };
}

const made = new Map<string, VModel>();
/** Модель для крыльев без своей: форма wings:<m> (или angel), перекрашенная схемой p. */
export function procWings(models: Record<string, VModel>, m: string, scheme: string): VModel | null {
  const key = `${m}|${scheme}`;
  const hit = made.get(key);
  if (hit) return hit;
  const base = models['wings:' + m] ?? models['wings:angel'];
  if (!base) return null;
  const model: VModel = { parts: base.parts.map((p) => ({ ...p, chunks: p.chunks.map((ch) => recolorChunk(ch, scheme)) })) };
  made.set(key, model);
  return model;
}

/** Модели мода + крылья без своей модели (по строкам каталога: slot wings, m — форма, p — схема цвета). */
export function withProcWings(models: Record<string, VModel>, items: { key: string; slot: string; m: string; p: string }[]): Record<string, VModel> {
  let out: Record<string, VModel> | null = null;
  for (const it of items) {
    if (it.slot !== 'wings' || models[it.key]) continue;
    const pm = procWings(models, it.m, it.p);
    if (pm) (out ??= { ...models })[it.key] = pm;
  }
  return out ?? models;
}
