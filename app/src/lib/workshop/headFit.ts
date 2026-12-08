// Вещи головы поверх объёмной причёски VORDA Skin+ (правка владельца 06.12: «на объёмном скине не всё круто сидит —
// что-то за волосами падает»). Одно правило для лаунчера (gl/look.ts → сцена) и мода (core/HeadFit.java):
//  - надета причёска Мастерской — причёска Skin+ не рисуется (две причёски протыкали друг друга), второй слой скина
//    снова виден, как у обычного скина;
//  - шапка НА голове (закрывает макушку и спускается по бокам: шапки, шлемы, капюшоны) — причёска целая, не рисуется
//    только то, что под шапкой (clipUnderHat, правка 08.12: раньше пряди hideUnderHat прятались целиком, а под шапкой
//    был гладкий второй слой скина — «колпак», и пряди сзади висели отдельным пластом);
//  - обруч (тиара, корона, венок, нимб, наушники), ушки и шляпа, что стоит СВЕРХУ (корона с донцем, цилиндр,
//    ковбойская) — садятся НА волосы: подъём на толщину макушки и чуть шире, по размеру причёски.
// Мерки — по вокселям в покое (без анимации), в пикселях головы: y вниз, макушка головы — y = −8, перёд — +z сцены.
import { bytes, type VModel } from './vox';
import type { Catalog, Piece, Selection } from '../skins/skinplus';

/** Посадка обруча на причёску: подъём (px над макушкой) и масштаб вокруг центра макушки */
export interface HairFit {
  lift: number;
  k: number;
}
/** Что делать с причёской Skin+ при вещах головы */
export interface HeadRule {
  /** не рисовать причёску Skin+ (надета причёска Мастерской) */
  hideHair: boolean;
  /** надета шапка (hatWraps): пряди hideUnderHat — только то, что не под ней */
  underHat: boolean;
  /** посадка шляпы-обруча и ушек на волосы (null — как на голой голове) */
  fit: HairFit | null;
  /** второй слой головы скина виден (причёски Skin+ на голове нет или вместо неё причёска Мастерской) */
  hatLayer: boolean;
  /** шапка на голове: детали hideUnderHat обрезаются по ней (clipUnderHat), а не прячутся целиком */
  hat?: HatShape;
}
export const NO_RULE: HeadRule = { hideHair: false, underHat: false, fit: null, hatLayer: true };

const i8 = (b: number) => (b > 127 ? b - 256 : b);
const median = (a: number[]) => {
  if (!a.length) return 0;
  const s = [...a].sort((x, y) => x - y);
  return s[Math.floor(s.length / 2)];
};
/** Сколько клеток 1×1 над макушкой (|x|, |z| < 3, всего 36) нужно закрыть, чтобы шляпа считалась сплошной */
export const COVER_MIN = 18;
/** Пределы посадки обруча */
export const FIT_K_MAX = 1.4;

/**
 * Посадка по макушке причёски (корневые детали головы без поворота, помеченные hideUnderHat): подъём — медиана высоты верха столбиков
 * вокселей на кольце 3..4,5 px от оси (там лежит обруч), масштаб — по самой широкой точке выше висков.
 */
export function hairFit(pieces: readonly Piece[]): HairFit | null {
  const top = new Map<string, number>();
  let E = 0;
  // макушка — детали «прятать под шляпой» (на них и ляжет обруч); нет таких — все корневые детали головы
  const roots = pieces.filter((p) => p.bone === 'head' && !p.parent && !p.rot);
  const crown = roots.some((p) => p.hideUnderHat) ? roots.filter((p) => p.hideUnderHat) : roots;
  for (const p of crown) {
    const s = p.chunk.s, pv = p.pivot ?? [0, 0, 0], b = bytes(p.chunk.vox);
    for (let i = 0; i + 4 < b.length; i += 5) {
      const x = i8(b[i]) * s + pv[0], y = i8(b[i + 1]) * s + pv[1], z = i8(b[i + 2]) * s + pv[2];
      const k = Math.floor(x + s / 2) + ',' + Math.floor(z + s / 2);
      top.set(k, Math.min(top.get(k) ?? Infinity, y));
      if (y < -6) E = Math.max(E, Math.abs(x + s / 2) + s / 2, Math.abs(z + s / 2) + s / 2);
    }
  }
  if (!top.size) return null;
  const ring: number[] = [];
  for (const [k, y] of top) {
    const [cx, cz] = k.split(',').map(Number);
    const r = Math.max(Math.abs(cx + 0.5), Math.abs(cz + 0.5));
    if (r >= 3 && r <= 4.5) ring.push(-8 - y);
  }
  const lift = Math.max(0, median(ring));
  const k = Math.min(FIT_K_MAX, Math.max(1, (E + 0.5) / 5.5));
  return { lift: Math.round(lift * 100) / 100, k: Math.round(k * 1000) / 1000 };
}

