// Частицы WebGL2-манекена (cosmetics-hd): аура и эффекты вещей (auraFx.ts emit — как Aura.svelte и AuraFx в моде),
// частицы предмета танца и след взмаха (как PropFx.svelte). Всё — квадратами в один буфер рендера по слотам:
// [обычные][со сложением][след][…][тень]. Без аллокаций: буферы и вспомогательные массивы готовы заранее.
import { F_ADD, F_FLAT, STRIDE } from '../auraFx';

const CELL = 1 / 8; // атлас 8×8 клеток
const INSET = 0.4 / 128;
// цвет частицы хранится битами float — читаем через общий буфер, без new в кадре
const FBITS = new Float32Array(1), UBITS = new Uint32Array(FBITS.buffer);

/**
 * Записать частицы emit-буфера b (n штук) одного прохода (add — только со сложением, иначе — только обычные) с
 * позиции slot; m — мировая матрица пространства частиц (mOff — её смещение). Возвращает следующий свободный слот.
 */
export function writePass(b: Float32Array, n: number, m: ArrayLike<number>, mOff: number, f: Float32Array, u: Uint8Array, bone: number, add: boolean, slot: number): number {
  for (let i = 0; i < n; i++) {
    const o = i * STRIDE, flags = b[o + 11];
    if (((flags & F_ADD) !== 0) !== add) continue;
    const X = b[o], Y = b[o + 1], Z = b[o + 2];
    const cx = m[mOff] * X + m[mOff + 4] * Y + m[mOff + 8] * Z + m[mOff + 12];
    const cy = m[mOff + 1] * X + m[mOff + 5] * Y + m[mOff + 9] * Z + m[mOff + 13];
    const cz = m[mOff + 2] * X + m[mOff + 6] * Y + m[mOff + 10] * Z + m[mOff + 14];
    const half = b[o + 6] * 0.5, hw = half * b[o + 12], hh = half * b[o + 13], ang = b[o + 10];
    const cs = Math.cos(ang), sn = Math.sin(ang);
    // оси спрайта: к экрану (x вправо, y вниз) или по земле (оси x и z пространства частиц)
    let ax: number, ay: number, az: number, bx: number, by: number, bz: number;
    if (flags & F_FLAT) {
      const gx = m[mOff], gy = m[mOff + 1], gz = m[mOff + 2], kx = m[mOff + 8], ky = m[mOff + 9], kz = m[mOff + 10];
      ax = gx * cs + kx * sn; ay = gy * cs + ky * sn; az = gz * cs + kz * sn;
      bx = kx * cs - gx * sn; by = ky * cs - gy * sn; bz = kz * cs - gz * sn;
    } else {
      ax = cs; ay = sn; az = 0;
      bx = -sn; by = cs; bz = 0;
    }
    const cell = b[o + 9], u0 = (cell % 8) * CELL + INSET, v0 = Math.floor(cell / 8) * CELL + INSET, u1 = u0 + CELL - 2 * INSET, v1 = v0 + CELL - 2 * INSET;
    FBITS[0] = b[o + 8];
    const rgb = UBITS[0] & 0xffffff;
    const a = Math.max(0, Math.min(255, Math.round(b[o + 7] * 255)));
    for (let k = 0; k < 4; k++) {
      const sx = k === 1 || k === 2 ? 1 : -1, sy = k >= 2 ? 1 : -1;
      const v = (slot * 4 + k) * 10;
      f[v] = cx + ax * sx * hw + bx * sy * hh;
      f[v + 1] = cy + ay * sx * hw + by * sy * hh;
      f[v + 2] = cz + az * sx * hw + bz * sy * hh;
      f[v + 3] = 0; f[v + 4] = 0; f[v + 5] = 1;
      f[v + 6] = sx < 0 ? u0 : u1;
      f[v + 7] = sy < 0 ? v0 : v1;
      const c = (v + 8) * 4;
      u[c] = (rgb >> 16) & 255; u[c + 1] = (rgb >> 8) & 255; u[c + 2] = rgb & 255; u[c + 3] = a;
      f[v + 9] = bone;
    }
    slot++;
  }
  return slot;
}
/** Обе группы одного буфера (для тестов и простых случаев): out = [обычных, со сложением] */
export function writeSprites(b: Float32Array, n: number, m: ArrayLike<number>, mOff: number, f: Float32Array, u: Uint8Array, bone: number, out: number[]): number[] {
  const a = writePass(b, n, m, mOff, f, u, bone, false, 0);
  out[0] = a;
  out[1] = writePass(b, n, m, mOff, f, u, bone, true, a) - a;
  return out;
}
/** Тень под ногами: эллипс на земле (y = 32), не вращается с фигурой — как .mq-shadow */
export function writeShadow(f: Float32Array, u: Uint8Array, slot: number, bone: number) {
  const pts = [[-7, -2.4], [7, -2.4], [7, 2.4], [-7, 2.4]], uv = [[0, 0], [1, 0], [1, 1], [0, 1]];
  for (let k = 0; k < 4; k++) {
    const v = (slot * 4 + k) * 10;
    f[v] = pts[k][0]; f[v + 1] = 32.05; f[v + 2] = pts[k][1];
    f[v + 3] = 0; f[v + 4] = -1; f[v + 5] = 0;
    f[v + 6] = uv[k][0]; f[v + 7] = uv[k][1];
    const c = (v + 8) * 4;
    u[c] = u[c + 1] = u[c + 2] = u[c + 3] = 255;
    f[v + 9] = bone;
  }
}

