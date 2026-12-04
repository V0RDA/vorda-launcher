// Слой Skin+ на манекене: дерево деталей (шарниры, повороты покоя, раскачка) и коробки формы тела — в CSS 3D.
// Оси: модель мода (y вниз, лицо в −z) → CSS с отражением z, как в flex.ts: позиция (x, y, −z),
// поворот ModelPart → rotateZ(z) rotateY(−y) rotateX(−x). Чистые функции — layer.test.ts.
import { meshChunkLod } from '../workshop/vox';
import { planeStyles, SheetCache, sheetOf, type RGBA, type Sheet } from '../workshop/planes';
import { tintPal, texAt, type Catalog, type Piece, type Role, type Selection, type Vec3 } from './skinplus';

/** Точки крепления манекена (headAcc / chestAcc / limbAcc) и сдвиг кадра кости от них. */
export type Attach = 'head' | 'chest' | 'armR' | 'armL' | 'legR' | 'legL';
export const ATTACH: Record<string, [Attach, Vec3]> = {
  head: ['head', [0, 0, 0]], chest: ['chest', [0, 6, 0]], belly: ['chest', [0, 12, 0]],
  rightArm: ['armR', [0, 0, 0]], rightForearm: ['armR', [-1, 4, 0]], rightHand: ['armR', [-1, 8, 0]],
  leftArm: ['armL', [0, 0, 0]], leftForearm: ['armL', [1, 4, 0]], leftHand: ['armL', [1, 8, 0]],
  rightLeg: ['legR', [0, 0, 0]], rightShin: ['legR', [0, 6, 0]], rightFoot: ['legR', [0, 10, 0]],
  leftLeg: ['legL', [0, 0, 0]], leftShin: ['legL', [0, 6, 0]], leftFoot: ['legL', [0, 10, 0]],
};

/** Позиция и поворот покоя в CSS. */
export function placeCss(at: Vec3, rot: Vec3 | undefined, px: number): string {
  const t = `translate3d(${+(at[0] * px).toFixed(2)}px,${+(at[1] * px).toFixed(2)}px,${+(-at[2] * px).toFixed(2)}px)`;
  if (!rot) return t;
  return `${t} rotateZ(${rot[2]}deg) rotateY(${-rot[1]}deg) rotateX(${-rot[0]}deg)`;
}
/** Свет граней для кадра y вниз: +x/−x 0.86, +y (низ) 0.62, −y (верх) 1.08, +z (зад) 0.74, −z (перёд) 1. */
const LIGHT = [0.86, 0.86, 0.62, 1.08, 0.74, 1];
/** То же числами RGBA — для атласа плоскостей. */
export function faceRGBASP(pal: number[], f: number): RGBA {
  const [r, g, b, a = 255, glow = 0] = pal;
  const k = glow ? 1.1 : LIGHT[f];
  return [Math.min(255, Math.round(r * k)), Math.min(255, Math.round(g * k)), Math.min(255, Math.round(b * k)), a];
}
export function faceColorSP(pal: number[], f: number): string {
  const [r, g, b, a = 255, glow = 0] = pal;
  const k = glow ? 1.1 : LIGHT[f];
  const ch = (x: number) => Math.min(255, Math.round(x * k));
  return a < 255 ? `rgba(${ch(r)},${ch(g)},${ch(b)},${(a / 255).toFixed(2)})` : `rgb(${ch(r)},${ch(g)},${ch(b)})`;
}

export interface LayerNode {
  key: string;
  place: string;
  /** контейнер вокселей: отражение z (и x у зеркальных деталей) */
  flip: string;
  /** атлас граней детали (planes.ts): одна плоскость сетки — один 3D-слой, а не сотни прямоугольников */
  sheet: Sheet;
  planes: string[];
  /** раскачка: амплитуда (градусы) и задержка по глубине цепочки */
  sway: { amp: number; delay: number } | null;
  kids: LayerNode[];
}
// Атлас детали зависит только от куска и перекраски: кэш на кусок каталога (каталог живёт всё время)
const sheets = new SheetCache<Piece['chunk']>(8);
function sheetFor(p: Piece, colors: Partial<Record<Role, string>>, lod: number): Sheet {
  const pal = tintPal(p.chunk, colors);
  const key = lod + (p.chunk.tint?.some(Boolean) ? JSON.stringify(pal) : '');
  return sheets.get(p.chunk, key, () => sheetOf(meshChunkLod(p.chunk.vox, lod), (c, f) => faceRGBASP(pal[c] ?? [200, 200, 200, 255], f)));
}
/**
 * Детали выбора для одной точки крепления: корни (без parent) с сдвигом кости, дети — внутри родителя.
 * lod 2 — воксели вдвое крупнее (в танце: браузер сортирует и режет 3D-слои каждый кадр, их должно быть меньше).
 */
