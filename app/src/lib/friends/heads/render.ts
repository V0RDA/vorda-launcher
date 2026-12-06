// Голова скина для карточек друзей (06.12, владелец: «головы не живыми сценами, а заранее отрисованными картинками»).
// Программный растеризатор с Z-буфером — без WebGL и без сортировки граней: куб головы и второй слой скина (текстура),
// лицо VORDA Skin+ и объёмные детали Skin+ на голове (причёски, аксессуары — воксели каталога мода). Масштаб — по
// реальным габаритам проекции: высокая причёска уменьшает голову, но не обрезается и не вылезает за рамку.
// Работает в воркере (heads/worker.ts) один раз на скин; результат — PNG в кэше по хешу текстуры (heads/heads.ts).
// Оси — как у модели мода: y вниз, лицо смотрит в −z, единица — пиксель скина. Чистые функции — render.test.ts.
import { bytes } from '../../workshop/vox';
import { tintPal, type Catalog, type Piece, type Role, type Selection } from '../../skins/skinplus';

export type V3 = [number, number, number];
export interface Tex {
  w: number;
  h: number;
  data: Uint8ClampedArray;
}
/** Грань-параллелограмм: угол p0, рёбра pu и pv (до соседних углов); текстура или цвет */
export interface Face {
  p0: V3;
  pu: V3;
  pv: V3;
  tex?: { t: Tex; sx: number; sy: number; sw: number; sh: number };
  rgba?: [number, number, number, number];
  light: number;
}

/* ---------- камера: три четверти, как у объёмных голов в лаунчерах ---------- */
export const VIEW = { yaw: -32, pitch: 22 };
const rad = (d: number) => (d * Math.PI) / 180;
export function project(p: V3, yaw = VIEW.yaw, pitch = VIEW.pitch): V3 {
  const cy = Math.cos(rad(yaw)), sy = Math.sin(rad(yaw)), cp = Math.cos(rad(pitch)), sp = Math.sin(rad(pitch));
  const x1 = p[0] * cy + p[2] * sy, z1 = -p[0] * sy + p[2] * cy;
  const y2 = p[1] * cp - z1 * sp, z2 = p[1] * sp + z1 * cp;
  return [x1, y2, z2];
}

/* ---------- куб головы и второй слой (раскладка скина 64×64 / 64×32) ---------- */
// Свет граней — как у манекена Мастерской (skins/layer.ts): бока 0.86, низ 0.62, верх 1.08, зад 0.74, перёд 1.
const L = { side: 0.86, bottom: 0.62, top: 1.08, back: 0.74, front: 1 };
export function headFaces(skin: Tex, hat: boolean): Face[] {
  const out: Face[] = [];
  const box = (e: number, u0: number) => {
    const a = -4 - e, b = 4 + e, top = -8 - e, bot = 0 + e;
    const t = (sx: number, sy: number) => ({ t: skin, sx: sx + u0, sy, sw: 8, sh: 8 });
    out.push(
      { p0: [a, top, a], pu: [b, top, a], pv: [a, bot, a], tex: t(8, 8), light: L.front },
      { p0: [a, top, b], pu: [a, top, a], pv: [a, bot, b], tex: t(0, 8), light: L.side },
      { p0: [b, top, a], pu: [b, top, b], pv: [b, bot, a], tex: t(16, 8), light: L.side },
      { p0: [a, top, b], pu: [b, top, b], pv: [a, top, a], tex: t(8, 0), light: L.top },
      { p0: [b, top, b], pu: [a, top, b], pv: [b, bot, b], tex: t(24, 8), light: L.back },
      { p0: [a, bot, a], pu: [b, bot, a], pv: [a, bot, b], tex: t(16, 0), light: L.bottom },
    );
  };
  box(0, 0);
  if (hat) box(0.5, 32);
  return out;
}

