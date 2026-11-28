// Кинематографичные сцены: мир блоков (строится кодом) + свет, небо, туман и камера.
// id совпадают с 2D-сценами (../scenes.ts): у сцены без 3D-версии остаётся 2D.
import { World, terrain, ridged, fbm2, forest, tree, hash } from './world';
import { M } from './materials';
import { MORE_SCENES } from './scenes2';

type V3 = [number, number, number];
export interface Env {
  /** Солнце (или луна): азимут от +Z по часовой, высота над горизонтом, градусы */
  sunAz: number;
  sunEl: number;
  sunCol: V3;
  sunSize?: number;
  moon?: boolean;
  zenith: V3;
  horizon: V3;
  ground?: V3;
  fog: V3;
  fogDensity: number;
  fogHeight?: number;
  ambUp: V3;
  ambDown: V3;
  stars?: number;
  aurora?: [V3, V3];
  clouds?: number;
  cloudY?: number;
  cloudCol?: V3;
  water?: V3;
  glow?: number;
  rays?: number;
  bloom?: number;
  bloomThreshold?: number;
  exposure?: number;
  tint?: V3;
  vignette?: number;
  saturation?: number;
  contrast?: number;
  shadowTint?: V3;
  /** 0 — нет, 1 — снег, 2 — искры вверх, 3 — светлячки, 4 — дождь */
  weather?: number;
  weatherCol?: V3;
}
export interface Camera {
  pos: V3;
  /** Поворот вокруг вертикали (0 — смотрит на +Z), наклон (минус — вниз), радианы */
  yaw: number;
  pitch: number;
  fov?: number;
  period?: number;
  sway?: V3;
  yawSway?: number;
}
export interface Scene3D {
  id: string;
  camera: Camera;
  env: Env;
  /** Время для статичного кадра */
  time?: number;
  build: () => World;
}

const sm = (a: number, b: number, x: number) => {
  const t = Math.max(0, Math.min(1, (x - a) / (b - a)));
  return t * t * (3 - 2 * t);
};

/* ---------------------------------------------------------------------------------------------- */

function sunsetSea(): World {
  const w = new World(192, 72, 256);
  const SEA = 18;
  terrain(w, {
    seed: 3,
    h: (x, z) => {
      // левый горный массив, правый мыс, утёс под камерой, острова вдали — остальное открытое море
      const left = sm(70, 10, x) * (1 - sm(120, 210, z)) * (24 + 34 * ridged(x / 40, z / 40, 5));
      const capeD = Math.hypot((x - 146) / 30, (z - 92) / 46);
      const cape = sm(1.1, 0.7, capeD) * (22 + 8 * fbm2(x / 14, z / 14, 8));
      const near = sm(30, 6, z) * sm(150, 40, x) * (30 + 10 * fbm2(x / 10, z / 10, 9));
      const isl = sm(0.62, 0.78, fbm2(x / 22, z / 22, 10)) * sm(150, 190, z) * 22;
      const stacks = (1 - sm(0, 5, Math.hypot(x - 104, z - 118))) * 24 + (1 - sm(0, 3.5, Math.hypot(x - 92, z - 150))) * 16;
      return 6 + 3 * fbm2(x / 20, z / 20, 7) + Math.max(left, cape, near, isl) + stacks;
    },
    top: M.grass,
    sub: M.dirt,
    deep: M.stone,
    sea: SEA,
    bed: M.sand,
    topAt: (_x, _z, y, slope) => (y <= SEA + 1 ? M.sand : y > 56 ? M.snow : slope > 1.6 ? M.stone : null),
  });
  forest(w, (x, z) => (hash(x, z, 9) < 0.7 ? 'spruce' : 'oak'), (x, z) => (w.top(x, z) > SEA + 3 && w.top(x, z) < 50 && Math.hypot(x - 62, z - 4) > 34 ? 0.035 : 0), 11, SEA + 2, 2);
  // маяк на кончике мыса, обращённом к морю
  let lx = 140;
  let lz = 120;
  for (let z = 128; z > 70; z--) if (w.top(140, z) > SEA + 8) {
    lz = z - 3;
    break;
  }
  lx = 140;
  const ly = w.top(lx, lz);
  for (let y = 0; y < 16; y++)
    for (let dz = -1; dz <= 1; dz++)
      for (let dx = -1; dx <= 1; dx++) {
        if (Math.abs(dx) === 1 && Math.abs(dz) === 1 && y < 13) continue;
        w.set(lx + dx, ly + y, lz + dz, Math.floor(y / 3) % 2 ? M.red_concrete : M.quartz);
      }
  for (let dz = -2; dz <= 2; dz++) for (let dx = -2; dx <= 2; dx++) w.set(lx + dx, ly + 16, lz + dz, M.planks_dark);
  for (let dz = -1; dz <= 1; dz++) for (let dx = -1; dx <= 1; dx++) w.set(lx + dx, ly + 17, lz + dz, dx === 0 && dz === 0 ? M.sea_lantern : M.glass);
  w.set(lx, ly + 18, lz, M.sea_lantern);
  for (let dz = -1; dz <= 1; dz++) for (let dx = -1; dx <= 1; dx++) w.set(lx + dx, ly + 19, lz + dz, M.red_concrete);
  w.set(lx, ly + 20, lz, M.red_concrete);
  w.light(lx, ly + 18, lz, [6, 5, 3.4]);
  return w;
}

