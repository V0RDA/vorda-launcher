// Геометрия WebGL2-манекена (cosmetics-hd): построители вершин — кубоиды со скином (развёртка Minecraft как
// character/skin.ts), HD-воксели моделей мода (тени вершин voxShade.ts — те же, что core/VoxMesh в игре),
// цветные коробки вещей без модели, ореолы. Строится один раз при смене образа, в кадре не трогается.
// Вершина — 40 байт: позиция (3 float), нормаль (3 float), UV (2 float), цвет RGBA (4 байта), номер кости (float).
import { faceShade, halos, jitter, occupancy, HALO_ALPHA } from '../voxShade';

export const STRIDE = 40;
/** Материалы — по одному draw call на каждый */
export type Mat = 'color' | 'glow' | 'glass' | 'halo' | 'skin' | 'cape' | 'pet' | 'petGlow' | 'petGlass' | 'spskin' | 'face' | 'wing';
// порядок отрисовки: непрозрачные, потом со смешением (стекло, крылья-картинки, ореолы)
export const MATS: Mat[] = ['color', 'skin', 'spskin', 'face', 'cape', 'pet', 'petGlow', 'glow', 'glass', 'petGlass', 'wing', 'halo'];

/** Растущий буфер вершин и индексов одного материала */
export class Builder {
  f = new Float32Array(4096);
  u = new Uint8Array(this.f.buffer);
  idx = new Uint32Array(2048);
  n = 0; // вершин
  ni = 0; // индексов
  private grow(verts: number, inds: number) {
    if ((this.n + verts) * 10 > this.f.length) {
      const f = new Float32Array(Math.max(this.f.length * 2, (this.n + verts) * 10));
      f.set(this.f);
      this.f = f;
      this.u = new Uint8Array(f.buffer);
    }
    if (this.ni + inds > this.idx.length) {
      const i = new Uint32Array(Math.max(this.idx.length * 2, this.ni + inds));
      i.set(this.idx);
      this.idx = i;
    }
  }
  vert(x: number, y: number, z: number, nx: number, ny: number, nz: number, u: number, v: number, rgba: number, bone: number): number {
    const o = this.n * 10;
    const f = this.f;
    f[o] = x; f[o + 1] = y; f[o + 2] = z; f[o + 3] = nx; f[o + 4] = ny; f[o + 5] = nz; f[o + 6] = u; f[o + 7] = v;
    const b = (o + 8) * 4;
    this.u[b] = (rgba >>> 24) & 255; this.u[b + 1] = (rgba >>> 16) & 255; this.u[b + 2] = (rgba >>> 8) & 255; this.u[b + 3] = rgba & 255;
    f[o + 9] = bone;
    return this.n++;
  }
  /** Квад из 4 вершин (по кругу); диагональ — по более светлой паре (как VoxMesh), если даны тени */
  quad(a: number, b: number, c: number, d: number, flip = false) {
    this.grow(0, 6);
    const i = this.idx;
    if (flip) (i[this.ni++] = b), (i[this.ni++] = c), (i[this.ni++] = d), (i[this.ni++] = d), (i[this.ni++] = a), (i[this.ni++] = b);
    else (i[this.ni++] = a), (i[this.ni++] = b), (i[this.ni++] = c), (i[this.ni++] = c), (i[this.ni++] = d), (i[this.ni++] = a);
  }
  reserve(verts: number) {
    this.grow(verts, 0);
  }
}
export type Builders = Record<Mat, Builder>;
export const builders = (): Builders => Object.fromEntries(MATS.map((m) => [m, new Builder()])) as Builders;
export const rgba = (r: number, g: number, b: number, a = 255) => ((r & 255) << 24) | ((g & 255) << 16) | ((b & 255) << 8) | (a & 255);

