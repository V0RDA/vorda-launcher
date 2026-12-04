// Ауры VORDA 2.0: слои частиц с жизненным циклом — появление, полёт по кривой, затухание, след, ореол,
// сложение цветов, реакция на бег (частицы остаются в мире) и на танец (ярче и быстрее).
// Тот же алгоритм — в моде (core/AuraFx.java): одинаковые формулы и хэш, поэтому превью = игра.
// Данные (слои каждой ауры, атлас частиц) рисует кодом mod/tools/art/aura-fx.cjs → auraLooks.json и /nexus/aura-fx.png.
// Чистые функции, без DOM: Aura.svelte рисует то, что вернул emit().
//
// Пространство ауры: пиксели скина, ноги в (0, 0, 0), y вверх, +z — перед персонажа (к зрителю при yaw = 0).

import looksDoc from './auraLooks.json';

export interface AuraLayer {
  /** путь частицы: souls rise fall orbit helix vortex tornado wander ring pulse inward fountain comet flash rays columns arc disk cloud rain fireworks spikes halo wind moon still ground */
  p: string;
  cell: number;
  cv?: number;
  fps?: number;
  n: number;
  life: number;
  c: number[];
  add?: number;
  a?: number;
  sz?: number[];
  g?: number[];
  st?: number[];
  r?: number[];
  y?: number[];
  v?: number;
  w?: number;
  tl?: number;
  fi?: number;
  fo?: number;
  tw?: number;
  rot?: number;
  spin?: number;
  tr?: number;
  td?: number;
  gl?: number;
  ga?: number;
  /** цвет ореола (иначе — цвет частицы) */
  gc?: number;
  flat?: number;
  wl?: number;
  /** видна только первые dur секунд жизни (редкие вспышки эффектов вещей), путь проходит за это время */
  dur?: number;
  /** сдвиг по z (спина — отрицательный) */
  z0?: number;
}

interface LooksDoc {
  version: number;
  cells: string[];
  looks: Record<string, AuraLayer[]>;
}
const DOC = looksDoc as unknown as LooksDoc;
/** Имена клеток атласа по порядку (8 в ряд, 16×16 px) */
export const CELLS: string[] = DOC.cells;
export const LOOKS: Record<string, AuraLayer[]> = DOC.looks;
export const GLOW = 0;
/** Наибольшее отставание частицы при беге, px (≈ 0,3 блока) */
export const LAG = 5;
/** Клетки, которые при увеличении сглаживаются (мягкие), остальные — чёткий пиксель-арт */
export const SOFT = new Set(['glow', 'soul', 'wisp', 'dot', 'ring', 'smoke', 'bubble', 'ray', 'streak', 'orb'].map((n) => CELLS.indexOf(n)));

/** Частица на выходе: x y z, направление движения dx dy dz, размер, альфа, цвет, клетка, угол, флаги, растяжение x, y */
export const STRIDE = 14;
export const F_ADD = 1;
export const F_FLAT = 2;
export const F_VEL = 4;

export interface EmitInput {
  /** время ауры, с (копит вызывающий: в танце оно идёт быстрее) */
  t: number;
  /** качество 0..1: доля частиц, следы и ореолы (слабый FPS, дальность) */
  q?: number;
  /** скорость игрока в пространстве ауры, px/с — частицы со wl остаются в мире */
  vx?: number;
  vz?: number;
  /** энергия танца 0..1: ярче и крупнее */
  e?: number;
}

const TAU = Math.PI * 2;
const lerp = (a: number, b: number, t: number) => a + (b - a) * t;
const smooth = (x: number) => (x <= 0 ? 0 : x >= 1 ? 1 : x * x * (3 - 2 * x));
const frac = (x: number) => x - Math.floor(x);

/** Целочисленный хэш → 0..1. В Java — та же арифметика int (переполнение, >>>). */
export function hash(a: number, b: number): number {
  let h = Math.imul(a | 0, 0x27d4eb2d) ^ Math.imul((b | 0) + 0x165667b1, 0x9e3779b1 | 0);
  h = Math.imul(h ^ (h >>> 15), 0x85ebca6b | 0);
  h = Math.imul(h ^ (h >>> 13), 0xc2b2ae35 | 0);
  h ^= h >>> 16;
  return (h >>> 8) / 16777216;
}

