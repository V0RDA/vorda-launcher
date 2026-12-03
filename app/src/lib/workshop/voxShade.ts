// HD-затенение вокселей (cosmetics-hd, 04.12): запечённые тени в складках (AO), светлая фаска на выпуклых рёбрах,
// отклик материала (металл и кристалл — резкая фаска, ткань — мягкая) и «зерно» поверхности. Считается один раз на
// кусок модели и печётся в цвет: в лаунчере — в атлас плоскостей (planes.ts, 4×4 текселя на воксель), в моде —
// в цвета вершин (mod core/VoxMesh.java, тот же алгоритм и те же числа — превью = игра; сверка — voxShade.test.ts
// и mod/tools/voxshade-check). Чистые функции, без DOM.
//
// Тень вершины грани зависит только от вершины и направления грани — у соседних вокселей на общей вершине она
// одинаковая, поэтому переходы плавные (как сглаженный свет в Minecraft), без «ступенек» по вокселям.
import type { Quad } from './vox';

/** Ось нормали и две оси плоскости грани (u — ширина, v — высота): +x −x +y −y +z −z — как FACE_AXES в vox.ts. */
export const FACE_AXES: readonly (readonly [number, number, number])[] = [[0, 2, 1], [0, 2, 1], [1, 0, 2], [1, 0, 2], [2, 0, 1], [2, 0, 1]];
const NORMAL_SIGN = [1, -1, 1, -1, 1, -1];

/** Ключ клетки сетки куска (координаты int8 → 0..255). */
export const key = (x: number, y: number, z: number) => ((x + 128) << 16) | ((y + 128) << 8) | (z + 128);
const i8 = (b: number) => (b > 127 ? b - 256 : b);

/** Занятые клетки куска (5 байт на воксель: x, y, z, палитра, маска граней). */
export function occupancy(b: Uint8Array): Set<number> {
  const s = new Set<number>();
  for (let i = 0; i + 4 < b.length; i += 5) s.add(key(i8(b[i]), i8(b[i + 1]), i8(b[i + 2])));
  return s;
}

/** Материал палитры (6-е число): 0 обычный, 1 металл, 2 ткань, 3 камень, 4 кристалл/лёд, 5 кожа, 6 дерево, 7 свет. */
export interface Material {
  /** яркость вершины при 0..3 открытых соседях (AO, 3 — без тени) */
  ao: readonly [number, number, number, number];
  /** добавка яркости на выпуклом ребре (фаска) */
  bevel: number;
}
const MAT: Record<number, Material> = {
  0: { ao: [0.6, 0.74, 0.87, 1], bevel: 0.14 },
  1: { ao: [0.52, 0.68, 0.84, 1], bevel: 0.26 }, // металл: глубокие складки, яркая кромка
  2: { ao: [0.66, 0.78, 0.89, 1], bevel: 0.06 }, // ткань: мягко
  3: { ao: [0.58, 0.72, 0.86, 1], bevel: 0.1 }, // камень
  4: { ao: [0.62, 0.76, 0.88, 1], bevel: 0.22 }, // кристалл, лёд: блик по ребру
  5: { ao: [0.62, 0.75, 0.88, 1], bevel: 0.08 }, // кожа
  6: { ao: [0.58, 0.72, 0.86, 1], bevel: 0.1 }, // дерево
};
export const material = (m: number): Material => MAT[m] ?? MAT[0];

/** «Зерно» материала (CosmeticMotion.grain в моде): насколько соседние воксели различаются по яркости. */
export function grain(m: number): number {
  switch (m) {
    case 1: return 0.06;
    case 2: return 0.1;
    case 3: return 0.2;
    case 4: return 0.04;
    case 5: return 0.12;
    case 6: return 0.16;
    case 7: return 0; // энергия
    default: return 0.14; // как до материалов (мод 1.2.0)
  }
}
/** Яркость вокселя от зерна: 1 ± grain/2, та же для того же вокселя (CosmeticMotion.jitter, целочисленный хеш Java). */
export function jitter(x: number, y: number, z: number, m: number): number {
  const g = grain(m);
  if (!g) return 1;
  let h = (Math.imul(x, 374761393) + Math.imul(y, 668265263) + Math.imul(z, 1103515245)) | 0;
  h = Math.imul(h ^ (h >>> 13), 1274126177);
  h ^= h >>> 16;
  return 1 + ((h & 0xffff) / 65535 - 0.5) * g;
}

