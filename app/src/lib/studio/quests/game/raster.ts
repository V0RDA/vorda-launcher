// Студия: quests — предпросмотр «Как в игре». Программная растеризация в духе GUI Minecraft 1.20.1:
// координаты GUI × масштаб интерфейса, четырёхугольники с UV и цветом вершин, выборка текстур «ближайший пиксель»
// (или сглаживание для текстур с `blur` в .mcmeta), повтор UV, смешение SRC_ALPHA / ONE_MINUS_SRC_ALPHA,
// отбрасывание почти прозрачных точек текстуры (alpha < 0.1, как шейдеры position_tex*), прямоугольник отсечения.
// Один код и в окне Студии, и в тестах node — кадр получается одинаковым.

export interface Tex {
  w: number;
  h: number;
  /** RGBA, по строкам */
  px: Uint8ClampedArray | Uint8Array;
  /** сглаживание (mcmeta `texture.blur`) */
  blur?: boolean;
}

/** Цвет ARGB как в Minecraft: 0xAARRGGBB */
export type Argb = number;

export const argbOf = (a: number, r: number, g: number, b: number): Argb => ((a & 255) << 24 | (r & 255) << 16 | (g & 255) << 8 | (b & 255)) >>> 0;
export const alphaOf = (c: Argb) => (c >>> 24) & 255;
export const withAlphaC = (c: Argb, a: number): Argb => argbOf(a, c >> 16, c >> 8, c);

type M = [number, number, number, number, number, number];

export class Frame {
  readonly w: number;
  readonly h: number;
  readonly px: Uint8ClampedArray<ArrayBuffer>;
  /** масштаб интерфейса (GUI scale) */
  readonly scale: number;
  /** глубина GUI (pose z): предметы рисуются на z+100, окно квеста на 310 — плоские слои ниже их не перекрывают */
  z = 0;
  private depth: Float32Array;
  private m: M;
  private stack: M[] = [];
  private clips: [number, number, number, number][] = [];

  constructor(w: number, h: number, scale: number) {
    this.w = w;
    this.h = h;
    this.scale = scale;
    this.px = new Uint8ClampedArray(w * h * 4);
    this.depth = new Float32Array(w * h).fill(-Infinity);
    this.m = [scale, 0, 0, scale, 0, 0];
  }

  /** ширина и высота экрана в точках GUI (как getGuiScaledWidth/Height) */
  get gw() {
    return Math.ceil(this.w / this.scale);
  }
  get gh() {
    return Math.ceil(this.h / this.scale);
  }

  clear(c: Argb) {
    const r = (c >> 16) & 255, g = (c >> 8) & 255, b = c & 255;
    for (let i = 0; i < this.px.length; i += 4) {
      this.px[i] = r;
      this.px[i + 1] = g;
      this.px[i + 2] = b;
      this.px[i + 3] = 255;
    }
    this.depth.fill(-Infinity);
  }

  push() {
    this.stack.push([...this.m] as M);
  }
  pop() {
    this.m = this.stack.pop() ?? this.m;
  }
  translate(x: number, y: number) {
    const m = this.m;
    m[4] += m[0] * x + m[2] * y;
    m[5] += m[1] * x + m[3] * y;
  }
  scaleBy(sx: number, sy: number) {
    const m = this.m;
    m[0] *= sx;
    m[1] *= sx;
    m[2] *= sy;
    m[3] *= sy;
  }
  /** поворот по часовой (ось Z вглубь экрана, как Axis.ZP в Minecraft), радианы */
  rotate(rad: number) {
    const c = Math.cos(rad), s = Math.sin(rad);
    const [a, b, cc, d] = this.m;
    this.m[0] = a * c + cc * s;
    this.m[1] = b * c + d * s;
    this.m[2] = -a * s + cc * c;
    this.m[3] = -b * s + d * c;
  }

  /** отсечение в точках GUI (как scissor у Panel) */
  pushClip(x: number, y: number, w: number, h: number) {
    const s = this.scale;
    let c: [number, number, number, number] = [Math.round(x * s), Math.round(y * s), Math.round((x + w) * s), Math.round((y + h) * s)];
    const p = this.clips[this.clips.length - 1];
    if (p) c = [Math.max(c[0], p[0]), Math.max(c[1], p[1]), Math.min(c[2], p[2]), Math.min(c[3], p[3])];
    this.clips.push(c);
  }
  popClip() {
    this.clips.pop();
  }

