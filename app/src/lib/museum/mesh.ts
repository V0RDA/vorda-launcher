// Геометрия постройки для WebGL (docs/features/museum.md, §4). Без WebGL и DOM — тестируется в vitest.
// • Отсечение невидимого: грань не строится, если сосед — непрозрачный полный куб (или такой же прозрачный блок).
// • Объединение граней: соседние одинаковые грани полных кубов сливаются в один прямоугольник (жадный алгоритм),
//   текстура повторяется по блокам (fract в шейдере).
// • LOD: постройка в половинном разрешении (кубы 2×2×2), без мелких деталей — для дальнего плана.
import type { Build } from './vmus';
import type { BlockLook, Face, Look } from './api';

/** Вершина: pos3, local2 (UV в «плитках»), rect4 (плитка в атласе), color3, normal3, flag1. */
export const FLOATS = 16;
/** flag: 0 — цвет без текстуры, 1 — текстура, 2 — текстура светится, 3 — цвет светится. */
export interface Tile {
  x: number;
  y: number;
  w: number;
  h: number;
  /** Нет прозрачных пикселей — блок с такими гранями закрывает соседей. */
  opaque: boolean;
}
export interface Mesh {
  solid: Float32Array;
  glass: Float32Array;
  /** Размер постройки в блоках (после LOD — тоже в исходных блоках). */
  size: [number, number, number];
  quads: number;
  /** Сколько граней убрано отсечением и объединением (для отчёта о производительности). */
  saved: number;
}

// Грани: 0 верх, 1 низ, 2 север, 3 юг, 4 восток, 5 запад.
const UP = 0,
  SOUTH = 3,
  EAST = 4;
const NORMALS: [number, number, number][] = [[0, 1, 0], [0, -1, 0], [0, 0, -1], [0, 0, 1], [1, 0, 0], [-1, 0, 0]];
/** Углы грани в порядке «низ-лево, низ-право, верх-право, верх-лево», если смотреть снаружи (CCW). */
const CORNERS: [number, number, number][][] = [
  [[0, 1, 1], [1, 1, 1], [1, 1, 0], [0, 1, 0]],
  [[0, 0, 0], [1, 0, 0], [1, 0, 1], [0, 0, 1]],
  [[1, 0, 0], [0, 0, 0], [0, 1, 0], [1, 1, 0]],
  [[0, 0, 1], [1, 0, 1], [1, 1, 1], [0, 1, 1]],
  [[1, 0, 1], [1, 0, 0], [1, 1, 0], [1, 1, 1]],
  [[0, 0, 0], [0, 0, 1], [0, 1, 1], [0, 1, 0]],
];
const EMISSIVE = /(torch|lantern|glowstone|lava|shroomlight|campfire\[[^\]]*lit=true|jack_o_lantern|lamp\[[^\]]*lit=true|end_rod|(^|:)fire|magma_block|beacon|froglight|sea_pickle|candle\[[^\]]*lit=true)/;

interface Info {
  kind: BlockLook['kind'];
  full: boolean;
  occludes: boolean;
  translucent: boolean;
  emissive: boolean;
  faces: (Face | null)[];
  look: BlockLook;
  color: [number, number, number];
  tint: [number, number, number];
}

const rgb = (c: number): [number, number, number] => [((c >> 16) & 255) / 255, ((c >> 8) & 255) / 255, (c & 255) / 255];
const isFullBox = (p: { from: number[]; to: number[] }) => p.from.every((v) => v <= 0.01) && p.to.every((v) => v >= 15.99);