/* ---------- VORDA Skin+: лицо и объёмные детали на голове ---------- */
type M = number[]; // 3×4 по строкам: [r00 r01 r02 tx, r10 … ty, r20 … tz]
const I: M = [1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0];
function mul(a: M, b: M): M {
  const o = new Array<number>(12);
  for (let r = 0; r < 3; r++) {
    for (let c = 0; c < 3; c++) o[r * 4 + c] = a[r * 4] * b[c] + a[r * 4 + 1] * b[4 + c] + a[r * 4 + 2] * b[8 + c];
    o[r * 4 + 3] = a[r * 4] * b[3] + a[r * 4 + 1] * b[7] + a[r * 4 + 2] * b[11] + a[r * 4 + 3];
  }
  return o;
}
const tr = (t: V3): M => [1, 0, 0, t[0], 0, 1, 0, t[1], 0, 0, 1, t[2]];
function rotX(d: number): M {
  const c = Math.cos(rad(d)), s = Math.sin(rad(d));
  return [1, 0, 0, 0, 0, c, -s, 0, 0, s, c, 0];
}
function rotY(d: number): M {
  const c = Math.cos(rad(d)), s = Math.sin(rad(d));
  return [c, 0, s, 0, 0, 1, 0, 0, -s, 0, c, 0];
}
function rotZ(d: number): M {
  const c = Math.cos(rad(d)), s = Math.sin(rad(d));
  return [c, -s, 0, 0, s, c, 0, 0, 0, 0, 1, 0];
}
const FLIP: M = [1, 0, 0, 0, 0, 1, 0, 0, 0, 0, -1, 0];
/** Поворот детали в осях модели — как его ставит слой манекена (CSS rotateZ(z) rotateY(−y) rotateX(−x) с отражением z) */
const rotOf = (r: V3 | undefined): M => (r ? mul(FLIP, mul(mul(rotZ(r[2]), mul(rotY(-r[1]), rotX(-r[0]))), FLIP)) : I);
export const apply = (m: M, p: V3): V3 => [m[0] * p[0] + m[1] * p[1] + m[2] * p[2] + m[3], m[4] * p[0] + m[5] * p[1] + m[6] * p[2] + m[7], m[8] * p[0] + m[9] * p[1] + m[10] * p[2] + m[11]];
const sub = (a: V3, b: V3): V3 => [a[0] - b[0], a[1] - b[1], a[2] - b[2]];

