// Общие помощники фонов: детерминированный шум и цвета. Без DOM — проверяются тестами.

/** Псевдослучайные числа по зерну (mulberry32): одинаковые на любом ПК. */
export function rng(seed: number): () => number {
  let a = seed >>> 0;
  return () => {
    a = (a + 0x6d2b79f5) >>> 0;
    let t = a;
    t = Math.imul(t ^ (t >>> 15), t | 1);
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

/** Хэш клетки (x, y) с зерном → [0, 1). */
export function hash(x: number, y: number, s = 0): number {
  let h = Math.imul(x | 0, 374761393) ^ Math.imul(y | 0, 668265263) ^ Math.imul(s | 0, 2147483647);
  h = Math.imul(h ^ (h >>> 13), 1274126177);
  h ^= h >>> 16;
  return (h >>> 0) / 4294967296;
}

const smooth = (t: number) => t * t * (3 - 2 * t);

/** Гладкий одномерный шум значений → [0, 1). */
export function noise1(x: number, s = 0): number {
  const i = Math.floor(x);
  const f = x - i;
  return hash(i, 0, s) + (hash(i + 1, 0, s) - hash(i, 0, s)) * smooth(f);
}

/** Фрактальный шум (несколько октав) → примерно [0, 1). */
export function fbm1(x: number, s = 0, oct = 4): number {
  let v = 0;
  let a = 0.5;
  let n = 0;
  for (let o = 0; o < oct; o++) {
    v += noise1(x, s + o * 101) * a;
    n += a;
    x *= 2.03;
    a *= 0.5;
  }
  return v / n;
}

/** Гладкий двумерный шум значений → [0, 1). */
export function noise2(x: number, y: number, s = 0): number {
  const ix = Math.floor(x);
  const iy = Math.floor(y);
  const fx = smooth(x - ix);
  const fy = smooth(y - iy);
  const a = hash(ix, iy, s);
  const b = hash(ix + 1, iy, s);
  const c = hash(ix, iy + 1, s);
  const d = hash(ix + 1, iy + 1, s);
  return a + (b - a) * fx + (c - a) * fy + (a - b - c + d) * fx * fy;
}

export type RGB = [number, number, number];

export function rgb(hex: string): RGB {
  const h = hex.replace('#', '');
  const n = parseInt(h.length === 3 ? h.replace(/./g, (c) => c + c) : h.slice(0, 6), 16);
  return [(n >> 16) & 255, (n >> 8) & 255, n & 255];
}

export function hex([r, g, b]: RGB): string {
  const c = (v: number) => Math.max(0, Math.min(255, Math.round(v))).toString(16).padStart(2, '0');
  return '#' + c(r) + c(g) + c(b);
}

/** Смешать два цвета: t = 0 → a, t = 1 → b. */
export function mix(a: string, b: string, t: number): string {
  const A = rgb(a);
  const B = rgb(b);
  return hex([A[0] + (B[0] - A[0]) * t, A[1] + (B[1] - A[1]) * t, A[2] + (B[2] - A[2]) * t]);
}

/** Светлее (k > 1) или темнее (k < 1). */
export function shade(c: string, k: number): string {
  const [r, g, b] = rgb(c);
  return k >= 1 ? hex([r + (255 - r) * (k - 1), g + (255 - g) * (k - 1), b + (255 - b) * (k - 1)]) : hex([r * k, g * k, b * k]);
}

export function rgba(c: string, a: number): string {
  const [r, g, b] = rgb(c);
  return `rgba(${r},${g},${b},${a})`;
}

/** Цвет как одно 32-битное число для ImageData (little-endian ABGR). */
export function abgr(c: string, a = 255): number {
  const [r, g, b] = rgb(c);
  return ((a << 24) | (b << 16) | (g << 8) | r) >>> 0;
}