function infoOf(look: Look, tiles: Tile[], state: string, i: number, lod: boolean): Info {
  const b = look.blocks[i] ?? { kind: 'color', parts: [], tint: 0x91bd59, color: 0x888888, translucent: false };
  const emissive = EMISSIVE.test(state);
  const base = { look: b, color: rgb(b.color), tint: rgb(b.tint), translucent: b.translucent, emissive };
  if (b.kind === 'air') return { ...base, kind: 'air', full: false, occludes: false, faces: [] };
  if (b.kind === 'color') {
    const full = !b.parts.length || (lod && b.parts.length > 0);
    return { ...base, kind: 'color', full, occludes: full && !b.translucent, faces: [] };
  }
  const big = [...b.parts].sort((p, q) => vol(q) - vol(p))[0];
  const full = (b.parts.length === 1 && isFullBox(b.parts[0]) && b.parts[0].faces.every(Boolean)) || (lod && b.kind !== 'cross' && !!big);
  const faces = big ? big.faces : [];
  const occludes = full && !b.translucent && b.kind !== 'liquid' && faces.every((f) => !!f && !!tiles[f.tex]?.opaque);
  return { ...base, kind: b.kind, full, occludes, faces };
}
const vol = (p: { from: number[]; to: number[] }) => (p.to[0] - p.from[0]) * (p.to[1] - p.from[1]) * (p.to[2] - p.from[2]);

class Out {
  a: number[] = [];
  quads = 0;
  push(corners: [number, number, number][], locals: [number, number][], rect: [number, number, number, number], col: [number, number, number], n: [number, number, number], flag: number) {
    for (const k of [0, 1, 2, 0, 2, 3]) {
      const p = corners[k],
        l = locals[k];
      this.a.push(p[0], p[1], p[2], l[0], l[1], rect[0], rect[1], rect[2], rect[3], col[0], col[1], col[2], n[0], n[1], n[2], flag);
    }
    this.quads++;
  }
}

/** Индексы постройки (с учётом LOD — по ячейкам 2×2×2). */
function volume(build: Build, infos: Info[], step: number) {
  const { sx, sy, sz } = build;
  if (step === 1) return { nx: sx, ny: sy, nz: sz, at: (x: number, y: number, z: number) => build.indices[(y * sz + z) * sx + x] };
  const nx = Math.ceil(sx / step),
    ny = Math.ceil(sy / step),
    nz = Math.ceil(sz / step);
  const cells = new Uint16Array(nx * ny * nz);
  const count = new Map<number, number>();
  for (let y = 0; y < ny; y++)
    for (let z = 0; z < nz; z++)
      for (let x = 0; x < nx; x++) {
        count.clear();
        let solid = 0;
        for (let dy = 0; dy < step; dy++)
          for (let dz = 0; dz < step; dz++)
            for (let dx = 0; dx < step; dx++) {
              const X = x * step + dx,
                Y = y * step + dy,
                Z = z * step + dz;
              if (X >= sx || Y >= sy || Z >= sz) continue;
              const v = build.indices[(Y * sz + Z) * sx + X];
              if (!v || infos[v].kind === 'air' || infos[v].kind === 'cross') continue;
              solid++;
              count.set(v, (count.get(v) ?? 0) + 1);
            }
        if (solid * 8 < step * step * step * 3) continue; // меньше 3 из 8 — пусто
        let best = 0,
          bestN = 0;
        for (const [v, n] of count) if (n > bestN) [best, bestN] = [v, n];
        cells[(y * nz + z) * nx + x] = best;
      }
  return { nx, ny, nz, at: (x: number, y: number, z: number) => cells[(y * nz + z) * nx + x] };
}

