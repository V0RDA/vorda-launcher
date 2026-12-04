// Матрицы 4×4 манекена WebGL2 (cosmetics-hd): по столбцам, как CSS matrix3d и vox.ts, без аллокаций в кадре —
// все операции пишут в готовый Float32Array. Оси — как у CSS-манекена (Mannequin.svelte): x вправо, y вниз,
// z к зрителю, единицы — пиксели скина. Повороты — в градусах с теми же знаками, что CSS rotateX/Y/Z, поэтому
// цепочка «translate · rotateZ · rotateY · rotateX» здесь даёт ровно то же, что строка transform в CSS-манекене.

export type M4 = Float32Array;
export const m4 = (): M4 => {
  const m = new Float32Array(16);
  m[0] = m[5] = m[10] = m[15] = 1;
  return m;
};
export function ident(o: M4): M4 {
  o.fill(0);
  o[0] = o[5] = o[10] = o[15] = 1;
  return o;
}
const T = new Float32Array(16);
/** o = a · b (o может совпадать с a или b) */
export function mul(o: M4, a: ArrayLike<number>, b: ArrayLike<number>): M4 {
  for (let c = 0; c < 4; c++)
    for (let r = 0; r < 4; r++) T[c * 4 + r] = a[r] * b[c * 4] + a[4 + r] * b[c * 4 + 1] + a[8 + r] * b[c * 4 + 2] + a[12 + r] * b[c * 4 + 3];
  o.set(T);
  return o;
}
/** o = a[aOff..aOff+16] · b — родитель из общего массива мировых матриц, без subarray (без аллокаций) */
export function mulAt(o: M4, a: ArrayLike<number>, aOff: number, b: ArrayLike<number>): M4 {
  for (let c = 0; c < 4; c++)
    for (let r = 0; r < 4; r++)
      T[c * 4 + r] = a[aOff + r] * b[c * 4] + a[aOff + 4 + r] * b[c * 4 + 1] + a[aOff + 8 + r] * b[c * 4 + 2] + a[aOff + 12 + r] * b[c * 4 + 3];
  o.set(T);
  return o;
}
/** o = a[off..off+16] */
export function take(o: M4, a: ArrayLike<number>, off: number): M4 {
  for (let k = 0; k < 16; k++) o[k] = a[off + k];
  return o;
}
/** o = o · T(x, y, z) */
export function translate(o: M4, x: number, y: number, z: number): M4 {
  o[12] += o[0] * x + o[4] * y + o[8] * z;
  o[13] += o[1] * x + o[5] * y + o[9] * z;
  o[14] += o[2] * x + o[6] * y + o[10] * z;
  o[15] += o[3] * x + o[7] * y + o[11] * z;
  return o;
}
/** o = o · S(x, y, z) */
export function scale(o: M4, x: number, y: number, z: number): M4 {
  for (let i = 0; i < 4; i++) (o[i] *= x), (o[4 + i] *= y), (o[8 + i] *= z);
  return o;
}
const D = Math.PI / 180;
// o = o · R: смешивание двух столбцов (i, j) — CSS rotateX: столбцы y, z; rotateY: z, x; rotateZ: x, y
function rot(o: M4, i: number, j: number, rad: number): M4 {
  if (!rad) return o;
  const c = Math.cos(rad), s = Math.sin(rad);
  for (let k = 0; k < 4; k++) {
    const a = o[i * 4 + k], b = o[j * 4 + k];
    o[i * 4 + k] = a * c + b * s;
    o[j * 4 + k] = b * c - a * s;
  }
  return o;
}
/** o = o · rotateX(deg) как в CSS */
export const rotX = (o: M4, deg: number) => rot(o, 1, 2, deg * D);
/** o = o · rotateY(deg) как в CSS */
export const rotY = (o: M4, deg: number) => rot(o, 2, 0, deg * D);
/** o = o · rotateZ(deg) как в CSS */
export const rotZ = (o: M4, deg: number) => rot(o, 0, 1, deg * D);
/** Радианами (vox.ts worldOf) */
export const rotXr = (o: M4, rad: number) => rot(o, 1, 2, rad);
export const rotYr = (o: M4, rad: number) => rot(o, 2, 0, rad);
export const rotZr = (o: M4, rad: number) => rot(o, 0, 1, rad);

/** o = o · cssOf(p): translate3d(x, −y, z) rotateZ(rz) rotateY(−ry) rotateX(−rx) — как clip.ts cssOf (в пикселях скина) */
export function poseBone(o: M4, r: ArrayLike<number> | undefined, p: ArrayLike<number> | undefined, w = 1): M4 {
  if (p && (p[0] || p[1] || p[2])) translate(o, p[0] * w, -p[1] * w, p[2] * w);
  if (r) {
    rotZ(o, r[2] * w);
    rotY(o, -r[1] * w);
    rotX(o, -r[0] * w);
  }
  return o;
}
/** o = o · rot() гибкого рига: rotateZ(z) rotateY(−y) rotateX(−x) */
export function rotModel(o: M4, x: number, y: number, z: number): M4 {
  rotZ(o, z);
  rotY(o, -y);
  return rotX(o, -x);
}
/** Точка через матрицу (для тестов и рамок) */
export function apply(m: ArrayLike<number>, x: number, y: number, z: number, out: number[] = [0, 0, 0]): number[] {
  out[0] = m[0] * x + m[4] * y + m[8] * z + m[12];
  out[1] = m[1] * x + m[5] * y + m[9] * z + m[13];
  out[2] = m[2] * x + m[6] * y + m[10] * z + m[14];
  return out;
}
/** Перспектива для WebGL: fovy (рад), aspect, near, far */
export function perspective(o: M4, fovy: number, aspect: number, near: number, far: number): M4 {
  const f = 1 / Math.tan(fovy / 2), nf = 1 / (near - far);
  o.fill(0);
  o[0] = f / aspect;
  o[5] = f;
  o[10] = (far + near) * nf;
  o[11] = -1;
  o[14] = 2 * far * near * nf;
  return o;
}
