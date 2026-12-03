// Плоскости-атласы для воксельных вещей на манекене (N21, «Skin+ и крылья — ужасно лагает»).
// Раньше каждый склеенный прямоугольник грани был отдельным <span> с matrix3d в preserve-3d — отдельным 3D-слоем
// браузера: причёска давала 1–2 тыс. слоёв, и каждый кадр танца или поворота браузер сортировал и сводил их все.
// Здесь все грани одного направления на одной плоскости сетки — один слой: прямоугольник по их границам с картинкой
// (кусочек атласа куска, пиксель = воксель). Слоёв меньше в 8–20 раз, картинка та же — грани лежат на целой сетке.
// Чистые функции (тесты — planes.test.ts); в DOM — только sheetUrl (canvas → dataURL, кэш на атлас).
import { bytes, type Quad } from './vox';
import type { Shader } from './voxShade';

export type RGBA = [number, number, number, number];
/** Плоскость: грань f на координате plane, прямоугольник u/v/w/h в сетке куска и место x/y в атласе. */
export interface Plane {
  f: number;
  plane: number;
  u: number;
  v: number;
  w: number;
  h: number;
  x: number;
  y: number;
}
/** Атлас куска: плоскости (в клетках сетки) и пиксели RGBA (w·sub)×(h·sub): sub текселей на клетку (HD — 4, без тени — 1). */
export interface Sheet {
  planes: Plane[];
  w: number;
  h: number;
  sub: number;
  px: Uint8ClampedArray;
}

/**
 * Склейка граней в плоскости и упаковка в атлас полками. Между плоскостями — 1 прозрачный пиксель,
 * чтобы при масштабе соседние кусочки не подмешивались.
 */
export function sheetOf(quads: Quad[], color: (c: number, f: number) => RGBA, shader?: Shader): Sheet {
  // замер 24.11 (танец, «Кудрявый диджей»): прямоугольник по границам всей плоскости быстрее, чем связные куски
  // или жадная нарезка по форме — у браузера дорого число слоёв, а не их пересечения
  const groups = new Map<number, Quad[]>();
  for (const q of quads) {
    const k = q.f * 4096 + (q.plane + 2048);
    let g = groups.get(k);
    if (!g) groups.set(k, (g = []));
    g.push(q);
  }
  const planes: (Plane & { qs: Quad[] })[] = [];
  for (const qs of groups.values()) {
    let u0 = Infinity, v0 = Infinity, u1 = -Infinity, v1 = -Infinity;
    for (const q of qs) {
      u0 = Math.min(u0, q.u);
      v0 = Math.min(v0, q.v);
      u1 = Math.max(u1, q.u + q.w);
      v1 = Math.max(v1, q.v + q.h);
    }
    planes.push({ f: qs[0].f, plane: qs[0].plane, u: u0, v: v0, w: u1 - u0, h: v1 - v0, x: 0, y: 0, qs });
  }
  // полки: высокие первыми, ширина атласа — около квадрата по площади, но не уже самой широкой плоскости
  const area = planes.reduce((s, p) => s + (p.w + 1) * (p.h + 1), 0);
  const W = Math.max(...planes.map((p) => p.w + 1), Math.ceil(Math.sqrt(area * 1.2)), 1);
  const order = [...planes].sort((a, b) => b.h - a.h || b.w - a.w);
  let x = 0, y = 0, row = 0;
  for (const p of order) {
    if (x + p.w > W) {
      x = 0;
      y += row + 1;
      row = 0;
    }
    p.x = x;
    p.y = y;
    x += p.w + 1;
    row = Math.max(row, p.h);
  }
  const H = Math.max(1, y + row);
  if (shader) return { planes: planes.map(({ qs: _qs, ...p }) => p), w: W, h: H, sub: shader.sub, px: paintHd(planes, W, H, shader) };
  const px = new Uint8ClampedArray(W * H * 4);
  for (const p of planes)
    for (const q of p.qs) {
      const c = color(q.c, q.f);
      for (let dv = 0; dv < q.h; dv++) {
        let i = ((p.y + q.v - p.v + dv) * W + (p.x + q.u - p.u)) * 4;
        for (let du = 0; du < q.w; du++, i += 4) {
          px[i] = c[0];
          px[i + 1] = c[1];
          px[i + 2] = c[2];
          px[i + 3] = c[3];
        }
      }
    }
  return { planes: planes.map(({ qs: _qs, ...p }) => p), w: W, h: H, sub: 1, px };
}

/**
 * HD-атлас (cosmetics-hd): каждая клетка — sub×sub текселей, цвет плавно между четырьмя углами (тени вершин из
 * voxShade.ts). В игре те же углы — цвета вершин квада, видеокарта так же плавно их смешивает.
 */