/** Пути с равномерными фазами (кольца, орбиты, спирали) — частицы идут друг за другом, без случайной жизни */
const EVEN = new Set(['pulse', 'ring', 'halo', 'rays', 'arc', 'moon', 'spikes', 'still', 'cloud', 'orbit', 'comet', 'helix']);

// Рабочие переменные пути (без выделения памяти в кадре)
let PX = 0, PY = 0, PZ = 0, PANG = NaN, PSM = 1, PAM = 1, PCOL = -1, PHIDE = false, PSIZE = -1;

/** Положение частицы i слоя L на доле жизни u в момент tt. h — сиды жизни, k — сиды частицы. */
function path(L: AuraLayer, i: number, n: number, u: number, tt: number, h1: number, h2: number, h3: number, h4: number, k1: number, k2: number, k3: number, k4: number) {
  const r0 = L.r ? L.r[0] : 8, r1 = L.r ? L.r[1] : r0;
  const y0 = L.y ? L.y[0] : 0, y1 = L.y ? L.y[1] : 32;
  const v = L.v ?? 1, w = L.w ?? 0, tl = L.tl ?? 0;
  PANG = NaN; PSM = 1; PAM = 1; PCOL = -1; PHIDE = false; PSIZE = -1;
  let th = 0, rad = 0;
  switch (L.p) {
    case 'souls': {
      const dir = k4 < 0.5 ? -1 : 1;
      th = TAU * h1 + dir * TAU * v * u + 0.5 * Math.sin(TAU * u * 0.8 + h3 * 6);
      rad = lerp(r0, r1, h2) * (0.82 + 0.18 * Math.sin(TAU * u * 1.3 + h3 * 4));
      PX = Math.cos(th) * rad; PZ = Math.sin(th) * rad;
      PY = lerp(y0, y1, u) + w * Math.sin(TAU * u * 1.7 + h3 * 9);
      return;
    }
    case 'rise': {
      th = TAU * h1 + v * (h4 - 0.5) * TAU * u;
      rad = lerp(r0, r1, Math.sqrt(h2));
      PX = Math.cos(th) * rad + w * 0.5 * Math.sin(TAU * u * 1.3 + h3 * 9);
      PZ = Math.sin(th) * rad + w * 0.5 * Math.cos(TAU * u * 1.1 + h3 * 7);
      PY = lerp(y0, y1, 1 - Math.pow(1 - u, 1.6));
      return;
    }
    case 'fall': {
      th = TAU * h1 + v * TAU * u;
      rad = lerp(r0, r1, Math.sqrt(h2));
      PX = Math.cos(th) * rad + w * Math.sin(TAU * u * 1.5 + h3 * 6);
      PZ = Math.sin(th) * rad + w * 0.6 * Math.cos(TAU * u * 1.2 + h3 * 5);
      PY = lerp(y1, y0, u);
      return;
    }
    case 'orbit': {
      th = (TAU * i) / n + tt * v + k1 * 0.35;
      rad = lerp(r0, r1, k2);
      PX = Math.cos(th) * rad; PZ = Math.sin(th) * rad;
      PY = lerp(y0, y1, k3) + w * Math.sin(tt * 1.3 + k1 * 6) + tl * rad * Math.sin(th);
      return;
    }
    case 'helix': {
      th = (i % 2) * Math.PI + TAU * v * u + tt * 0.6;
      rad = lerp(r0, r1, Math.sin(Math.PI * u));
      PX = Math.cos(th) * rad; PZ = Math.sin(th) * rad; PY = lerp(y0, y1, u);
      return;
    }
    case 'vortex': {
      th = TAU * h1 + TAU * v * u + tt * 0.4;
      rad = lerp(r1, r0, Math.pow(u, 0.8));
      PX = Math.cos(th) * rad; PZ = Math.sin(th) * rad; PY = lerp(y0, y1, u);
      return;
    }
    case 'tornado': {
      th = TAU * h1 + tt * v + u * 6;
      rad = lerp(r0, r1, u);
      PX = Math.cos(th) * rad; PZ = Math.sin(th) * rad; PY = lerp(y0, y1, u);
      return;
    }
    case 'wander': {
      PX = r1 * (0.7 * Math.sin(tt * (0.3 + 0.4 * k1) + k2 * 9) + 0.3 * Math.sin(tt * 1.1 + k3 * 7));
      PZ = r1 * (0.7 * Math.cos(tt * (0.25 + 0.35 * k2) + k3 * 9) + 0.3 * Math.sin(tt * 0.9 + k1 * 5));
      PY = lerp(y0, y1, 0.5 + 0.35 * Math.sin(tt * (0.2 + 0.3 * k4) + k1 * 9) + 0.15 * Math.sin(tt * 0.9 + k2 * 3));
      return;
    }
    case 'ring': {
      if (n > 1) { th = (TAU * i) / n + tt * v; PX = Math.cos(th) * r0; PZ = Math.sin(th) * r0; } else { PX = 0; PZ = 0; }
      PY = y0; PANG = tt * v; PSM = 1 + w * 0.02 * Math.sin(tt * 2.1);
      return;
    }
    case 'pulse': {
      if (L.r) { th = TAU * h1; rad = lerp(r0, r1, Math.sqrt(h2)); PX = Math.cos(th) * rad; PZ = Math.sin(th) * rad; } else { PX = 0; PZ = 0; }
      PY = y0; PANG = TAU * h3;
      const s = L.sz ?? [4, 20];
      PSIZE = lerp(s[0], s[1], 1 - (1 - u) * (1 - u));
      return;
    }
    case 'inward': {
      th = TAU * h1 + TAU * v * u;
      rad = lerp(r1, r0, Math.pow(u, 0.7));
      PX = Math.cos(th) * rad; PZ = Math.sin(th) * rad;
      PY = lerp(lerp(y0, y1, h2), (y0 + y1) / 2, u);
      return;
    }
    case 'fountain': {
      th = TAU * h1;
      rad = lerp(r0, r1, h2) * u;
      PX = Math.cos(th) * rad; PZ = Math.sin(th) * rad;
      PY = y0 + (y1 - y0) * 4 * u * (1 - u) * (0.7 + 0.3 * h3);
      return;
    }
    case 'comet': {
      th = tt * v * (0.8 + 0.4 * k1) + (TAU * i) / n;
      rad = lerp(r0, r1, k2);
      const al = (k3 * 2 - 1) * tl * 1.2, zf = Math.sin(th) * rad;
      PX = Math.cos(th) * rad;
      PY = (y0 + y1) / 2 + zf * Math.sin(al) + (y1 - y0) * 0.25 * Math.sin(th * 0.5 + k4 * 6);
      PZ = zf * Math.cos(al);
      return;
    }
    case 'flash': {
      th = TAU * h1; rad = lerp(r0, r1, h2);
      PX = Math.cos(th) * rad; PZ = Math.sin(th) * rad; PY = lerp(y0, y1, h3);
      PAM = Math.sin(tt * 47 + i * 3) > -0.3 ? 1 : 0.35;
      return;
    }
    case 'rays': {
      th = (TAU * i) / n + tt * v;
      rad = lerp(r0, r1, k2) + w * Math.sin(tt * 1.5 + i);
      PX = Math.cos(th) * rad; PY = y0 + Math.sin(th) * rad; PZ = -12; // всегда за спиной
      PANG = th - Math.PI / 2;
      return;
    }
    case 'columns': {
      th = (TAU * (i % 6)) / 6 + tt * v;
      PX = Math.cos(th) * r0; PZ = Math.sin(th) * r0; PY = lerp(y1, y0, u);
      return;
    }
    case 'arc': {
      const bands = L.c.length, band = i % bands, j = Math.floor(i / bands), m = Math.max(1, Math.ceil(n / bands));
      const a = Math.PI * (frac((j + tt * v) / m));
      rad = r1 - band * 1.25;
      PX = Math.cos(a) * rad; PY = y0 + Math.sin(a) * rad; PZ = -12;
      PCOL = band; PAM = Math.min(1, Math.sin(a) * 4);
      return;
    }
    case 'disk': {
      rad = lerp(r0, r1, Math.pow(k2, 0.7));
      th = ((i % 3) * TAU) / 3 + rad * 0.28 + tt * v * (1.4 - rad / Math.max(1, r1)) + (k3 - 0.5) * 0.6;
      PX = Math.cos(th) * rad; PZ = Math.sin(th) * rad;
      PY = y0 + (k1 - 0.5) * w + tl * rad * Math.sin(th);
      return;
    }
    case 'cloud': {
      PX = n === 2 ? (i === 0 ? -r1 : r1) : (k1 - 0.5) * 2 * r1;
      PZ = n === 2 ? -5 : (k2 - 0.5) * r1 * 0.8;
      PY = lerp(y0, y1, k3) + Math.sin(tt * 0.8 + k1 * 6) * 0.5;
      return;
    }
    case 'rain': {
      PX = (h1 - 0.5) * 2 * r1; PZ = (h2 - 0.5) * r1 * 1.2; PY = lerp(y1, y0, u);
      return;
    }
    case 'fireworks': {
      const g = Math.floor(i / 8), m = i % 8, lg = L.life;
      const x = tt / lg + hash(g, 77), cg = Math.floor(x), ug = x - cg, sd = g * 31 + cg;
      PCOL = Math.floor(hash(sd, 9) * L.c.length);
      const cx = (hash(sd, 5) - 0.5) * 2 * Math.max(4, r1), cy = y1 - 4 - hash(sd, 6) * 6, cz = (hash(sd, 7) - 0.5) * 8;
      if (ug < 0.3) {
        if (m !== 0) { PHIDE = true; return; }
        PX = cx; PY = lerp(y0 + 4, cy, smooth(ug / 0.3)); PZ = cz; PSM = 0.8;
        return;
      }
      const t2 = (ug - 0.3) / 0.7, ang = (TAU * m) / 8 + hash(sd, 8) * 0.8, el = (hash(sd, 20 + m) - 0.5) * 1.6;
      const d = 8 * (1 - (1 - t2) * (1 - t2));
      PX = cx + Math.cos(ang) * Math.cos(el) * d; PY = cy + Math.sin(el) * d - t2 * t2 * 5; PZ = cz + Math.sin(ang) * Math.cos(el) * d;
      PAM = 1 - t2;
      return;
    }
    case 'spikes': {
      th = (TAU * i) / n + k1 * 0.2;
      PX = Math.cos(th) * r0; PZ = Math.sin(th) * r0; PY = y0;
      PSM = u < 0.25 ? smooth(u / 0.25) : u < 0.6 ? 1 : Math.max(0, 1 - (u - 0.6) / 0.3);
      return;
    }
    case 'halo': {
      th = (TAU * i) / n + tt * v;
      PX = Math.cos(th) * r0; PZ = Math.sin(th) * r0; PY = y0 + tl * Math.sin(th) * r0 + w * Math.sin(tt * 1.5);
      return;
    }
    case 'wind': {
      th = TAU * h1 + u * TAU * v + tt * 0.2;
      rad = lerp(r0, r1, h2);
      PX = Math.cos(th) * rad; PZ = Math.sin(th) * rad; PY = lerp(y0, y1, h3) + u * w * 0.5;
      return;
    }
    case 'moon': {
      th = tt * v + (TAU * i) / n;
      PX = Math.cos(th) * r0; PZ = Math.sin(th) * r0; PY = y0 + w * Math.sin(tt * 0.7);
      return;
    }
    case 'still': {
      PX = 0; PZ = 0; PY = y0; PSM = 1 + w * 0.03 * Math.sin(tt * 1.7);
      return;
    }
    case 'ground': {
      th = TAU * h1; rad = lerp(r0, r1, Math.sqrt(h2));
      PX = Math.cos(th) * rad; PZ = Math.sin(th) * rad; PY = y0; PANG = TAU * h3;
      return;
    }
    default: {
      th = TAU * h1; rad = lerp(r0, r1, h2);
      PX = Math.cos(th) * rad; PZ = Math.sin(th) * rad; PY = lerp(y0, y1, u);
    }
  }
}