  private tx(x: number, y: number): [number, number] {
    const m = this.m;
    return [m[0] * x + m[2] * y + m[4], m[1] * x + m[3] * y + m[5]];
  }

  /** сплошной прямоугольник (Color4I.draw / fill) */
  rect(x: number, y: number, w: number, h: number, c: Argb) {
    if (w <= 0 || h <= 0 || alphaOf(c) === 0) return;
    this.quad([x, y, x + w, y, x + w, y + h, x, y + h], null, [c, c, c, c], null);
  }

  /** вертикальный градиент (fillGradient) */
  gradient(x: number, y: number, w: number, h: number, top: Argb, bottom: Argb) {
    if (w <= 0 || h <= 0) return;
    this.quad([x, y, x + w, y, x + w, y + h, x, y + h], null, [top, top, bottom, bottom], null);
  }

  /** текстура в прямоугольнике, UV 0..1 (или больше — повтор) */
  image(t: Tex | null | undefined, x: number, y: number, w: number, h: number, c: Argb = 0xffffffff, u0 = 0, v0 = 0, u1 = 1, v1 = 1) {
    if (!t || w === 0 || h === 0) return;
    this.quad([x, y, x + w, y, x + w, y + h, x, y + h], [u0, v0, u1, v0, u1, v1, u0, v1], [c, c, c, c], t);
  }

  /**
   * Четырёхугольник: 4 вершины (x,y)×4 по кругу, UV и цвета вершин. Растеризуется как выпуклый многоугольник;
   * UV и цвет — по аффинной схеме от вершин 0, 1, 3 (у GUI это всегда параллелограмм).
   */
  quad(xy: number[], uv: number[] | null, col: Argb[], t: Tex | null) {
    const P: [number, number][] = [this.tx(xy[0], xy[1]), this.tx(xy[2], xy[3]), this.tx(xy[4], xy[5]), this.tx(xy[6], xy[7])];
    const clip = this.clips[this.clips.length - 1] ?? [0, 0, this.w, this.h];
    const minX = Math.max(clip[0], 0, Math.floor(Math.min(P[0][0], P[1][0], P[2][0], P[3][0])));
    const maxX = Math.min(clip[2], this.w, Math.ceil(Math.max(P[0][0], P[1][0], P[2][0], P[3][0])));
    const minY = Math.max(clip[1], 0, Math.floor(Math.min(P[0][1], P[1][1], P[2][1], P[3][1])));
    const maxY = Math.min(clip[3], this.h, Math.ceil(Math.max(P[0][1], P[1][1], P[2][1], P[3][1])));
    if (minX >= maxX || minY >= maxY) return;
    // базис: e1 = P1-P0, e2 = P3-P0
    const ox = P[0][0], oy = P[0][1];
    const e1x = P[1][0] - ox, e1y = P[1][1] - oy, e2x = P[3][0] - ox, e2y = P[3][1] - oy;
    const det = e1x * e2y - e1y * e2x;
    const solid = !t && col.every((c) => c === col[0]);
    const A = (k: number) => [(col[k] >>> 24) & 255, (col[k] >> 16) & 255, (col[k] >> 8) & 255, col[k] & 255];
    const c0 = A(0), c1 = A(1), c3 = A(3);
    // s, q (координаты в базисе e1, e2) линейны по x и y экрана — шагаем приращениями
    const dsx = det ? e2y / det : 0, dqx = det ? -e1y / det : 0;
    const dsy = det ? -e2x / det : 0, dqy = det ? e1x / det : 0;
    const lin = (v0: number, v1: number, v3: number) => [v1 - v0, v3 - v0];
    const [aS, aQ] = lin(c0[0], c1[0], c3[0]), [rS, rQ] = lin(c0[1], c1[1], c3[1]), [gS, gQ] = lin(c0[2], c1[2], c3[2]), [bS, bQ] = lin(c0[3], c1[3], c3[3]);
    const uvOn = !!(t && uv);
    const [uS, uQ] = uvOn ? lin(uv![0], uv![2], uv![6]) : [0, 0];
    const [vS, vQ] = uvOn ? lin(uv![1], uv![3], uv![7]) : [0, 0];
    const u0 = uvOn ? uv![0] : 0, v0 = uvOn ? uv![1] : 0;
    const d = this.px, depth = this.depth, z = this.z, W = this.w;
    const tc = tmp;
    for (let py = minY; py < maxY; py++) {
      const cy = py + 0.5;
      // пересечение строки с многоугольником
      let xl = Infinity, xr = -Infinity;
      for (let i = 0; i < 4; i++) {
        const [ax, ay] = P[i];
        const [bx, by] = P[(i + 1) & 3];
        if (ay === by) continue;
        const lo = Math.min(ay, by), hi = Math.max(ay, by);
        if (cy < lo || cy >= hi) continue;
        const x = ax + ((cy - ay) * (bx - ax)) / (by - ay);
        if (x < xl) xl = x;
        if (x > xr) xr = x;
      }
      if (xl > xr) continue;
      const x0 = Math.max(minX, Math.ceil(xl - 0.5));
      const x1 = Math.min(maxX, Math.ceil(xr - 0.5));
      if (x0 >= x1) continue;
      const dx0 = x0 + 0.5 - ox, dy = cy - oy;
      let s = dx0 * dsx + dy * dsy, q = dx0 * dqx + dy * dqy;
      for (let px = x0; px < x1; px++, s += dsx, q += dqx) {
        let a: number, r: number, g: number, b: number;
        if (solid) {
          a = c0[0]; r = c0[1]; g = c0[2]; b = c0[3];
        } else {
          a = c0[0] + s * aS + q * aQ;
          r = c0[1] + s * rS + q * rQ;
          g = c0[2] + s * gS + q * gQ;
          b = c0[3] + s * bS + q * bQ;
          if (uvOn) {
            sample(t!, u0 + s * uS + q * uQ, v0 + s * vS + q * vQ, tc);
            a = (a * tc[3]) / 255;
            r = (r * tc[0]) / 255;
            g = (g * tc[1]) / 255;
            b = (b * tc[2]) / 255;
            if (a < 25.5) continue; // discard, как в шейдере
          }
        }
        if (a <= 0) continue;
        const di = py * W + px;
        if (z < depth[di]) continue; // тест глубины GL_LEQUAL
        depth[di] = z;
        const i = di * 4;
        const k = a / 255;
        d[i] = r * k + d[i] * (1 - k);
        d[i + 1] = g * k + d[i + 1] * (1 - k);
        d[i + 2] = b * k + d[i + 2] * (1 - k);
      }
    }
  }
}