/* ---------- сплошная ли шляпа: покой узлов модели (three.js: перенос, поворот X·Y·Z, масштаб) ---------- */
type M3 = number[]; // 3×4 по строкам
const mul = (a: M3, b: M3): M3 => {
  const o = new Array(12).fill(0);
  for (let r = 0; r < 3; r++) {
    for (let c = 0; c < 4; c++) o[r * 4 + c] = a[r * 4] * b[c] + a[r * 4 + 1] * b[4 + c] + a[r * 4 + 2] * b[8 + c] + (c === 3 ? a[r * 4 + 3] : 0);
  }
  return o;
};
function nodeMat(t: number[], r: number[], s: number[]): M3 {
  const [cx, sx, cy, sy, cz, sz] = [Math.cos(r[0]), Math.sin(r[0]), Math.cos(r[1]), Math.sin(r[1]), Math.cos(r[2]), Math.sin(r[2])];
  // Rx·Ry·Rz (Euler XYZ three.js)
  const R = [
    cy * cz, -cy * sz, sy,
    cx * sz + sx * sy * cz, cx * cz - sx * sy * sz, -sx * cy,
    sx * sz - cx * sy * cz, sx * cz + cx * sy * sz, cx * cy,
  ];
  return [R[0] * s[0], R[1] * s[1], R[2] * s[2], t[0], R[3] * s[0], R[4] * s[1], R[5] * s[2], t[1], R[6] * s[0], R[7] * s[1], R[8] * s[2], t[2]];
}
/** Сколько вокселей шляпы по бокам головы (ниже макушки, дальше 3,5 px от оси) у шапки, что НАДЕВАЕТСЯ на голову */
export const SIDE_MIN = 64;
/** Сетка столбиков низа шляпы: клетки 1×1 при |x|, |z| < 12 */
const GRID = 24, HALF = 12, NEAR = 3;
/** Форма шляпы в покое (оси модели: y вверх от шеи, макушка головы — 8) */
export interface HatShape {
  /** клеток над макушкой закрыто (из 36) */
  cover: number;
  /** вокселей по бокам головы */
  side: number;
  /** низ шляпы над каждой клеткой сетки — самый низкий в квадрате 3×3; вне шляпы — ближайших (до 3 клеток), дальше — rest */
  bottom: Float32Array;
  /** край шляпы вокруг головы (медиана низа на кольце 3..6 px) — для волос далеко от шляпы */
  rest: number;
}
const shapes = new Map<VModel, HatShape>();
/** Форма шляпы: закрытые клетки макушки, бока, низ по столбикам */
export function hatShape(m: VModel): HatShape {
  const hit = shapes.get(m);
  if (hit) return hit;
  const cells = new Set<number>();
  const bottom = new Float32Array(GRID * GRID).fill(Infinity);
  let side = 0;
  for (const part of m.parts) {
    if (part.bone !== 'head') continue;
    const mats: M3[] = [];
    part.nodes.forEach((n, i) => {
      const local = nodeMat(n.t, n.r, n.s);
      mats[i] = n.p >= 0 && mats[n.p] ? mul(mats[n.p], local) : local;
    });
    for (const ch of part.chunks) {
      const M = mats[ch.node] ?? [1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0];
      const b = bytes(ch.vox), s = ch.s;
      for (let i = 0; i + 4 < b.length; i += 5) {
        const vx = (i8(b[i]) + 0.5) * s, vy = (i8(b[i + 1]) + 0.5) * s, vz = (i8(b[i + 2]) + 0.5) * s;
        const x = M[0] * vx + M[1] * vy + M[2] * vz + M[3];
        const y = M[4] * vx + M[5] * vy + M[6] * vz + M[7]; // y вверх от шеи: макушка головы — 8
        const z = M[8] * vx + M[9] * vy + M[10] * vz + M[11];
        if (y > 7.5 && Math.abs(x) < 3 && Math.abs(z) < 3) cells.add((Math.floor(x) + 3) * 6 + Math.floor(z) + 3);
        if (y < 7.5 && Math.max(Math.abs(x), Math.abs(z)) >= 3.5) side++;
        const cx = Math.floor(x) + HALF, cz = Math.floor(z) + HALF;
        if (cx >= 0 && cx < GRID && cz >= 0 && cz < GRID && y < bottom[cx * GRID + cz]) bottom[cx * GRID + cz] = y;
      }
    }
  }
  const ring: number[] = [];
  for (let cx = 0; cx < GRID; cx++) {
    for (let cz = 0; cz < GRID; cz++) {
      const r = Math.max(Math.abs(cx - HALF + 0.5), Math.abs(cz - HALF + 0.5));
      if (r >= 3 && r <= 6 && bottom[cx * GRID + cz] < Infinity) ring.push(bottom[cx * GRID + cz]);
    }
  }
  const rest = ring.length ? median(ring) : Infinity;
  // низ клетки — самый низкий из соседних столбиков (стенка шляпы прячет и то, что торчит сразу за ней), вне шляпы —
  // по ближайшим её столбикам (капюшон: волосы сбоку не торчат сквозь край)
  const near = new Float32Array(GRID * GRID);
  for (let cx = 0; cx < GRID; cx++) {
    for (let cz = 0; cz < GRID; cz++) {
      let b = Infinity;
      for (let d = 1; d <= NEAR && b === Infinity; d++) {
        for (let x = Math.max(0, cx - d); x <= Math.min(GRID - 1, cx + d); x++) {
          for (let z = Math.max(0, cz - d); z <= Math.min(GRID - 1, cz + d); z++) b = Math.min(b, bottom[x * GRID + z]);
        }
      }
      near[cx * GRID + cz] = b < Infinity ? b : rest;
    }
  }
  const v: HatShape = { cover: cells.size, side, bottom: near, rest };
  shapes.set(m, v);
  return v;
}
/** Закрывает ли модель шляпы макушку (≥ COVER_MIN из 36 клеток над головой) */
export function hatCovers(m: VModel): boolean {
  return hatShape(m).cover >= COVER_MIN;
}
/**
 * Надевается ли шляпа НА голову (шапки, шлемы, капюшоны): закрывает макушку и спускается по бокам. Шляпа, что
 * стоит СВЕРХУ (корона с донцем, цилиндр, ковбойская, федора, колпаки), — как обруч: садится на волосы.
 */
