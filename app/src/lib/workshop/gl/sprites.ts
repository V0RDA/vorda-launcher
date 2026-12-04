// Частицы ауры и эффектов вещей в WebGL2-манекене (cosmetics-hd): тот же движок (auraFx.ts emit, как Aura.svelte и
// AuraFx в моде), спрайты — квадратами в буфер рендера: обычные с начала, со сложением — следом; тень под ногами —
// последним спрайтом. Без аллокаций: буфер и вспомогательные массивы готовы заранее.
import { F_ADD, F_FLAT, STRIDE } from '../auraFx';

const CELL = 1 / 8; // атлас 8×8 клеток
const INSET = 0.4 / 128;
// цвет частицы хранится битами float — читаем через общий буфер, без new в кадре
const FBITS = new Float32Array(1), UBITS = new Uint32Array(FBITS.buffer);
/**
 * Записать n частиц emit-буфера b в вершины f/u (по 4 на спрайт). m — мировая матрица пространства ауры
 * (ступни, y вверх, поворот фигуры); bone — номер единичной кости. Возвращает [обычных, со сложением].
 */
export function writeSprites(b: Float32Array, n: number, m: Float32Array, mOff: number, f: Float32Array, u: Uint8Array, bone: number, out: number[]): number[] {
  let normal = 0;
  out[1] = 0;
  for (let pass = 0; pass < 2; pass++) {
    const add = pass === 1;
    for (let i = 0; i < n; i++) {
      const o = i * STRIDE, flags = b[o + 11];
      if (((flags & F_ADD) !== 0) !== add) continue;
      const slot = add ? normal + out[1] : normal;
      if (add) out[1]++;
      else normal++;
      const X = b[o], Y = b[o + 1], Z = b[o + 2];
      // центр в мировых координатах манекена
      const cx = m[mOff] * X + m[mOff + 4] * Y + m[mOff + 8] * Z + m[mOff + 12];
      const cy = m[mOff + 1] * X + m[mOff + 5] * Y + m[mOff + 9] * Z + m[mOff + 13];
      const cz = m[mOff + 2] * X + m[mOff + 6] * Y + m[mOff + 10] * Z + m[mOff + 14];
      const half = b[o + 6] * 0.5, hw = half * b[o + 12], hh = half * b[o + 13], ang = b[o + 10];
      const cs = Math.cos(ang), sn = Math.sin(ang);
      // оси спрайта: к экрану (x вправо, y вниз) или по земле ауры (её x и z)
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
    }
  }
  out[0] = normal;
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
