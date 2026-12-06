// Вещи головы поверх объёмной причёски VORDA Skin+ (правка владельца 06.12: «на объёмном скине не всё круто сидит —
// что-то за волосами падает»). Одно правило для лаунчера (gl/look.ts → сцена) и мода (core/HeadFit.java):
//  - надета причёска Мастерской — причёска Skin+ не рисуется (две причёски протыкали друг друга), второй слой скина
//    снова виден, как у обычного скина;
//  - сплошная шляпа (закрывает макушку: шапки, шлемы, капюшоны, цилиндры) — пряди «прятать под шляпой» (hideUnderHat,
//    макушка причёски) не рисуются, под шляпой — второй слой скина; хвосты, косы и пряди сзади остаются;
//  - обруч (тиара, корона, венок, нимб, наушники) и ушки — садятся НА волосы: подъём на толщину макушки и чуть шире,
//    по размеру причёски (раньше тонули в ней — видны были только зубцы).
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
  /** не рисовать пряди hideUnderHat (надета сплошная шляпа) */
  underHat: boolean;
  /** посадка шляпы-обруча и ушек на волосы (null — как на голой голове) */
  fit: HairFit | null;
  /** второй слой головы скина виден (причёски Skin+ на голове нет или она под шляпой) */
  hatLayer: boolean;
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
const covered = new Map<VModel, boolean>();
/** Закрывает ли модель шляпы макушку (≥ COVER_MIN из 36 клеток над головой) — тогда это не обруч */
export function hatCovers(m: VModel): boolean {
  const hit = covered.get(m);
  if (hit !== undefined) return hit;
  const cells = new Set<number>();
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
      }
    }
  }
  const v = cells.size >= COVER_MIN;
  covered.set(m, v);
  return v;
}

/** Правило для образа: вещи Мастерской (есть ли причёска, модель шляпы) и выбор Skin+ */
export function headRule(cat: Catalog | null | undefined, sel: Selection | null | undefined, wsHair: boolean, hat: VModel | null): HeadRule {
  const hair = sel?.hair && cat?.hair[sel.hair] ? cat.hair[sel.hair] : null;
  if (!hair) return NO_RULE;
  if (wsHair) return { hideHair: true, underHat: false, fit: null, hatLayer: true };
  if (hat && hatCovers(hat)) return { hideHair: false, underHat: true, fit: null, hatLayer: true };
  return { hideHair: false, underHat: false, fit: hairFit(hair.pieces), hatLayer: false };
}