/** Сколько частиц (с учётом следов и ореолов) слой может выдать за кадр — для размера буфера */
export function capacity(layers: AuraLayer[]): number {
  let s = 0;
  for (const L of layers) s += L.n * (1 + (L.tr ?? 0) + (L.gl ? 1 : 0));
  return s;
}

/**
 * Все частицы ауры в момент inp.t → out (по STRIDE чисел на частицу). Возвращает число частиц.
 * Порядок — слой за слоем; для частицы: след (от старого к новому), ореол, сама частица.
 */
// буфер и счётчик текущего emit — на уровне модуля, чтобы кадр не создавал замыкание (WebGL2-манекен, cosmetics-hd)
let EM_OUT: Float32Array = new Float32Array(0), EM_CAP = 0, EM_COUNT = 0;
function put(x: number, y: number, z: number, dx: number, dy: number, dz: number, size: number, alpha: number, color: number, cell: number, ang: number, flags: number, sx: number, sy: number) {
  if (EM_COUNT >= EM_CAP) return;
  const out = EM_OUT, o = EM_COUNT * STRIDE;
  out[o] = x; out[o + 1] = y; out[o + 2] = z; out[o + 3] = dx; out[o + 4] = dy; out[o + 5] = dz;
  out[o + 6] = size; out[o + 7] = alpha; out[o + 8] = color; out[o + 9] = cell; out[o + 10] = ang; out[o + 11] = flags; out[o + 12] = sx; out[o + 13] = sy;
  EM_COUNT++;
}
export function emit(layers: AuraLayer[], inp: EmitInput, out: Float32Array): number {
  const q = inp.q ?? 1, vx = inp.vx ?? 0, vz = inp.vz ?? 0, e = inp.e ?? 0;
  EM_OUT = out;
  EM_CAP = Math.floor(out.length / STRIDE);
  EM_COUNT = 0;
  for (let li = 0; li < layers.length; li++) {
    const L = layers[li];
    const n = L.n > 1 ? Math.max(1, Math.round(L.n * q)) : L.n;
    const tr = q < 0.6 ? 0 : q < 0.9 ? Math.ceil((L.tr ?? 0) / 2) : (L.tr ?? 0);
    const td = L.td ?? 0.06;
    const glow = (L.gl ?? 0) > 0 && q >= 0.35;
    const fi = L.fi ?? 0.15, fo = L.fo ?? 0.3, a0 = L.a ?? 1, tw = L.tw ?? 0, rot = L.rot ?? 0, spin = L.spin ?? 0;
    const sz0 = L.sz ? L.sz[0] : 2, sz1 = L.sz ? L.sz[1] : sz0;
    const g0 = L.g ? L.g[0] : 1, g1 = L.g ? L.g[1] : 1;
    const sx = L.st ? L.st[0] : 1, sy = L.st ? L.st[1] : 1;
    const wl = L.wl ?? 0;
    const even = EVEN.has(L.p);
    const flags = (L.add ? F_ADD : 0) | (L.flat ? F_FLAT : 0) | (rot === 1 ? F_VEL : 0);
    const cv = L.cv ?? 1;
    for (let i = 0; i < n; i++) {
      const seed = li * 1000 + i;
      const k1 = hash(seed, 1000001), k2 = hash(seed, 1000002), k3 = hash(seed, 1000003), k4 = hash(seed, 1000004);
      const lifeI = even ? L.life : L.life * (0.8 + 0.4 * hash(seed, 999));
      const off = even ? i / n : hash(seed, 998);
      const x0 = inp.t / lifeI + off, cyc = Math.floor(x0), u = x0 - cyc;
      const h1 = hash(seed, cyc * 8 + 1), h2 = hash(seed, cyc * 8 + 2), h3 = hash(seed, cyc * 8 + 3), h4 = hash(seed, cyc * 8 + 4), h5 = hash(seed, cyc * 8 + 5);
      const color = L.c[i % L.c.length];
      const baseSize = lerp(sz0, sz1, h5);
      const cell = L.cell + (cv > 1 ? (L.fps ? Math.floor(inp.t * L.fps + k1 * cv) % cv : Math.floor(h4 * cv) % cv) : 0);
      const spinAng = rot === 2 ? TAU * h3 + inp.t * spin * (h4 < 0.5 ? -1 : 1) : 0;
      const twk = tw > 0 ? 1 - tw + tw * (0.5 + 0.5 * Math.sin(inp.t * (5 + 5 * k3) + k1 * 20)) : 1;
      // 28.11: частицы в системе координат игрока; при беге — лёгкий шлейф, не больше LAG px (как core/AuraFx)
      const age = Math.min(u * lifeI, 0.5);
      let ox = -vx * age * wl * 0.3, oz = -vz * age * wl * 0.3;
      const ol = Math.hypot(ox, oz);
      if (ol > LAG) { ox *= LAG / ol; oz *= LAG / ol; }
      // след: копии на прошлых местах пути, меньше и прозрачнее
      for (let k = tr; k >= 0; k--) {
        let uk = u - (k * td) / lifeI;
        if (uk < 0) continue;
        if (L.dur) {
          uk = (uk * lifeI) / L.dur;
          if (uk >= 1) continue;
        }
        const tk = inp.t - k * td;
        path(L, i, n, uk, tk, h1, h2, h3, h4, k1, k2, k3, k4);
        if (PHIDE) continue;
        const x = PX + ox, y = PY, z = PZ + oz + (L.z0 ?? 0);
        const ang0 = PANG, sm = PSM, am = PAM, pcol = PCOL, psize = PSIZE;
        const env = smooth(fi > 0 ? uk / fi : 1) * smooth(fo > 0 ? (1 - uk) / fo : 1);
        let alpha = a0 * env * twk * am * (1 + 0.25 * e);
        let size = (psize >= 0 ? psize : baseSize * lerp(g0, g1, uk)) * sm * (1 + 0.12 * e);
        if (k > 0) { const f = k / (tr + 1); size *= 1 - 0.55 * f; alpha *= (1 - f) * (1 - f) * 0.7; }
        if (alpha <= 0.01 || size <= 0.05) continue;
        let dx = 0, dy = 0, dz = 0;
        if (rot === 1) {
          path(L, i, n, Math.max(0, uk - 0.03 / lifeI), tk - 0.03, h1, h2, h3, h4, k1, k2, k3, k4);
          dx = x - (PX + ox); dy = y - PY; dz = z - (PZ + oz);
        }
        // угол: вращение (rot 2), иначе — заданный путём (кольца, лучи, лежащие на земле), иначе 0
        const ang = rot === 2 ? spinAng : Number.isNaN(ang0) ? 0 : ang0;
        const col = pcol >= 0 ? L.c[pcol % L.c.length] : color;
        const yy = L.p === 'spikes' ? y + (size * sy) / 2 : y;
        if (k === 0 && glow) put(x, yy, z, 0, 0, 0, size * (L.gl ?? 1) * Math.max(sx, sy * 0.6), Math.min(1, alpha * (L.ga ?? 0.4)), L.gc ?? col, GLOW, ang, F_ADD | (L.flat ? F_FLAT : 0), 1, 1);
        put(x, yy, z, dx, dy, dz, size, Math.min(1, alpha), col, cell, ang, flags, sx, sy);
      }
    }
  }
  return EM_COUNT;
}