/* ---------- кубоид со скином: грани и развёртка как character/skin.ts (CSS-манекен) ---------- */
// Грань: нормаль и 4 угла (от верх-лево по часовой, как текстура видна снаружи), в долях кубоида 0..1
// Оси манекена: x вправо, y вниз, z к зрителю (перёд персонажа — +z, как CSS-грань front с translateZ(+D/2)).
type FaceDef = { n: [number, number, number]; c: [number, number, number][] };
const CUBE: Record<'front' | 'back' | 'right' | 'left' | 'top' | 'bottom', FaceDef> = {
  front: { n: [0, 0, 1], c: [[0, 0, 1], [1, 0, 1], [1, 1, 1], [0, 1, 1]] },
  back: { n: [0, 0, -1], c: [[1, 0, 0], [0, 0, 0], [0, 1, 0], [1, 1, 0]] },
  // CSS right — rotateY(−90°): грань смотрит в −x (правая сторона персонажа — слева на экране)
  right: { n: [-1, 0, 0], c: [[0, 0, 0], [0, 0, 1], [0, 1, 1], [0, 1, 0]] },
  left: { n: [1, 0, 0], c: [[1, 0, 1], [1, 0, 0], [1, 1, 0], [1, 1, 1]] },
  top: { n: [0, -1, 0], c: [[0, 0, 0], [1, 0, 0], [1, 0, 1], [0, 0, 1]] },
  bottom: { n: [0, 1, 0], c: [[0, 1, 1], [1, 1, 1], [1, 1, 0], [0, 1, 0]] },
};
/** Источник текстуры грани [u, v, ширина, высота] в текселях; null — грани нет */
export type FaceUV = Partial<Record<keyof typeof CUBE, [number, number, number, number] | null>>;
/** Стандартная развёртка кубоида Minecraft (u, v, w, h, d) — character/skin.ts faces() */
export function mcUV(u: number, v: number, w: number, h: number, d: number): FaceUV {
  return {
    top: [u + d, v, w, d],
    bottom: [u + d + w, v, w, d],
    right: [u, v + d, d, h],
    front: [u + d, v + d, w, h],
    left: [u + d + w, v + d, d, h],
    back: [u + d + w + d, v + d, w, h],
  };
}
/**
 * Кубоид [x0..x1]×[y0..y1]×[z0..z1] (пиксели манекена) с текстурой tw×th на кость bone. У «bottom» Minecraft
 * развёртка снизу перевёрнута по v — как в CSS-манекене (там фон грани bottom не переворачивается, rotateX(−90°)
 * сам кладёт его так же).
 */
export function texCube(B: Builder, box: number[], uv: FaceUV, tw: number, th: number, bone: number, tint = -1) {
  const [x0, y0, z0, x1, y1, z1] = box;
  for (const [name, F] of Object.entries(CUBE) as [keyof typeof CUBE, FaceDef][]) {
    const t = uv[name];
    if (!t) continue;
    const [su, sv, sw, sh] = t;
    const U = [su / tw, (su + sw) / tw], V = [sv / th, (sv + sh) / th];
    B.reserve(4);
    const vi: number[] = [];
    F.c.forEach((c, k) => {
      const uu = k === 0 || k === 3 ? U[0] : U[1], vv = k < 2 ? V[0] : V[1];
      vi.push(B.vert(x0 + (x1 - x0) * c[0], y0 + (y1 - y0) * c[1], z0 + (z1 - z0) * c[2], F.n[0], F.n[1], F.n[2], uu, vv, tint, bone));
    });
    B.quad(vi[0], vi[1], vi[2], vi[3]);
  }
}
/** Цветной кубоид (коробки вещей без модели, предметы танцев) */
export function colorCube(B: Builder, box: number[], color: number, bone: number) {
  const [x0, y0, z0, x1, y1, z1] = box;
  for (const F of Object.values(CUBE)) {
    B.reserve(4);
    const vi = F.c.map((c) => B.vert(x0 + (x1 - x0) * c[0], y0 + (y1 - y0) * c[1], z0 + (z1 - z0) * c[2], F.n[0], F.n[1], F.n[2], 0, 0, color, bone));
    B.quad(vi[0], vi[1], vi[2], vi[3]);
  }
}

/* ---------- HD-воксели модели мода (vox.ts: 5 байт на воксель; оси модели — y вверх, перёд −z) ---------- */
// Грани: +x −x +y −y +z −z, углы — как CORNERS в VoxMesh.java / NexusCosmetics (единичные смещения)
const VC: number[][][] = [
  [[1, 0, 0], [1, 1, 0], [1, 1, 1], [1, 0, 1]], [[0, 0, 1], [0, 1, 1], [0, 1, 0], [0, 0, 0]],
  [[0, 1, 1], [1, 1, 1], [1, 1, 0], [0, 1, 0]], [[0, 0, 0], [1, 0, 0], [1, 0, 1], [0, 0, 1]],
  [[1, 0, 1], [1, 1, 1], [0, 1, 1], [0, 0, 1]], [[0, 0, 0], [0, 1, 0], [1, 1, 0], [1, 0, 0]],
];
const VN = [[1, 0, 0], [-1, 0, 0], [0, 1, 0], [0, -1, 0], [0, 0, 1], [0, 0, -1]];
const AX: [number, number, number][] = [[0, 2, 1], [0, 2, 1], [1, 0, 2], [1, 0, 2], [2, 0, 1], [2, 0, 1]];
const i8 = (b: number) => (b > 127 ? b - 256 : b);