function auroraLake(): World {
  const w = new World(192, 72, 256);
  const SEA = 16;
  terrain(w, {
    seed: 21,
    h: (x, z) => {
      const side = Math.abs(x - 96) / 96;
      const valley = sm(0.18, 0.7, side) + sm(0.6, 1.0, z / 256) * 0.9;
      const mtn = 16 + 38 * ridged(x / 50, z / 50, 22);
      return 12 + 3 * fbm2(x / 16, z / 16, 23) + Math.min(1.2, valley) * mtn;
    },
    top: M.snow_grass,
    sub: M.dirt,
    deep: M.stone,
    sea: SEA,
    bed: M.gravel,
    topAt: (_x, _z, y, slope) => (y <= SEA + 1 ? M.gravel : slope > 1.15 ? M.stone : y > 40 ? M.snow : null),
  });
  forest(w, 'spruce_snow', (x, z) => (w.top(x, z) > SEA + 2 && w.top(x, z) < 44 ? 0.05 : 0), 31, SEA + 1, 2);
  // хижина с огнём в окне на берегу
  const cx = 58;
  const cz = 70;
  let gy = 0;
  for (let z = cz - 3; z <= cz + 3; z++) for (let x = cx - 4; x <= cx + 4; x++) gy = Math.max(gy, w.top(x, z));
  if (gy <= SEA + 1) gy = SEA + 2;
  for (let z = cz - 3; z <= cz + 3; z++)
    for (let x = cx - 4; x <= cx + 4; x++) {
      for (let y = gy - 4; y < gy; y++) w.set(x, y, z, M.cobble);
      for (let y = gy; y < gy + 12; y++) w.set(x, y, z, 0);
    }
  for (let y = gy; y < gy + 4; y++)
    for (let z = cz - 3; z <= cz + 3; z++)
      for (let x = cx - 4; x <= cx + 4; x++) {
        const edge = x === cx - 4 || x === cx + 4 || z === cz - 3 || z === cz + 3;
        if (!edge) continue;
        const corner = (x === cx - 4 || x === cx + 4) && (z === cz - 3 || z === cz + 3);
        const win = !corner && y === gy + 1 && (x === cx || z === cz);
        w.set(x, y, z, corner ? M.log_spruce : win ? M.window_warm : M.planks_spruce);
      }
  for (let r = 0; r < 4; r++) for (let z = cz - 4 + r; z <= cz + 4 - r; z++) for (let x = cx - 5; x <= cx + 5; x++) w.set(x, gy + 4 + r, z, r === 3 ? M.snow : M.planks_dark);
  w.set(cx + 3, gy + 8, cz, M.cobble);
  w.light(cx, gy + 1, cz - 4, [3.2, 1.6, 0.6]);
  w.light(cx + 5, gy + 1, cz, [3.2, 1.6, 0.6]);
  w.light(cx, gy + 1, cz, [2.5, 1.2, 0.5]);
  return w;
}