export function layerTree(cat: Catalog, sel: Selection, attach: Attach, px: number, colors: Partial<Record<Role, string>>, lod = 1): LayerNode[] {
  const pieces: Piece[] = [...(sel.hair && cat.hair[sel.hair] ? cat.hair[sel.hair].pieces : []), ...sel.acc.flatMap((a) => cat.acc[a]?.pieces ?? [])];
  const mine = pieces.filter((p) => ATTACH[p.bone]?.[0] === attach);
  const build = (p: Piece, depth: number, root: boolean): LayerNode => {
    const off = ATTACH[p.bone][1], pv = p.pivot ?? [0, 0, 0];
    const at: Vec3 = root ? [off[0] + pv[0], off[1] + pv[1], off[2] + pv[2]] : pv;
    const k = p.chunk.s * px * lod;
    const sheet = sheetFor(p, colors, lod);
    return {
      key: `${p.bone}/${p.piece}`,
      place: placeCss(at, p.rot, px),
      flip: `scale3d(${p.mirror ? -1 : 1},1,-1)`,
      sheet,
      planes: planeStyles(sheet, k),
      sway: p.sway ? { amp: Math.min(p.sway.max, 4 + p.sway.lag * 4) * (p.sway.bounce ? 0.5 : 1), delay: depth * 0.09 } : null,
      kids: mine.filter((c) => c.parent === p.piece && c.bone === p.bone).map((c) => build(c, depth + 1, false)),
    };
  };
  return mine.filter((p) => !p.parent).map((p) => build(p, 0, true));
}

/**
 * Коробки формы тела в точке крепления: грани с фоном-скином (UV по SkinPlus.texAt). Сама текстура — var(--sp-tex)
 * у контейнера: длинный dataURL склейки не повторяется в стиле каждой грани.
 */
export interface ShapeFace { style: string }
export function shapeBoxes(cat: Catalog, sel: Selection, attach: Attach, px: number, slim: boolean): ShapeFace[] {
  const body = cat.bodies[sel.body];
  if (!body) return [];
  const out: ShapeFace[] = [];
  for (const pc of body.pieces) {
    // заменённые кости (талия «Изящного») на манекене не рисуются: у ванильного тела нет отдельного живота
    if (body.replaces.includes(pc.bone)) continue;
    const a = ATTACH[pc.bone];
    if (!a || a[0] !== attach) continue;
    const [x0, y0, z0, x1, y1, z1] = pc.box, o = a[1];
    const X0 = (x0 + o[0]) * px, X1 = (x1 + o[0]) * px, Y0 = (y0 + o[1]) * px, Y1 = (y1 + o[1]) * px, Zf = -z0 * px, Zb = -z1 * px;
    const w = X1 - X0, h = Y1 - Y0, d = Zf - Zb;
    const front = pc.proj === 'front';
    // грань: размер, трансформ, углы в кадре кости для UV
    const faces: [number, number, number, string, Vec3, Vec3][] = [
      [4, w, h, `translate3d(${X0}px,${Y0}px,${Zf}px)`, [x0, y0, z0], [x1, y1, z0]],
      [5, w, h, `translate3d(${X1}px,${Y0}px,${Zb}px) rotateY(180deg)`, [x0, y0, z1], [x1, y1, z1]],
      [0, d, h, `translate3d(${X0}px,${Y0}px,${Zb}px) rotateY(-90deg)`, [x0, y0, z0], [x0, y1, z1]],
      [1, d, h, `translate3d(${X1}px,${Y0}px,${Zf}px) rotateY(90deg)`, [x1, y0, z0], [x1, y1, z1]],
      [2, w, d, `translate3d(${X0}px,${Y0}px,${Zb}px) rotateX(90deg)`, [x0, y0, z0], [x1, y0, z1]],
      [3, w, d, `translate3d(${X0}px,${Y1}px,${Zf}px) rotateX(-90deg)`, [x0, y1, z0], [x1, y1, z1]],
    ];
    for (const [f, fw, fh, tf, lo, hi] of faces) {
      const A = texAt(pc.bone, slim, front ? 4 : f, lo[0], lo[1], lo[2]), B = texAt(pc.bone, slim, front ? 4 : f, hi[0], hi[1], hi[2]);
      let u0 = Math.min(A[0], B[0]), u1 = Math.max(A[0], B[0]), v0 = Math.min(A[1], B[1]), v1 = Math.max(A[1], B[1]);
      if (u1 - u0 < 1) (u0 = Math.floor(u0)), (u1 = u0 + 1);
      if (v1 - v0 < 1) (v0 = Math.floor(v0)), (v1 = v0 + 1);
      const sx = fw / (u1 - u0), sy = fh / (v1 - v0);
      out.push({ style: `width:${fw.toFixed(2)}px;height:${fh.toFixed(2)}px;transform:${tf};background-image:var(--sp-tex);background-size:${(64 * sx).toFixed(2)}px ${(64 * sy).toFixed(2)}px;background-position:${(-u0 * sx).toFixed(2)}px ${(-v0 * sy).toFixed(2)}px` });
    }
  }
  return out;
}