/* ---------- предмет танца: след взмаха и частицы (PropFx.svelte) ---------- */
/** Длина истории следа — точек на одну руку */
export const TRAIL_N = 14;
/**
 * След одного предмета: кольцо из TRAIL_N пар точек (рукоять a, остриё b) в мировых координатах и их возраст.
 * Лента между соседними парами — квадратами со сложением, ярче у свежего конца (как градиент в PropFx).
 */
export class Trail {
  pts = new Float32Array(TRAIL_N * 6);
  age = new Float32Array(TRAIL_N);
  head = 0;
  n = 0;
  push(a: number[], b: number[]) {
    const i = this.head, o = i * 6;
    this.pts[o] = a[0]; this.pts[o + 1] = a[1]; this.pts[o + 2] = a[2];
    this.pts[o + 3] = b[0]; this.pts[o + 4] = b[1]; this.pts[o + 5] = b[2];
    this.age[i] = 0;
    this.head = (i + 1) % TRAIL_N;
    this.n = Math.min(TRAIL_N, this.n + 1);
  }
  tick(dt: number) {
    for (let i = 0; i < TRAIL_N; i++) this.age[i] += dt;
  }
  clear() {
    this.n = 0;
  }
  /** Квады ленты в f/u с позиции slot; life — сколько секунд живёт точка; rgb — цвет. Возвращает следующий слот */
  write(f: Float32Array, u: Uint8Array, bone: number, slot: number, life: number, rgb: number, alpha: number): number {
    for (let k = 1; k < this.n; k++) {
      const i0 = (this.head - k + TRAIL_N) % TRAIL_N, i1 = (this.head - k - 1 + TRAIL_N) % TRAIL_N;
      if (k + 1 > this.n || this.age[i1] > life) break;
      const a0 = Math.max(0, 1 - this.age[i0] / life), a1 = Math.max(0, 1 - this.age[i1] / life);
      const P = this.pts;
      for (let c = 0; c < 4; c++) {
        const v = (slot * 4 + c) * 10, p = c === 0 ? i0 * 6 : c === 1 ? i0 * 6 + 3 : c === 2 ? i1 * 6 + 3 : i1 * 6;
        f[v] = P[p]; f[v + 1] = P[p + 1]; f[v + 2] = P[p + 2];
        f[v + 3] = 0; f[v + 4] = 0; f[v + 5] = 1; f[v + 6] = 0; f[v + 7] = 0;
        const q = (v + 8) * 4;
        // к рукояти след гаснет (как градиент a → b в PropFx)
        const edge = c === 1 || c === 2 ? 1 : 0.15;
        u[q] = (rgb >> 16) & 255; u[q + 1] = (rgb >> 8) & 255; u[q + 2] = rgb & 255; u[q + 3] = Math.round(255 * alpha * (c < 2 ? a0 : a1) * edge);
        f[v + 9] = bone;
      }
      slot++;
    }
    return slot;
  }
}
