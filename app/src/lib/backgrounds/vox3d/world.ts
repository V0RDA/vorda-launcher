// Воксельный мир сцены: X×Y×Z блоков (Y — вверх), id материала на клетку. Строится один раз на процессоре.
import { M } from './materials';
import { fbm1, hash, noise2 } from '../util';

export class World {
  readonly X: number;
  readonly Y: number;
  readonly Z: number;
  readonly data: Uint8Array;
  /** Высота поверхности (верхний непустой блок + 1) по колоннам — для расстановки деревьев */
  readonly height: Int16Array;
  /** Точечные источники света: позиция и цвет (для огней, окон, костров) */
  lights: { x: number; y: number; z: number; r: number; g: number; b: number }[] = [];

  constructor(X: number, Y: number, Z: number) {
    this.X = X;
    this.Y = Y;
    this.Z = Z;
    this.data = new Uint8Array(X * Y * Z);
    this.height = new Int16Array(X * Z);
  }
  in(x: number, y: number, z: number) {
    return x >= 0 && y >= 0 && z >= 0 && x < this.X && y < this.Y && z < this.Z;
  }
  get(x: number, y: number, z: number) {
    return this.in(x, y, z) ? this.data[(z * this.Y + y) * this.X + x] : 0;
  }
  set(x: number, y: number, z: number, m: number) {
    if (!this.in(x, y, z)) return;
    this.data[(z * this.Y + y) * this.X + x] = m;
    if (m && y + 1 > this.height[z * this.X + x]) this.height[z * this.X + x] = y + 1;
  }
  /** Поставить, только если клетка пустая (листва не затирает стволы) */
  put(x: number, y: number, z: number, m: number) {
    if (!this.get(x, y, z)) this.set(x, y, z, m);
  }
  top(x: number, z: number) {
    return x >= 0 && z >= 0 && x < this.X && z < this.Z ? this.height[z * this.X + x] : 0;
  }
  box(x0: number, y0: number, z0: number, x1: number, y1: number, z1: number, m: number) {
    for (let z = z0; z <= z1; z++) for (let y = y0; y <= y1; y++) for (let x = x0; x <= x1; x++) this.set(x, y, z, m);
  }
  light(x: number, y: number, z: number, color: [number, number, number]) {
    this.lights.push({ x, y, z, r: color[0], g: color[1], b: color[2] });
  }
}

/* ======================= рельеф ======================= */

export interface TerrainOpts {
  seed: number;
  /** Высота поверхности: функция (x, z) → y (дробная) */
  h: (x: number, z: number) => number;
  /** Материалы по глубине под поверхностью */
  top: number;
  sub: number;
  deep: number;
  subDepth?: number;
  /** Уровень воды (y), ниже поверхности — заливается water/lava */
  sea?: number;
  seaMat?: number;
  /** Дно под водой */
  bed?: number;
  /** Материал поверхности по высоте/склону (снег на вершинах и т. п.) */
  topAt?: (x: number, z: number, y: number, slope: number) => number | null;
}

export function terrain(w: World, o: TerrainOpts) {
  const H = new Float32Array(w.X * w.Z);
  for (let z = 0; z < w.Z; z++) for (let x = 0; x < w.X; x++) H[z * w.X + x] = Math.max(1, Math.min(w.Y - 2, o.h(x, z)));
  for (let z = 0; z < w.Z; z++)
    for (let x = 0; x < w.X; x++) {
      const y0 = Math.floor(H[z * w.X + x]);
      const nb = (dx: number, dz: number) => H[Math.max(0, Math.min(w.Z - 1, z + dz)) * w.X + Math.max(0, Math.min(w.X - 1, x + dx))];
      const slope = Math.max(Math.abs(nb(1, 0) - nb(-1, 0)), Math.abs(nb(0, 1) - nb(0, -1))) / 2;
      const under = o.sea !== undefined && y0 < o.sea;
      for (let y = 0; y <= y0; y++) {
        const d = y0 - y;
        let m = d === 0 ? o.top : d <= (o.subDepth ?? 3) ? o.sub : o.deep;
        if (d === 0 && under) m = o.bed ?? o.sub;
        if (d === 0 && !under && o.topAt) m = o.topAt(x, z, y0, slope) ?? m;
        if (d === 0 && slope > 2.2 && !under && m === o.top) m = o.deep;
        w.set(x, y, z, m);
      }
      if (under) for (let y = y0 + 1; y <= o.sea!; y++) w.set(x, y, z, o.seaMat ?? M.water);
    }
}