function paintHd(planes: (Plane & { qs: Quad[] })[], W: number, H: number, sh: Shader): Uint8ClampedArray {
  const n = sh.sub, PW = W * n, px = new Uint8ClampedArray(PW * H * n * 4);
  const c: number[][] = [[0, 0, 0, 0], [0, 0, 0, 0], [0, 0, 0, 0], [0, 0, 0, 0]];
  const wt = Array.from({ length: n }, (_, i) => (i + 0.5) / n);
  for (const p of planes)
    for (const q of p.qs)
      for (let dv = 0; dv < q.h; dv++)
        for (let du = 0; du < q.w; du++) {
          sh.corners(q, q.u + du, q.v + dv, c);
          const x0 = (p.x + q.u - p.u + du) * n, y0 = (p.y + q.v - p.v + dv) * n;
          for (let j = 0; j < n; j++) {
            const fy = wt[j];
            let i = ((y0 + j) * PW + x0) * 4;
            for (let k = 0; k < n; k++, i += 4) {
              const fx = wt[k], a = (1 - fx) * (1 - fy), b = fx * (1 - fy), d = fx * fy, e = (1 - fx) * fy;
              px[i] = c[0][0] * a + c[1][0] * b + c[2][0] * d + c[3][0] * e;
              px[i + 1] = c[0][1] * a + c[1][1] * b + c[2][1] * d + c[3][1] * e;
              px[i + 2] = c[0][2] * a + c[1][2] * b + c[2][2] * d + c[3][2] * e;
              px[i + 3] = c[0][3];
            }
          }
        }
  return px;
}

// для грани: ось нормали и две оси плоскости (u — ширина, v — высота) — как FACE_AXES в vox.ts
const AXES: [number, number, number][] = [[0, 2, 1], [0, 2, 1], [1, 0, 2], [1, 0, 2], [2, 0, 1], [2, 0, 1]];
/**
 * matrix3d плоскости: x слоя → ось u, y → ось v, лицевая сторона слоя (+z) → наружу из вокселя. У граней «минус»
 * (f нечётная) нормаль развёрнута, поэтому backface-visibility: hidden прячет ровно те плоскости, что смотрят от
 * зрителя, — браузер сводит вдвое меньше слоёв (замер: танец 6,5 → 20 FPS на «Кудрявом диджее»).
 */
export function planeCss(p: Pick<Plane, 'f' | 'plane' | 'u' | 'v'>, k: number): string {
  const [n, u, v] = AXES[p.f];
  const m = [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1];
  m[u] = 1; // столбец 0 — ось u
  m[4 + v] = 1; // столбец 1 — ось v
  m[8 + n] = p.f % 2 ? -1 : 1; // столбец 2 — нормаль наружу
  m[12 + n] = p.plane * k;
  m[12 + u] = p.u * k;
  m[12 + v] = p.v * k;
  return `matrix3d(${m.map((x) => +x.toFixed(3)).join(',')})`;
}

/** Стили плоскостей при масштабе k (пикселей экрана на клетку); атлас — через --sheet у контейнера. */
export function planeStyles(s: Sheet, k: number): string[] {
  const bs = `background-size:${+(s.w * k).toFixed(3)}px ${+(s.h * k).toFixed(3)}px`;
  return s.planes.map(
    (p) =>
      `width:${+(p.w * k).toFixed(3)}px;height:${+(p.h * k).toFixed(3)}px;transform:${planeCss(p, k)};${bs};background-position:${+(-p.x * k).toFixed(3)}px ${+(-p.y * k).toFixed(3)}px`,
  );
}

/** Сколько видимых граней вокселей у куска (для замеров и тестов). */
export function faceCount(vox: string): number {
  const b = bytes(vox);
  let n = 0;
  for (let i = 4; i < b.length; i += 5) for (let m = b[i] & 63; m; m &= m - 1) n++;
  return n;
}

/* ---------- кэши: склейка и атлас не пересчитываются при смене вещей, повороте и танце ---------- */
const urls = new WeakMap<Sheet, string>();
/** Атлас картинкой (dataURL). Один раз на атлас; dataURL живёт, пока жив атлас в кэше. */
export function sheetUrl(s: Sheet): string {
  let u = urls.get(s);
  if (u !== undefined) return u;
  u = '';
  if (typeof document !== 'undefined') {
    const c = document.createElement('canvas');
    c.width = s.w * s.sub;
    c.height = s.h * s.sub;
    const x = c.getContext('2d', { willReadFrequently: true });
    if (x) {
      x.putImageData(new ImageData(s.px as Uint8ClampedArray<ArrayBuffer>, s.w * s.sub, s.h * s.sub), 0, 0);
      u = c.toDataURL('image/png');
    }
  }
  urls.set(s, u);
  return u;
}

/**
 * Кэш с вытеснением старейшего: ключ — объект куска (каталог и модели живут всё время), внутри — до `per` вариантов
 * (палитра, детализация). Перекраска пипеткой не копит атласы без предела.
 */
export class SheetCache<K extends object> {
  private m = new WeakMap<K, Map<string, Sheet>>();
  constructor(private per = 6) {}
  get(owner: K, key: string, make: () => Sheet): Sheet {
    let inner = this.m.get(owner);
    if (!inner) this.m.set(owner, (inner = new Map()));
    const hit = inner.get(key);
    if (hit) {
      inner.delete(key);
      inner.set(key, hit);
      return hit;
    }
    const s = make();
    inner.set(key, s);
    while (inner.size > this.per) inner.delete(inner.keys().next().value!);
    return s;
  }
  size(owner: K): number {
    return this.m.get(owner)?.size ?? 0;
  }
}