/**
 * Кусок модели в единицах вокселя (кость несёт масштаб s и всю цепочку узлов): непрозрачные — color, светящиеся —
 * glow, полупрозрачные — glass; ореолы — halo. Цвет вершины = палитра × зерно × тень вершины (AO, фаска) — как в игре;
 * направленный свет даёт шейдер по нормали.
 */
export function voxChunk(Bs: Builders, b: Uint8Array, pal: readonly (readonly number[])[], s: number, bone: number, withHalos = true) {
  const occ = occupancy(b);
  const sh = [0, 0, 0, 0], p = [0, 0, 0];
  for (let i = 0; i + 4 < b.length; i += 5) {
    const x = i8(b[i]), y = i8(b[i + 1]), z = i8(b[i + 2]), mask = b[i + 4] & 63;
    const c = pal[b[i + 3]] ?? [200, 200, 200, 255];
    const glow = c[4] === 1, a = c[3] ?? 255;
    const B = glow ? Bs.glow : a < 255 ? Bs.glass : Bs.color;
    const j = glow ? 1 : jitter(x, y, z, c[5] ?? 0);
    for (let f = 0; f < 6; f++) {
      if (!(mask & (1 << f))) continue;
      faceShade(occ, x, y, z, f, c, sh);
      const [, u, v] = AX[f];
      B.reserve(4);
      const vi = [0, 0, 0, 0];
      for (let k = 0; k < 4; k++) {
        const cr = VC[f][k];
        p[0] = cr[0]; p[1] = cr[1]; p[2] = cr[2];
        const ci = p[u] === 0 ? (p[v] === 0 ? 0 : 3) : p[v] === 0 ? 1 : 2; // угол faceShade
        const m = j * sh[ci];
        vi[k] = B.vert(x + cr[0], y + cr[1], z + cr[2], VN[f][0], VN[f][1], VN[f][2], 0, 0, rgba(Math.min(255, Math.round(c[0] * m)), Math.min(255, Math.round(c[1] * m)), Math.min(255, Math.round(c[2] * m)), a), bone);
      }
      // анизотропная тень: диагональ по светлой паре (без тёмного шва), как VoxMesh.put
      const cid = (k: number) => {
        const cr = VC[f][k];
        return cr[u] === 0 ? (cr[v] === 0 ? 0 : 3) : cr[v] === 0 ? 1 : 2;
      };
      B.quad(vi[0], vi[1], vi[2], vi[3], sh[cid(0)] + sh[cid(2)] < sh[cid(1)] + sh[cid(3)]);
    }
  }
  if (withHalos) for (const h of halos(b, pal, s)) halo(Bs.halo, h.x / s, h.y / s, h.z / s, h.r / s, h.rgb, bone);
}
/** Ореол: три скрещённые плоскости, цвет в центре, прозрачные края (как VoxMesh.haloQuads) */
export function halo(B: Builder, cx: number, cy: number, cz: number, r: number, rgb: readonly number[], bone: number) {
  const mid = rgba(rgb[0], rgb[1], rgb[2], HALO_ALPHA), edge = rgba(rgb[0], rgb[1], rgb[2], 0);
  for (let axis = 0; axis < 3; axis++) {
    const a = (axis + 1) % 3, bb = (axis + 2) % 3;
    for (let q = 0; q < 4; q++) {
      const sa = q === 0 || q === 3 ? 1 : -1, sb = q < 2 ? 1 : -1;
      const pts = [[0, 0], [sa * r, 0], [sa * r * 0.7, sb * r * 0.7], [0, sb * r]];
      B.reserve(4);
      const vi = pts.map(([pa, pb], k) => {
        const v = [cx, cy, cz];
        v[a] += pa;
        v[bb] += pb;
        return B.vert(v[0], v[1], v[2], 0, 0, 1, 0, 0, k === 0 ? mid : edge, bone);
      });
      B.quad(vi[0], vi[1], vi[2], vi[3]);
    }
  }
}