const tmp = [0, 0, 0, 0];
const wrap = (i: number, n: number) => ((i % n) + n) % n;

/** выборка с повтором: ближайший тексель или билинейно (blur); результат в out (RGBA) */
export function sample(t: Tex, u: number, v: number, out: number[] = [0, 0, 0, 0]): number[] {
  const px = t.px, tw = t.w, th = t.h;
  if (!t.blur) {
    let x = Math.floor(u * tw), y = Math.floor(v * th);
    if (x < 0 || x >= tw) x = wrap(x, tw);
    if (y < 0 || y >= th) y = wrap(y, th);
    const i = (y * tw + x) * 4;
    out[0] = px[i];
    out[1] = px[i + 1];
    out[2] = px[i + 2];
    out[3] = px[i + 3];
    return out;
  }
  const fx = u * tw - 0.5, fy = v * th - 0.5;
  const x0 = Math.floor(fx), y0 = Math.floor(fy);
  const ax = fx - x0, ay = fy - y0;
  const xa = wrap(x0, tw), xb = wrap(x0 + 1, tw), ya = wrap(y0, th) * tw, yb = wrap(y0 + 1, th) * tw;
  const i00 = (ya + xa) * 4, i10 = (ya + xb) * 4, i01 = (yb + xa) * 4, i11 = (yb + xb) * 4;
  const w00 = (1 - ax) * (1 - ay), w10 = ax * (1 - ay), w01 = (1 - ax) * ay, w11 = ax * ay;
  for (let k = 0; k < 4; k++) out[k] = px[i00 + k] * w00 + px[i10 + k] * w10 + px[i01 + k] * w01 + px[i11 + k] * w11;
  return out;
}