/** Детали Skin+, прикреплённые к голове (причёска и аксессуары), — как layerTree для точки 'head' */
export function headPieces(cat: Catalog, sel: Selection): Piece[] {
  const all: Piece[] = [...(sel.hair && cat.hair[sel.hair] ? cat.hair[sel.hair].pieces : []), ...(sel.acc ?? []).flatMap((a) => cat.acc[a]?.pieces ?? [])];
  return all.filter((p) => p.bone === 'head');
}
// грани вокселя: +x −x +y −y +z −z; свет — как faceRGBASP (skins/layer.ts)
const VLIGHT = [0.86, 0.86, 0.62, 1.08, 0.74, 1];
export function voxelFaces(pieces: Piece[], colors: Partial<Record<Role, string>>): Face[] {
  const out: Face[] = [];
  const byName = new Map(pieces.map((p) => [p.piece, p]));
  const world = new Map<string, M>();
  const mOf = (p: Piece): M => {
    const hit = world.get(p.piece);
    if (hit) return hit;
    const pv = p.pivot ?? [0, 0, 0];
    const parent = p.parent ? byName.get(p.parent) : null;
    const m = parent ? mul(mOf(parent), mul(tr(pv), rotOf(p.rot))) : mul(tr(pv), rotOf(p.rot));
    world.set(p.piece, m);
    return m;
  };
  for (const p of pieces) {
    const m = mOf(p), s = p.chunk.s, pal = tintPal(p.chunk, colors), b = bytes(p.chunk.vox);
    const i8 = (x: number) => (x > 127 ? x - 256 : x);
    for (let i = 0; i + 4 < b.length; i += 5) {
      let x = i8(b[i]);
      const y = i8(b[i + 1]), z = i8(b[i + 2]), c = pal[b[i + 3]] ?? [200, 200, 200, 255];
      let mask = b[i + 4] & 63;
      if (p.mirror) {
        x = -x - 1;
        mask = (mask & ~3) | ((mask & 1) << 1) | ((mask & 2) >> 1);
      }
      if (c[3] === 0) continue;
      const o: V3 = [x * s, y * s, z * s];
      const P = (dx: number, dy: number, dz: number) => apply(m, [o[0] + dx * s, o[1] + dy * s, o[2] + dz * s]);
      const rgba: [number, number, number, number] = [c[0], c[1], c[2], c[3] ?? 255];
      const glow = !!c[4];
      // каждая видимая грань: угол и два ребра
      const quads: [number, V3, V3, V3][] = [
        [0, P(1, 0, 0), P(1, 0, 1), P(1, 1, 0)],
        [1, P(0, 0, 1), P(0, 0, 0), P(0, 1, 1)],
        [2, P(0, 1, 0), P(1, 1, 0), P(0, 1, 1)],
        [3, P(0, 0, 1), P(1, 0, 1), P(0, 0, 0)],
        [4, P(1, 0, 1), P(0, 0, 1), P(1, 1, 1)],
        [5, P(0, 0, 0), P(1, 0, 0), P(0, 1, 0)],
      ];
      for (const [f, p0, pu, pv] of quads) if (mask & (1 << f)) out.push({ p0, pu, pv, rgba, light: glow ? 1.1 : VLIGHT[f] });
    }
  }
  return out;
}
/** Лицо Skin+ поверх перёда головы (как .sp-face у манекена: 8×8 чуть впереди куска) */
export function faceOverlay(face: Tex): Face {
  const z = -4.02;
  return { p0: [-4, -8, z], pu: [4, -8, z], pv: [-4, 0, z], tex: { t: face, sx: 0, sy: 0, sw: face.w, sh: face.h }, light: 1 };
}

/* ---------- растеризация ---------- */
interface PFace {
  o: V3;
  u: V3;
  v: V3;
  f: Face;
}
function prepare(faces: Face[]): PFace[] {
  const out: PFace[] = [];
  for (const f of faces) {
    const o = project(f.p0), a = project(f.pu), b = project(f.pv);
    const u = sub(a, o), v = sub(b, o);
    // к камере смотрит грань, если в экране её обход «против часовой» (ось y вниз) — нормаль к зрителю
    if (u[0] * v[1] - u[1] * v[0] <= 1e-6) continue;
    out.push({ o, u, v, f });
  }
  return out;
}
/** Габариты проекции (по всем видимым граням) */
export function boundsOf(faces: PFace[]): [number, number, number, number] {
  let x0 = Infinity, y0 = Infinity, x1 = -Infinity, y1 = -Infinity;
  for (const { o, u, v } of faces)
    for (const p of [o, [o[0] + u[0], o[1] + u[1]], [o[0] + v[0], o[1] + v[1]], [o[0] + u[0] + v[0], o[1] + u[1] + v[1]]]) {
      if (p[0] < x0) x0 = p[0];
      if (p[0] > x1) x1 = p[0];
      if (p[1] < y0) y0 = p[1];
      if (p[1] > y1) y1 = p[1];
    }
  return [x0, y0, x1, y1];
}

export interface RenderOut {
  w: number;
  h: number;
  data: Uint8ClampedArray;
  /** во сколько раз уменьшили, чтобы вписать (1 — обычная голова) */
  scale: number;
}
/**
 * Голова в квадрат size×size: вписывание по габаритам с полем pad, Z-буфер, ближайший тексель, прозрачные тексели
 * второго слоя пропускаются. ref — габариты обычной головы со вторым слоем: всё, что не выше, рисуется в одном масштабе.
 */