/**
 * Те же грани формы тела, что shapeBoxes, числами для WebGL2-манекена (cosmetics-hd): 4 угла каждой грани в осях
 * манекена (x вправо, y вниз, z к зрителю; пиксели скина от точки крепления) — по часовой от верх-лево, как картинка
 * грани видна снаружи, — и прямоугольник текстуры [u0, v0, u1, v1] в текселях скина 64×64.
 */
export interface ShapeQuad { pts: [Vec3, Vec3, Vec3, Vec3]; uv: [number, number, number, number] }
export function shapeQuads(cat: Catalog, sel: Selection, attach: Attach, slim: boolean): ShapeQuad[] {
  const body = cat.bodies[sel.body];
  if (!body) return [];
  const out: ShapeQuad[] = [];
  for (const pc of body.pieces) {
    if (body.replaces.includes(pc.bone)) continue;
    const a = ATTACH[pc.bone];
    if (!a || a[0] !== attach) continue;
    const [x0, y0, z0, x1, y1, z1] = pc.box, o = a[1];
    const X0 = x0 + o[0], X1 = x1 + o[0], Y0 = y0 + o[1], Y1 = y1 + o[1], Zf = -z0, Zb = -z1;
    const front = pc.proj === 'front';
    // грань: углы (как трансформы граней в shapeBoxes) и углы в кадре кости для UV
    const faces: [number, [Vec3, Vec3, Vec3, Vec3], Vec3, Vec3][] = [
      [4, [[X0, Y0, Zf], [X1, Y0, Zf], [X1, Y1, Zf], [X0, Y1, Zf]], [x0, y0, z0], [x1, y1, z0]],
      [5, [[X1, Y0, Zb], [X0, Y0, Zb], [X0, Y1, Zb], [X1, Y1, Zb]], [x0, y0, z1], [x1, y1, z1]],
      [0, [[X0, Y0, Zb], [X0, Y0, Zf], [X0, Y1, Zf], [X0, Y1, Zb]], [x0, y0, z0], [x0, y1, z1]],
      [1, [[X1, Y0, Zf], [X1, Y0, Zb], [X1, Y1, Zb], [X1, Y1, Zf]], [x1, y0, z0], [x1, y1, z1]],
      [2, [[X0, Y0, Zb], [X1, Y0, Zb], [X1, Y0, Zf], [X0, Y0, Zf]], [x0, y0, z0], [x1, y0, z1]],
      [3, [[X0, Y1, Zf], [X1, Y1, Zf], [X1, Y1, Zb], [X0, Y1, Zb]], [x0, y1, z0], [x1, y1, z1]],
    ];
    for (const [f, pts, lo, hi] of faces) {
      const A = texAt(pc.bone, slim, front ? 4 : f, lo[0], lo[1], lo[2]), B = texAt(pc.bone, slim, front ? 4 : f, hi[0], hi[1], hi[2]);
      let u0 = Math.min(A[0], B[0]), u1 = Math.max(A[0], B[0]), v0 = Math.min(A[1], B[1]), v1 = Math.max(A[1], B[1]);
      if (u1 - u0 < 1) (u0 = Math.floor(u0)), (u1 = u0 + 1);
      if (v1 - v0 < 1) (v0 = Math.floor(v0)), (v1 = v0 + 1);
      out.push({ pts, uv: [u0, v0, u1, v1] });
    }
  }
  return out;
}
/** Детали Skin+ (причёска, аксессуары) одной точки крепления — для сцены WebGL2 (как layerTree, без CSS) */
export function attachPieces(cat: Catalog, sel: Selection, attach: Attach): Piece[] {
  const pieces: Piece[] = [...(sel.hair && cat.hair[sel.hair] ? cat.hair[sel.hair].pieces : []), ...sel.acc.flatMap((a) => cat.acc[a]?.pieces ?? [])];
  return pieces.filter((p) => ATTACH[p.bone]?.[0] === attach);
}