/**
 * Тени четырёх вершин грани f вокселя (x, y, z): порядок (u0,v0), (u1,v0), (u1,v1), (u0,v1) по осям плоскости.
 * pal — [r, g, b, a, свечение, материал]. Светящиеся — без тени и фаски; полупрозрачные — тень вдвое мягче.
 */
export function faceShade(occ: Set<number>, x: number, y: number, z: number, f: number, pal: readonly number[], out: number[] = [0, 0, 0, 0]): number[] {
  if (pal[4] === 1) {
    out[0] = out[1] = out[2] = out[3] = 1;
    return out;
  }
  const mat = material(pal[5] ?? 0);
  const soft = (pal[3] ?? 255) < 255;
  const [n, u, v] = FACE_AXES[f];
  const p = [x, y, z];
  const has = (a: number[]) => occ.has(key(a[0], a[1], a[2]));
  const q = [0, 0, 0], L = [0, 0, 0];
  for (let c = 0; c < 4; c++) {
    const su = c === 1 || c === 2 ? 1 : -1, sv = c >= 2 ? 1 : -1;
    // слой перед гранью: соседи по сторонам и по диагонали дают тень в складке
    L[0] = p[0]; L[1] = p[1]; L[2] = p[2];
    L[n] += NORMAL_SIGN[f];
    q[0] = L[0]; q[1] = L[1]; q[2] = L[2]; q[u] += su;
    const s1 = has(q) ? 1 : 0;
    q[u] -= su; q[v] += sv;
    const s2 = has(q) ? 1 : 0;
    q[u] += su;
    const cr = has(q) ? 1 : 0;
    const ao = s1 && s2 ? 0 : 3 - (s1 + s2 + cr);
    // слой самой грани: пустые клетки вокруг вершины — выпуклое ребро (фаска)
    q[0] = p[0]; q[1] = p[1]; q[2] = p[2]; q[u] += su;
    let open = has(q) ? 0 : 1;
    q[u] -= su; q[v] += sv;
    open += has(q) ? 0 : 1;
    q[u] += su;
    open += has(q) ? 0 : 1;
    let a = mat.ao[ao];
    if (soft) a = 1 - (1 - a) * 0.5;
    out[c] = a * (1 + mat.bevel * Math.min(open, 2) * 0.5);
  }
  return out;
}

/** Цвет с тенью s (0..~1.3), канал за каналом, с обрезкой. */
export const shadeRGB = (r: number, g: number, b: number, s: number): [number, number, number] => [
  Math.min(255, Math.round(r * s)),
  Math.min(255, Math.round(g * s)),
  Math.min(255, Math.round(b * s)),
];

/** Позиция вокселя по клетке плоскости грани: plane — координата плоскости (у граней «плюс» — на 1 больше вокселя). */
export function voxelAt(f: number, plane: number, cu: number, cv: number, out: number[] = [0, 0, 0]): number[] {
  const [n, u, v] = FACE_AXES[f];
  out[n] = plane - (f % 2 === 0 ? 1 : 0);
  out[u] = cu;
  out[v] = cv;
  return out;
}

/* ---------- атлас плоскостей лаунчера: тени по вершинам → текстели (planes.ts) ---------- */

/** Красит клетку плоскости: четыре угла (u0v0, u1v0, u1v1, u0v1) RGBA, между ними — плавно. */
export interface Shader {
  /** текселей атласа на клетку по каждой оси */
  sub: number;
  corners(q: Quad, cu: number, cv: number, out: number[][]): void;
}
/** Текселей на воксель в атласе лаунчера: 4×4 — тени и фаска плавные на любом размере манекена. */
export const SUB = 4;
/** Свет граней в лаунчере (в игре его даёт сам Minecraft по нормали): +x/−x, верх, низ, +z, −z. */
export const FACE_LIGHT = [0.86, 0.86, 1.08, 0.62, 1, 0.74];