export function renderFaces(faces: Face[], size: number, pad = 0.06): RenderOut {
  const pf = prepare(faces);
  const ref = boundsOf(prepare(headFaces({ w: 64, h: 64, data: new Uint8ClampedArray(64 * 64 * 4) }, true)));
  const b = boundsOf(pf);
  const [x0, y0, x1, y1] = [Math.min(b[0], ref[0]), Math.min(b[1], ref[1]), Math.max(b[2], ref[2]), Math.max(b[3], ref[3])];
  const room = size * (1 - 2 * pad);
  const k = room / Math.max(x1 - x0, y1 - y0, 1e-6);
  const kRef = room / Math.max(ref[2] - ref[0], ref[3] - ref[1]);
  const ox = (size - (x1 - x0) * k) / 2 - x0 * k, oy = (size - (y1 - y0) * k) / 2 - y0 * k;
  const data = new Uint8ClampedArray(size * size * 4);
  const zb = new Float32Array(size * size).fill(Infinity);
  for (const { o, u, v, f } of pf) {
    const O = [o[0] * k + ox, o[1] * k + oy], U = [u[0] * k, u[1] * k], Vv = [v[0] * k, v[1] * k];
    const det = U[0] * Vv[1] - U[1] * Vv[0];
    if (Math.abs(det) < 1e-9) continue;
    const xs = [O[0], O[0] + U[0], O[0] + Vv[0], O[0] + U[0] + Vv[0]], ys = [O[1], O[1] + U[1], O[1] + Vv[1], O[1] + U[1] + Vv[1]];
    const bx0 = Math.max(0, Math.floor(Math.min(...xs))), bx1 = Math.min(size - 1, Math.ceil(Math.max(...xs)));
    const by0 = Math.max(0, Math.floor(Math.min(...ys))), by1 = Math.min(size - 1, Math.ceil(Math.max(...ys)));
    for (let py = by0; py <= by1; py++) {
      for (let px = bx0; px <= bx1; px++) {
        const dx = px + 0.5 - O[0], dy = py + 0.5 - O[1];
        const s = (dx * Vv[1] - dy * Vv[0]) / det, t = (U[0] * dy - U[1] * dx) / det;
        if (s < 0 || s >= 1 || t < 0 || t >= 1) continue;
        const z = o[2] + s * u[2] + t * v[2];
        const i = py * size + px;
        if (z >= zb[i]) continue;
        let r: number, g: number, bl: number, a: number;
        if (f.tex) {
          const tx = Math.min(f.tex.t.w - 1, Math.floor(f.tex.sx + s * f.tex.sw)), ty = Math.min(f.tex.t.h - 1, Math.floor(f.tex.sy + t * f.tex.sh));
          if (ty >= f.tex.t.h) continue;
          const j = (ty * f.tex.t.w + tx) * 4, d = f.tex.t.data;
          if (d[j + 3] < 128) continue;
          (r = d[j]), (g = d[j + 1]), (bl = d[j + 2]), (a = 255);
        } else {
          [r, g, bl, a] = f.rgba!;
          if (a < 128) continue;
        }
        zb[i] = z;
        const q = i * 4;
        data[q] = Math.min(255, r * f.light);
        data[q + 1] = Math.min(255, g * f.light);
        data[q + 2] = Math.min(255, bl * f.light);
        data[q + 3] = 255;
      }
    }
  }
  return { w: size, h: size, data, scale: k / kRef };
}

/** Всё вместе: скин (+ второй слой), лицо и детали Skin+ на голове */
export function renderHead(skin: Tex, size: number, sp: { cat: Catalog; sel: Selection; colors: Partial<Record<Role, string>>; face: Tex | null } | null = null): RenderOut {
  const faces = headFaces(skin, true);
  if (sp) {
    if (sp.face) faces.push(faceOverlay(sp.face));
    faces.push(...voxelFaces(headPieces(sp.cat, sp.sel), sp.colors));
  }
  return renderFaces(faces, size);
}