/** Удобный рельеф: равнина + горы по маске + шум. */
export function hills(seed: number, base: number, amp: number, scale: number) {
  return (x: number, z: number) => base + amp * (fbm2(x / scale, z / scale, seed) * 2 - 1);
}
export function fbm2(x: number, y: number, s = 0, oct = 5) {
  let v = 0;
  let a = 0.5;
  let n = 0;
  for (let o = 0; o < oct; o++) {
    v += noise2(x, y, s + o * 31) * a;
    n += a;
    x *= 2.01;
    y *= 2.01;
    a *= 0.5;
  }
  return v / n;
}
/** Хребет: острые гребни (1 − |шум|). */
export function ridged(x: number, y: number, s = 0, oct = 5) {
  let v = 0;
  let a = 0.5;
  let n = 0;
  for (let o = 0; o < oct; o++) {
    const r = 1 - Math.abs(noise2(x, y, s + o * 17) * 2 - 1);
    v += r * r * a;
    n += a;
    x *= 2.03;
    y *= 2.03;
    a *= 0.5;
  }
  return v / n;
}
export { fbm1, hash };

/* ======================= деревья ======================= */

function blob(w: World, cx: number, cy: number, cz: number, rx: number, ry: number, rz: number, m: number, seed: number, holes = 0.25) {
  for (let z = -rz; z <= rz; z++)
    for (let y = -ry; y <= ry; y++)
      for (let x = -rx; x <= rx; x++) {
        const e = (x * x) / ((rx + 0.5) ** 2) + (y * y) / ((ry + 0.5) ** 2) + (z * z) / ((rz + 0.5) ** 2);
        if (e > 1) continue;
        if (e > 0.6 && hash(cx + x * 7 + z * 13, cy + y, seed) < holes) continue;
        w.put(cx + x, cy + y, cz + z, m);
      }
}

export type TreeKind = 'oak' | 'birch' | 'spruce' | 'spruce_snow' | 'cherry' | 'jungle' | 'mush_red' | 'crimson' | 'warped' | 'dark_oak' | 'azalea' | 'chorus' | 'bamboo';