/** HD-шейдер куска: b — байты вокселей (в т. ч. укрупнённые для LOD), pal — палитра куска. */
export function hdShader(b: Uint8Array, pal: readonly (readonly number[])[], sub = SUB): Shader {
  const occ = occupancy(b);
  const s = [0, 0, 0, 0], p = [0, 0, 0];
  return {
    sub,
    corners(q, cu, cv, out) {
      const c = pal[q.c] ?? [200, 200, 200, 255];
      voxelAt(q.f, q.plane, cu, cv, p);
      faceShade(occ, p[0], p[1], p[2], q.f, c, s);
      const glow = c[4] === 1;
      const k = (glow ? 1.08 : FACE_LIGHT[q.f]) * (glow ? 1 : jitter(p[0], p[1], p[2], c[5] ?? 0));
      for (let i = 0; i < 4; i++) {
        const o = out[i], m = k * s[i];
        o[0] = Math.min(255, Math.round(c[0] * m));
        o[1] = Math.min(255, Math.round(c[1] * m));
        o[2] = Math.min(255, Math.round(c[2] * m));
        o[3] = c[3] ?? 255;
      }
    },
  };
}

/* ---------- ореолы светящихся частей (как VoxMesh.build в моде) ---------- */
export const HALO_MAX = 6;
/** Непрозрачность ореола в центре (0..255), к краю — ноль. */
export const HALO_ALPHA = 110;
export interface Halo {
  x: number;
  y: number;
  z: number;
  /** радиус в единицах модели (пиксели скина) */
  r: number;
  rgb: [number, number, number];
}
/** Радиус ореола вокруг n светящихся вокселей размера s: от 1,5 вокселя, растёт с кучкой, не больше 3 px. */
export const haloRadius = (n: number, s: number) => Math.min(3, (1.5 + Math.sqrt(n) * 0.55) * s);
/**
 * Кучки светящихся вокселей (клетки 6×6×6, первые 12 по порядку вокселей), от 2 вокселей, крупные первыми, до HALO_MAX.
 * В игре — три скрещённые плоскости с цветом в центре и прозрачными краями; в лаунчере — те же плоскости с градиентом.
 */
export function halos(b: Uint8Array, pal: readonly (readonly number[])[], s: number): Halo[] {
  const cells: { cell: number; x: number; y: number; z: number; n: number; r: number; g: number; b: number }[] = [];
  for (let i = 0; i + 4 < b.length; i += 5) {
    const col = pal[b[i + 3]];
    if (!col || col[4] !== 1) continue;
    const x = i8(b[i]), y = i8(b[i + 1]), z = i8(b[i + 2]);
    const cell = (Math.floor((x + 128) / 6) << 16) | (Math.floor((y + 128) / 6) << 8) | Math.floor((z + 128) / 6);
    let c = cells.find((k) => k.cell === cell);
    if (!c) {
      if (cells.length >= 12) continue;
      cells.push((c = { cell, x: 0, y: 0, z: 0, n: 0, r: 0, g: 0, b: 0 }));
    }
    c.x += x + 0.5; c.y += y + 0.5; c.z += z + 0.5; c.n++;
    c.r += col[0]; c.g += col[1]; c.b += col[2];
  }
  return cells
    .filter((c) => c.n >= 2)
    .sort((a, b2) => b2.n - a.n)
    .slice(0, HALO_MAX)
    .map((c) => ({ x: (c.x / c.n) * s, y: (c.y / c.n) * s, z: (c.z / c.n) * s, r: haloRadius(c.n, s), rgb: [Math.round(c.r / c.n), Math.round(c.g / c.n), Math.round(c.b / c.n)] }));
}