export function buildMesh(build: Build, look: Look, tiles: Tile[], opts: { lod?: boolean } = {}): Mesh {
  const lod = !!opts.lod;
  const step = lod ? 2 : 1;
  const infos = build.palette.map((s, i) => infoOf(look, tiles, s, i, lod));
  const { nx, ny, nz, at } = volume(build, infos, step);
  const get = (x: number, y: number, z: number) => (x < 0 || y < 0 || z < 0 || x >= nx || y >= ny || z >= nz ? 0 : at(x, y, z));
  const solid = new Out(),
    glass = new Out();
  let saved = 0;
  const FULL_TILE: [number, number, number, number] = [0, 0, 0, 0];
  const rectOf = (f: Face | null | undefined): [number, number, number, number] | null => {
    const t = f ? tiles[f.tex] : null;
    return t ? [t.x, t.y, t.w, t.h] : null;
  };
  /** Видна ли грань блока v в направлении d (сосед n). */
  const visible = (v: number, n: number) => {
    if (!n) return true;
    const a = infos[v],
      b = infos[n];
    if (b.occludes) return false;
    if (v === n && (a.translucent || a.kind === 'liquid') && b.full) return false; // стекло к стеклу, вода к воде
    return true;
  };

  // 1. Полные кубы: жадное объединение по каждому из шести направлений.
  const dims = [nx, ny, nz];
  const AXIS = [1, 1, 2, 2, 0, 0]; // ось нормали
  for (let d = 0; d < 6; d++) {
    const ax = AXIS[d],
      sign = d === UP || d === SOUTH || d === EAST ? 1 : -1;
    // u, v — оси плоскости грани: «вправо» и «вверх» как видно снаружи (вверх по y у боковых, по z у верх/низ).
    const [ua, va] = ax === 1 ? [0, 2] : ax === 2 ? [0, 1] : [2, 1];
    const U = dims[ua],
      V = dims[va],
      W = dims[ax];
    const mask = new Int32Array(U * V);
    for (let w = 0; w < W; w++) {
      mask.fill(0);
      for (let v = 0; v < V; v++)
        for (let u = 0; u < U; u++) {
          const p = [0, 0, 0];
          p[ax] = w;
          p[ua] = u;
          p[va] = v;
          const id = get(p[0], p[1], p[2]);
          if (!id || !infos[id].full || infos[id].kind === 'liquid') continue;
          p[ax] += sign;
          if (!visible(id, get(p[0], p[1], p[2]))) {
            saved++;
            continue;
          }
          mask[v * U + u] = id;
        }
      for (let v = 0; v < V; v++)
        for (let u = 0; u < U; ) {
          const id = mask[v * U + u];
          if (!id) {
            u++;
            continue;
          }
          let du = 1;
          while (u + du < U && mask[v * U + u + du] === id) du++;
          let dv = 1;
          grow: while (v + dv < V) {
            for (let k = 0; k < du; k++) if (mask[(v + dv) * U + u + k] !== id) break grow;
            dv++;
          }
          for (let j = 0; j < dv; j++) for (let k = 0; k < du; k++) mask[(v + j) * U + u + k] = 0;
          saved += du * dv - 1;
          const from = [0, 0, 0],
            to = [0, 0, 0];
          from[ax] = w;
          to[ax] = w + 1;
          from[ua] = u;
          to[ua] = u + du;
          from[va] = v;
          to[va] = v + dv;
          const info = infos[id];
          const face = info.faces[d];
          const rect = info.kind === 'color' ? FULL_TILE : rectOf(face);
          // Ширина/высота плитки по «вправо/вверх» грани в блоках.
          const ww = (ax === 0 ? to[2] - from[2] : to[0] - from[0]) * step,
            hh = (ax === 1 ? to[2] - from[2] : to[1] - from[1]) * step;
          emit(info.translucent ? glass : solid, d, scale(from, step), scale(to, step), info, face ?? null, rect, [ww, hh]);
          u += du;
        }
    }
  }

  // 2. Остальное — детали моделей, «кресты», жидкости — блок за блоком (в LOD не рисуются).
  if (!lod)
    for (let y = 0; y < ny; y++)
      for (let z = 0; z < nz; z++)
        for (let x = 0; x < nx; x++) {
          const id = get(x, y, z);
          if (!id) continue;
          const info = infos[id];
          if (info.kind === 'air' || (info.full && info.kind !== 'liquid')) continue;
          const out = info.translucent || info.kind === 'liquid' ? glass : solid;
          if (info.kind === 'cross') {
            const f = info.look.parts[0]?.faces.find(Boolean) ?? null;
            cross(out, x, y, z, info, f, rectOf(f));
            continue;
          }
          for (const part of info.look.parts) {
            for (let d = 0; d < 6; d++) {
              const face = info.kind === 'color' ? null : part.faces[d];
              if (info.kind !== 'color' && !face) continue;
              // Грань на границе блока прячется за непрозрачным соседом.
              const onEdge = [part.to[1] >= 16, part.from[1] <= 0, part.from[2] <= 0, part.to[2] >= 16, part.to[0] >= 16, part.from[0] <= 0][d];
              const [ox, oy, oz] = NORMALS[d];
              const n = get(x + ox, y + oy, z + oz);
              if (onEdge && n && (infos[n].occludes || (n === id && info.kind === 'liquid'))) {
                saved++;
                continue;
              }
              if (info.kind === 'liquid' && d === UP && n === id) continue;
              const from = [x + part.from[0] / 16, y + part.from[1] / 16, z + part.from[2] / 16];
              const to = [x + part.to[0] / 16, y + (info.kind === 'liquid' && get(x, y + 1, z) === id ? 1 : part.to[1] / 16), z + part.to[2] / 16];
              emit(out, d, from, to, info, face, info.kind === 'color' ? FULL_TILE : rectOf(face), null);
            }
          }
        }
  return { solid: new Float32Array(solid.a), glass: new Float32Array(glass.a), size: [build.sx, build.sy, build.sz], quads: solid.quads + glass.quads, saved };
}