export function tree(w: World, kind: TreeKind, x: number, z: number, seed: number) {
  const y = w.top(x, z);
  const R = (k: number) => hash(seed, k, 71);
  const trunk = (h: number, m: number, dx = 0, dz = 0) => {
    for (let i = 0; i < h; i++) w.set(x + dx, y + i, z + dz, m);
  };
  switch (kind) {
    case 'oak':
    case 'birch':
    case 'azalea': {
      const h = 5 + Math.floor(R(1) * 3);
      trunk(h, kind === 'birch' ? M.log_birch : M.log_oak);
      blob(w, x, y + h - 1, z, 2, 2, 2, kind === 'birch' ? M.leaves_birch : kind === 'azalea' ? M.leaves_azalea : M.leaves_oak, seed);
      break;
    }
    case 'dark_oak': {
      const h = 7 + Math.floor(R(1) * 3);
      for (const [dx, dz] of [[0, 0], [1, 0], [0, 1], [1, 1]]) trunk(h, M.log_spruce, dx, dz);
      blob(w, x, y + h, z, 4, 2, 4, M.leaves_oak, seed);
      break;
    }
    case 'spruce':
    case 'spruce_snow': {
      const h = 9 + Math.floor(R(1) * 7);
      trunk(h - 2, M.log_spruce);
      const leaf = kind === 'spruce_snow' ? M.leaves_spruce_snow : M.leaves_spruce;
      for (let i = 2; i <= h + 1; i++) {
        const k = h + 1 - i;
        const r = Math.max(0, Math.min(3, Math.floor(k / 2.2) - (i % 2)));
        for (let dz = -r; dz <= r; dz++)
          for (let dx = -r; dx <= r; dx++) {
            if (Math.abs(dx) + Math.abs(dz) > r + (r > 1 ? 1 : 0)) continue;
            w.put(x + dx, y + i, z + dz, leaf);
          }
      }
      w.put(x, y + h + 1, z, leaf);
      w.put(x, y + h + 2, z, leaf);
      break;
    }
    case 'cherry': {
      const h = 5 + Math.floor(R(1) * 2);
      const dx = R(2) < 0.5 ? -1 : 1;
      for (let i = 0; i < h; i++) w.set(x + (i > h - 3 ? dx : 0), y + i, z, M.log_cherry);
      blob(w, x + dx, y + h, z, 4, 1, 4, M.leaves_cherry, seed, 0.3);
      blob(w, x + dx, y + h + 1, z, 2, 1, 2, M.leaves_cherry, seed + 1, 0.3);
      // свисающие ветви
      for (let k = 0; k < 10; k++) {
        const ox = Math.floor(R(10 + k) * 9) - 4;
        const oz = Math.floor(R(20 + k) * 9) - 4;
        if (ox * ox + oz * oz > 16) continue;
        w.put(x + dx + ox, y + h - 1, z + oz, M.leaves_cherry);
      }
      break;
    }
    case 'jungle': {
      const h = 14 + Math.floor(R(1) * 8);
      for (const [dx, dz] of [[0, 0], [1, 0], [0, 1], [1, 1]]) trunk(h, M.log_jungle, dx, dz);
      blob(w, x, y + h, z, 5, 2, 5, M.leaves_jungle, seed);
      blob(w, x - 3, y + Math.floor(h * 0.6), z + 2, 2, 1, 2, M.leaves_jungle, seed + 2);
      // лианы
      for (let k = 0; k < 14; k++) {
        const ox = Math.floor(R(30 + k) * 11) - 5;
        const oz = Math.floor(R(40 + k) * 11) - 5;
        const len = 2 + Math.floor(R(50 + k) * 7);
        for (let i = 0; i < len; i++) w.put(x + ox, y + h - 2 - i, z + oz, M.leaves_jungle);
      }
      break;
    }
    case 'mush_red': {
      const h = 6 + Math.floor(R(1) * 4);
      trunk(h, M.stem_mush);
      for (let dz = -3; dz <= 3; dz++)
        for (let dx = -3; dx <= 3; dx++) {
          if (Math.abs(dx) === 3 && Math.abs(dz) === 3) continue;
          w.put(x + dx, y + h, z + dz, M.mush_red);
          if (Math.abs(dx) === 3 || Math.abs(dz) === 3) w.put(x + dx, y + h - 1, z + dz, M.mush_red);
          if (Math.abs(dx) <= 1 && Math.abs(dz) <= 1) w.put(x + dx, y + h + 1, z + dz, M.mush_red);
        }
      break;
    }
    case 'crimson':
    case 'warped': {
      const h = 7 + Math.floor(R(1) * 6);
      trunk(h, kind === 'crimson' ? M.stem_crimson : M.log_jungle);
      const wart = kind === 'crimson' ? M.nether_wart : M.warped_wart;
      blob(w, x, y + h, z, 3, 2, 3, wart, seed, 0.15);
      for (let k = 0; k < 5; k++) w.set(x + Math.floor(R(60 + k) * 5) - 2, y + h - 1 + Math.floor(R(70 + k) * 2), z + Math.floor(R(80 + k) * 5) - 2, M.shroomlight);
      for (let k = 0; k < 8; k++) {
        const ox = Math.floor(R(90 + k) * 7) - 3;
        const oz = Math.floor(R(95 + k) * 7) - 3;
        const len = 1 + Math.floor(R(99 + k) * 4);
        for (let i = 0; i < len; i++) w.put(x + ox, y + h - 2 - i, z + oz, wart);
      }
      break;
    }
    case 'chorus': {
      let cx = x;
      let cz = z;
      const h = 5 + Math.floor(R(1) * 6);
      for (let i = 0; i < h; i++) {
        w.set(cx, y + i, cz, M.chorus);
        if (i > 1 && R(10 + i) < 0.3) {
          const d = R(20 + i) < 0.5 ? 1 : -1;
          if (R(30 + i) < 0.5) cx += d;
          else cz += d;
          w.set(cx, y + i, cz, M.chorus);
        }
      }
      w.set(cx, y + h, cz, M.chorus_flower);
      break;
    }
    case 'bamboo': {
      const h = 10 + Math.floor(R(1) * 10);
      trunk(h, M.bamboo);
      for (let i = h - 4; i < h; i++) if (R(40 + i) < 0.6) w.put(x + (R(50 + i) < 0.5 ? 1 : -1), y + i, z, M.leaves_jungle);
      break;
    }
  }
}

/** Рассадить деревья по маске плотности, на суше, с отступом. */
export function forest(w: World, kind: TreeKind | ((x: number, z: number) => TreeKind | null), dens: (x: number, z: number) => number, seed: number, minY = 0, gap = 3) {
  for (let z = 3; z < w.Z - 3; z += 1)
    for (let x = 3; x < w.X - 3; x += 1) {
      if (hash(x, z, seed) > dens(x, z)) continue;
      const y = w.top(x, z);
      if (y <= minY) continue;
      const surf = w.get(x, y - 1, z);
      if (surf === M.water || surf === M.lava || surf === M.ice) continue;
      let ok = true;
      for (let dz = -gap; dz <= gap && ok; dz++) for (let dx = -gap; dx <= gap && ok; dx++) if (w.get(x + dx, y, z + dz)) ok = false;
      if (!ok) continue;
      const k = typeof kind === 'function' ? kind(x, z) : kind;
      if (k) tree(w, k, x, z, seed + x * 31 + z * 17);
    }
}