function netherSea(): World {
  const w = new World(192, 84, 256);
  const SEA = 14;
  terrain(w, {
    seed: 41,
    h: (x, z) => {
      const near = 1 - sm(30, 70, z);
      const isl = sm(0.55, 0.8, fbm2(x / 34, z / 34, 42)) * sm(55, 85, z);
      const left = sm(0.6, 0.95, 1 - x / 192) * 26;
      return 8 + near * (8 + 6 * fbm2(x / 14, z / 14, 43)) + isl * 22 + left * (1 - sm(0.5, 1, z / 256)) * sm(40, 70, z) + 3 * fbm2(x / 8, z / 8, 44);
    },
    top: M.crimson_nylium,
    sub: M.netherrack,
    deep: M.netherrack,
    sea: SEA,
    seaMat: M.lava,
    bed: M.netherrack,
    topAt: (x, z, _y, slope) => (slope > 1.4 ? M.netherrack : hash(x, z, 45) < 0.06 ? M.magma : x > 120 && z < 70 ? M.warped_nylium : null),
  });
  // портал
  const px = 100;
  const pz = 46;
  const py = Math.max(w.top(px, pz), SEA + 3);
  for (let x = -4; x <= 4; x++) for (let z = -3; z <= 3; z++) for (let y = SEA - 2; y < py; y++) if (x * x + z * z < 20) w.set(px + x, y, pz + z, y === py - 1 ? M.crimson_nylium : M.netherrack);
  for (let y = 0; y < 6; y++) for (let x = -2; x <= 2; x++) w.set(px + x, py + y, pz, Math.abs(x) === 2 || y === 0 || y === 5 ? (hash(x, y, 52) < 0.3 ? M.crying_obsidian : M.obsidian) : M.portal);
  w.light(px, py + 2, pz - 1, [2.2, 0.6, 4]);
  // багровый лес на ближнем берегу
  forest(w, (x) => (x > 120 ? 'warped' : 'crimson'), (x, z) => (z < 70 && w.top(x, z) > SEA + 3 && Math.hypot(x - 96, z - 2) > 30 && Math.hypot(x - px, z - pz) > 12 ? 0.05 : 0), 51, SEA + 2, 3);
  // свод пещеры со сталактитами и гроздьями светокамня
  for (let z = 0; z < w.Z; z++)
    for (let x = 0; x < w.X; x++) {
      const c = w.Y - 8 - 8 * fbm2(x / 18, z / 18, 46) - 14 * Math.pow(Math.max(0, fbm2(x / 5, z / 5, 47) - 0.5) * 2, 2);
      for (let y = Math.max(56, Math.floor(c)); y < w.Y; y++) w.set(x, y, z, M.netherrack);
      if (hash(x, z, 48) < 0.012) for (let k = 0; k < 4; k++) for (let dx = -1; dx <= 1; dx++) for (let dz = -1; dz <= 1; dz++) if (hash(x + dx, z + dz, 49 + k) < 0.6) w.set(x + dx, Math.floor(c) - k - 1, z + dz, M.glowstone);
    }
  // базальтовые столбы
  for (let k = 0; k < 14; k++) {
    const x = Math.floor(hash(k, 1, 50) * 180) + 6;
    const z = Math.floor(hash(k, 2, 50) * 180) + 60;
    const r = 1 + Math.floor(hash(k, 3, 50) * 3);
    for (let y = 0; y < w.Y; y++) for (let dz = -r; dz <= r; dz++) for (let dx = -r; dx <= r; dx++) if (dx * dx + dz * dz <= r * r + 1 && (y < 40 + hash(k, 4, 50) * 30 || y > w.Y - 20)) w.set(x + dx, y, z + dz, M.basalt);
  }
  // лавопады из свода
  for (const [fx, fz] of [[40, 150], [132, 190], [96, 230]]) for (let y = SEA; y < w.Y; y++) for (let dx = 0; dx < 2; dx++) w.set(fx + dx, y, fz, M.lava);
  // мост крепости через лаву
  const by = 34;
  for (let x = 0; x < w.X; x++)
    for (let dz = -2; dz <= 2; dz++) {
      w.set(x, by, 120 + dz, M.nether_bricks);
      if (Math.abs(dz) === 2 && x % 2 === 0) w.set(x, by + 1, 120 + dz, M.nether_bricks);
      if (x % 16 === 0) for (let y = 0; y < by; y++) w.set(x, y, 120 + dz, M.nether_bricks);
    }
  return w;
}