const scale = (p: number[], s: number) => p.map((v) => v * s);

/** Одна грань коробки. tiled — [ширина, высота] в блоках для повторяющейся текстуры; null — UV из модели. */
function emit(out: Out, d: number, from: number[], to: number[], info: Info, face: Face | null, rect: [number, number, number, number] | null, tiled: [number, number] | null) {
  const corners = CORNERS[d].map(([a, b, c]) => [a ? to[0] : from[0], b ? to[1] : from[1], c ? to[2] : from[2]] as [number, number, number]);
  const textured = !!rect && info.kind !== 'color';
  let locals: [number, number][];
  if (tiled) locals = [[0, tiled[1]], [tiled[0], tiled[1]], [tiled[0], 0], [0, 0]];
  else {
    const [u0, v0, u1, v1] = face?.uv ?? [0, 0, 16, 16];
    // Отступ в доли пикселя, чтобы на краю плитки не взять соседний пиксель (fract(1.0) = 0).
    const e = 0.001;
    const c = (a: number, b: number) => [Math.min(Math.max(a / 16, e), 1 - e), Math.min(Math.max(b / 16, e), 1 - e)] as [number, number];
    locals = [c(u0, v1), c(u1, v1), c(u1, v0), c(u0, v0)];
  }
  const col = textured ? (face?.tint ? info.tint : ([1, 1, 1] as [number, number, number])) : info.color;
  const flag = textured ? (info.emissive ? 2 : 1) : info.emissive ? 3 : 0;
  out.push(corners, locals, textured ? rect! : [0, 0, 0, 0], col, NORMALS[d], flag);
}

/** Растения: две диагональные плоскости, видимые с обеих сторон. */
function cross(out: Out, x: number, y: number, z: number, info: Info, face: Face | null, rect: [number, number, number, number] | null) {
  const a = 0.15,
    b = 0.85;
  const textured = !!rect;
  const col = textured ? (face?.tint ? info.tint : ([1, 1, 1] as [number, number, number])) : info.color;
  const flag = textured ? (info.emissive ? 2 : 1) : 3;
  const r: [number, number, number, number] = rect ?? [0, 0, 0, 0];
  const L: [number, number][] = [[0.001, 0.999], [0.999, 0.999], [0.999, 0.001], [0.001, 0.001]];
  const planes: [number, number, number, number][] = [[a, a, b, b], [a, b, b, a]];
  for (const [x0, z0, x1, z1] of planes) {
    const q: [number, number, number][] = [[x + x0, y, z + z0], [x + x1, y, z + z1], [x + x1, y + 1, z + z1], [x + x0, y + 1, z + z0]];
    out.push(q, L, r, col, [0, 1, 0], flag);
    out.push([q[1], q[0], q[3], q[2]], [L[0], L[1], L[2], L[3]], r, col, [0, 1, 0], flag);
  }
}