export function hatWraps(m: VModel): boolean {
  const h = hatShape(m);
  return h.cover >= COVER_MIN && h.side >= SIDE_MIN;
}

/** Низ шляпы над точкой (x, z) в осях модели; вне её столбиков — низ ближайших, далеко — край вокруг головы */
export function rimAt(h: HatShape, x: number, z: number): number {
  const cx = Math.floor(x) + HALF, cz = Math.floor(z) + HALF;
  return cx >= 0 && cx < GRID && cz >= 0 && cz < GRID ? h.bottom[cx * GRID + cz] : h.rest;
}
/** Деталь Skin+, которую шляпа обрезает (а не прячет целиком): корневая деталь головы без поворота */
export const clippable = (p: Piece) => p.bone === 'head' && !p.parent && !p.rot;
/** Соседи вокселя по битам маски граней: +x −x +y −y +z −z */
const DIR = [[1, 0, 0], [-1, 0, 0], [0, 1, 0], [0, -1, 0], [0, 0, 1], [0, 0, -1]];
const clipped = new WeakMap<HatShape, Map<Piece, Uint8Array>>();
/**
 * Воксели детали без тех, что под шляпой (центр выше низа шляпы над ним): та часть причёски, что под шапкой, не
 * рисуется, остальное — целое. Грани, что смотрели на убранные воксели, открываются (срез не пустой внутри).
 * Skin+ → модель: x = pivot + (±)(v + ½)·s, y = −(pivot + (v + ½)·s), z = −(pivot + (v + ½)·s) — как сцена ставит деталь.
 */
export function clipUnderHat(p: Piece, h: HatShape): Uint8Array {
  let per = clipped.get(h);
  if (!per) clipped.set(h, (per = new Map()));
  const hit = per.get(p);
  if (hit) return hit;
  const b = bytes(p.chunk.vox), s = p.chunk.s, pv = p.pivot ?? [0, 0, 0], mx = p.mirror ? -1 : 1;
  const key = (x: number, y: number, z: number) => ((x + 128) << 16) | ((y + 128) << 8) | (z + 128);
  const gone = new Set<number>();
  const keep: number[] = [];
  for (let i = 0; i + 4 < b.length; i += 5) {
    const vx = i8(b[i]), vy = i8(b[i + 1]), vz = i8(b[i + 2]);
    const x = pv[0] + mx * (vx + 0.5) * s, y = -(pv[1] + (vy + 0.5) * s), z = -(pv[2] + (vz + 0.5) * s);
    if (y > rimAt(h, x, z) - 0.25) gone.add(key(vx, vy, vz));
    else keep.push(i);
  }
  const out = new Uint8Array(keep.length * 5);
  keep.forEach((i, k) => {
    out.set(b.subarray(i, i + 5), k * 5);
    const vx = i8(b[i]), vy = i8(b[i + 1]), vz = i8(b[i + 2]);
    let mask = b[i + 4];
    DIR.forEach((d, f) => {
      if (gone.has(key(vx + d[0], vy + d[1], vz + d[2]))) mask |= 1 << f;
    });
    out[k * 5 + 4] = mask;
  });
  per.set(p, out);
  return out;
}

/** Правило для образа: вещи Мастерской (есть ли причёска, модель шляпы) и выбор Skin+ */
export function headRule(cat: Catalog | null | undefined, sel: Selection | null | undefined, wsHair: boolean, hat: VModel | null): HeadRule {
  const hair = sel?.hair && cat?.hair[sel.hair] ? cat.hair[sel.hair] : null;
  if (!hair) return NO_RULE;
  if (wsHair) return { hideHair: true, underHat: false, fit: null, hatLayer: true };
  // шапка на голове: причёска целая, только то, что под шапкой, не рисуется (clipUnderHat); второй слой скина не нужен
  if (hat && hatWraps(hat)) return { hideHair: false, underHat: true, fit: null, hatLayer: false, hat: hatShape(hat) };
  return { hideHair: false, underHat: false, fit: hairFit(hair.pieces), hatLayer: false };
}