/** Вид ауры: слои по id (новые ауры), иначе — один слой из старого описания {e, s, c, n}. */
export function layersOf(spec: { id?: string; e: string; s: string; c: string[]; n: number; ring?: boolean }): AuraLayer[] {
  const own = spec.id ? LOOKS[spec.id] : undefined;
  if (own) return own;
  const cell = Math.max(0, CELLS.indexOf(LEGACY_CELL[spec.s] ?? spec.s));
  const c = (spec.c.length ? spec.c : ['#ffffff']).map((h) => parseInt(h.replace('#', '').slice(0, 6), 16));
  const p = LEGACY_PATH[spec.e] ?? 'rise';
  const out: AuraLayer[] = [{ p, cell, n: Math.min(40, spec.n), life: 3, c, sz: [2, 3], r: [6, 13], y: [0, 34], v: 0.6, w: 1.5, gl: 2, ga: 0.3, add: 1 }];
  if (spec.ring) out.push({ p: 'ring', cell: CELLS.indexOf('ring'), n: 1, life: 6, c: [c[0]], add: 1, a: 0.5, sz: [24, 24], y: [0.15, 0.15], flat: 1, fi: 0.02, fo: 0.02 });
  return out;
}
const LEGACY_CELL: Record<string, string> = { square: 'cube', crownIcon: 'crown', glyph: 'glyph1', rune: 'rune1', puff: 'smoke', snow: 'snowflake' };
const LEGACY_PATH: Record<string, string> = {
  spiral: 'helix', orbitRise: 'souls', doubleHelix: 'helix', swarm: 'wander', groundRing: 'ring', groundFire: 'rise', groundSpikes: 'spikes', cloudRain: 'rain', embers: 'rise',
};