export const SCENES3D: Scene3D[] = [
  {
    id: 'sunset-sea',
    camera: { pos: [62, 56, 4], yaw: 0.18, pitch: -0.17, fov: 66, sway: [5, 1, 3] },
    env: {
      sunAz: 14,
      sunEl: 4.2,
      sunCol: [3.0, 1.45, 0.62],
      sunSize: 0.0016,
      zenith: [0.04, 0.05, 0.2],
      horizon: [0.85, 0.36, 0.22],
      ground: [0.3, 0.15, 0.12],
      fog: [0.5, 0.22, 0.14],
      fogDensity: 0.0019,
      fogHeight: 10,
      ambUp: [0.2, 0.18, 0.32],
      ambDown: [0.12, 0.07, 0.05],
      clouds: 0.32,
      cloudY: 150,
      cloudCol: [1.1, 0.62, 0.55],
      water: [0.03, 0.08, 0.16],
      saturation: 1.3,
      rays: 0.55,
      bloom: 0.55,
      bloomThreshold: 1.6,
      exposure: 0.85,
      tint: [1.02, 1, 0.98],
    },
    build: sunsetSea,
  },
  {
    id: 'aurora',
    camera: { pos: [96, 30, 4], yaw: 0, pitch: 0.02, fov: 66, sway: [6, 0.8, 2] },
    time: 30,
    env: {
      sunAz: 200,
      sunEl: 28,
      sunCol: [0.22, 0.28, 0.42],
      moon: true,
      sunSize: 0.0009,
      zenith: [0.004, 0.008, 0.025],
      horizon: [0.02, 0.05, 0.08],
      ground: [0.01, 0.02, 0.03],
      fog: [0.03, 0.06, 0.09],
      fogDensity: 0.006,
      fogHeight: 18,
      ambUp: [0.06, 0.1, 0.15],
      ambDown: [0.02, 0.03, 0.04],
      stars: 1,
      aurora: [[0.15, 1.0, 0.5], [0.55, 0.2, 1.0]],
      water: [0.02, 0.06, 0.1],
      rays: 0,
      bloom: 1.0,
      bloomThreshold: 0.7,
      exposure: 1.6,
      weather: 1,
      weatherCol: [0.85, 0.9, 1],
    },
    build: auroraLake,
  },
  {
    id: 'nether',
    camera: { pos: [96, 44, 2], yaw: 0.05, pitch: -0.14, fov: 68, sway: [6, 1, 3] },
    env: {
      sunAz: 0,
      sunEl: -30,
      sunCol: [0.2, 0.06, 0.02],
      zenith: [0.25, 0.05, 0.02],
      horizon: [0.5, 0.12, 0.04],
      ground: [0.6, 0.2, 0.05],
      fog: [0.24, 0.05, 0.02],
      fogDensity: 0.009,
      fogHeight: 40,
      ambUp: [0.08, 0.035, 0.03],
      ambDown: [0.55, 0.17, 0.04],
      rays: 0,
      bloom: 0.9,
      bloomThreshold: 1.2,
      exposure: 0.95,
      glow: 0.7,
      saturation: 1.12,
      contrast: 0.45,
      weather: 2,
      weatherCol: [1, 0.55, 0.2],
    },
    build: netherSea,
  },
];

SCENES3D.push(...MORE_SCENES);

export const SCENE3D_BY_ID: Record<string, Scene3D> = Object.fromEntries(SCENES3D.map((s) => [s.id, s]));
export { tree };
