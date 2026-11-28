// Изометрические воксельные сценки жанров (владелец 27.11: вместо обложек чужих сборок — свои иллюстрации в стиле
// VORDA, нарисованные кодом, с объёмом и светом, без ИИ-картинок). Кубы → три видимые грани (верх светлее, бока
// темнее); грани, закрытые соседним кубом, не рисуются — сцена в 60–150 кубов даёт 150–350 многоугольников.
// Всё считается один раз на жанр (кэш), на экране — готовые строки `points`.

export type Vox = [x: number, y: number, z: number, color: string];

export interface Face {
  points: string;
  fill: string;
}

const S = 8; // ребро куба в пикселях сцены

const iso = (x: number, y: number, z: number): [number, number] => [(x - y) * S, ((x + y) * S) / 2 - z * S];
const pt = (p: [number, number]) => `${p[0].toFixed(1)},${p[1].toFixed(1)}`;

/** Цвет темнее/светлее: f < 1 — тень, f > 1 — свет. */
export function shade(hex: string, f: number): string {
  const n = parseInt(hex.slice(1), 16);
  const c = (v: number) => Math.max(0, Math.min(255, Math.round(v * f)));
  const r = c((n >> 16) & 255), g = c((n >> 8) & 255), b = c(n & 255);
  return `#${((1 << 24) | (r << 16) | (g << 8) | b).toString(16).slice(1)}`;
}

/** Грани видимых сторон кубов в порядке художника (дальние — раньше). */
export function faces(vox: Vox[]): Face[] {
  const key = (x: number, y: number, z: number) => `${x},${y},${z}`;
  const has = new Set(vox.map(([x, y, z]) => key(x, y, z)));
  const out: Face[] = [];
  for (const [x, y, z, c] of [...vox].sort((a, b) => a[0] + a[1] + a[2] - (b[0] + b[1] + b[2]) || a[2] - b[2])) {
    if (!has.has(key(x, y, z + 1))) out.push({ points: [iso(x, y, z + 1), iso(x + 1, y, z + 1), iso(x + 1, y + 1, z + 1), iso(x, y + 1, z + 1)].map(pt).join(' '), fill: shade(c, 1.12) });
    if (!has.has(key(x, y + 1, z))) out.push({ points: [iso(x, y + 1, z + 1), iso(x + 1, y + 1, z + 1), iso(x + 1, y + 1, z), iso(x, y + 1, z)].map(pt).join(' '), fill: shade(c, 0.78) });
    if (!has.has(key(x + 1, y, z))) out.push({ points: [iso(x + 1, y, z + 1), iso(x + 1, y + 1, z + 1), iso(x + 1, y + 1, z), iso(x + 1, y, z)].map(pt).join(' '), fill: shade(c, 0.6) });
  }
  return out;
}

/** Рамка всех кубов на экране: [minX, minY, width, height]. */
export function bounds(vox: Vox[]): [number, number, number, number] {
  let x0 = Infinity, y0 = Infinity, x1 = -Infinity, y1 = -Infinity;
  for (const [x, y, z] of vox) {
    for (const [dx, dy, dz] of [[0, 0, 0], [1, 0, 0], [0, 1, 0], [1, 1, 0], [0, 0, 1], [1, 0, 1], [0, 1, 1], [1, 1, 1]]) {
      const [sx, sy] = iso(x + dx, y + dy, z + dz);
      x0 = Math.min(x0, sx); y0 = Math.min(y0, sy); x1 = Math.max(x1, sx); y1 = Math.max(y1, sy);
    }
  }
  return [x0, y0, x1 - x0, y1 - y0];
}

/** Точка сцены (центр куба) на экране — для свечения и искр. */
export const at = (x: number, y: number, z: number): [number, number] => iso(x + 0.5, y + 0.5, z + 0.5);

// ---------------------------------------------------------------------------------------------------------------
// Строительные помощники

export function box(out: Vox[], x: number, y: number, z: number, w: number, d: number, h: number, color: string | ((x: number, y: number, z: number) => string | null)) {
  for (let i = 0; i < w; i++)
    for (let j = 0; j < d; j++)
      for (let k = 0; k < h; k++) {
        const c = typeof color === 'string' ? color : color(x + i, y + j, z + k);
        if (c) out.push([x + i, y + j, z + k, c]);
      }
}

/** Остров: верхний слой — «трава», под ним слои земли, сужающиеся книзу (как парящий кусок мира). */
export function island(out: Vox[], x: number, y: number, w: number, d: number, top: string, dirt: string, depth = 2, z = 0) {
  box(out, x, y, z, w, d, 1, top);
  for (let k = 1; k <= depth; k++) {
    const m = k; // сужение
    if (w - 2 * m < 1 || d - 2 * m < 1) break;
    box(out, x + m, y + m, z - k, w - 2 * m, d - 2 * m, 1, dirt);
  }
  box(out, x, y, z - 1, w, d, 1, (i, j) => (i === x || j === y || i === x + w - 1 || j === y + d - 1 ? dirt : null));
}

/** Дерево: ствол и шапка листвы. */
export function tree(out: Vox[], x: number, y: number, z: number, h: number, log: string, leaf: string) {
  box(out, x, y, z, 1, 1, h, log);
  box(out, x - 1, y - 1, z + h - 1, 3, 3, 2, (i, j, k) => (i === x && j === y && k === z + h - 1 ? null : leaf));
  out.push([x, y, z + h + 1, leaf]);
}
