// Ещё 9 кинематографичных сцен главной: луг, вишня, тайга, небесные острова, деревня, привал, крепость, Край, неон.
import { World, terrain, ridged, fbm2, forest, tree, hash } from './world';
import { M } from './materials';
import type { Scene3D } from './scenes';

const sm = (a: number, b: number, x: number) => {
  const t = Math.max(0, Math.min(1, (x - a) / (b - a)));
  return t * t * (3 - 2 * t);
};

/* ============================== помощники построек ============================== */

/** Выровнять площадку: колонны до высоты y (сверху — пусто), поверхность top. */
function flatten(w: World, x0: number, z0: number, x1: number, z1: number, y: number, top = M.grass) {
  for (let z = z0; z <= z1; z++)
    for (let x = x0; x <= x1; x++) {
      for (let yy = 0; yy < y; yy++) if (!w.get(x, yy, z) || yy >= y - 3) w.set(x, yy, z, yy === y - 1 ? top : yy > y - 4 ? M.dirt : M.stone);
      for (let yy = y; yy < w.Y; yy++) if (w.get(x, yy, z)) w.set(x, yy, z, 0);
    }
}

/** Дом: каменный цоколь, доски, брёвна по углам, окна со светом, двускатная крыша, труба. */
function house(w: World, x0: number, z0: number, W: number, D: number, H: number, gy: number, roof = M.planks_dark, light = true) {
  const x1 = x0 + W - 1;
  const z1 = z0 + D - 1;
  flatten(w, x0 - 1, z0 - 1, x1 + 1, z1 + 1, gy);
  for (let y = gy; y < gy + H; y++)
    for (let z = z0; z <= z1; z++)
      for (let x = x0; x <= x1; x++) {
        const edgeX = x === x0 || x === x1;
        const edgeZ = z === z0 || z === z1;
        if (!edgeX && !edgeZ) continue;
        const corner = edgeX && edgeZ;
        const win = !corner && y === gy + 2 && ((edgeZ && (x - x0) % 3 === 1) || (edgeX && (z - z0) % 3 === 1));
        const door = z === z0 && x === x0 + Math.floor(W / 2) && y < gy + 2;
        w.set(x, y, z, y === gy ? M.cobble : corner ? M.log_oak : door ? M.planks_dark : win ? (light ? M.window_warm : M.glass) : M.planks_oak);
      }
  // крыша вдоль X: скаты по Z
  for (let r = 0; z0 - 1 + r <= z1 + 1 - r; r++)
    for (let x = x0 - 1; x <= x1 + 1; x++) {
      w.set(x, gy + H + r, z0 - 1 + r, roof);
      w.set(x, gy + H + r, z1 + 1 - r, roof);
      if (x === x0 || x === x1) for (let z = z0 + r; z <= z1 - r; z++) w.set(x, gy + H + r, z, M.planks_oak);
    }
  for (let y = gy + H; y < gy + H + Math.ceil(D / 2) + 2; y++) w.set(x1 - 1, y, z0 + 1, M.cobble);
  if (light) w.light(x0 + Math.floor(W / 2), gy + 2, z0 - 1, [2.6, 1.3, 0.5]);
}

function lamp(w: World, x: number, z: number, gy: number, glow = M.glowstone, col: [number, number, number] = [2.4, 1.5, 0.6]) {
  for (let y = gy; y < gy + 3; y++) w.set(x, y, z, M.planks_dark);
  w.set(x, gy + 3, z, glow);
  w.light(x, gy + 3, z, col);
}

/** Летающий остров: трава сверху, конус земли и камня вниз. */
function island(w: World, cx: number, cy: number, cz: number, r: number, seed: number, top = M.grass) {
  for (let z = Math.floor(cz - r - 3); z <= cz + r + 3; z++)
    for (let x = Math.floor(cx - r - 3); x <= cx + r + 3; x++) {
      const d = Math.hypot(x - cx, z - cz) / r + (fbm2(x / 6, z / 6, seed) - 0.5) * 0.35;
      if (d > 1) continue;
      const ty = cy + Math.round(2 * fbm2(x / 9, z / 9, seed + 1));
      const depth = Math.max(1, Math.round((1 - d * d) * r * 1.15 + 3 * fbm2(x / 5, z / 5, seed + 2)));
      for (let k = 0; k < depth; k++) w.set(x, ty - k, z, k === 0 ? top : k < 3 ? M.dirt : M.stone);
    }
}

/* ============================== сцены ============================== */

function meadow(): World {
  const w = new World(192, 104, 256);
  const SEA = 18;
  const riverX = (z: number) => 96 + 24 * Math.sin(z / 38) + 9 * Math.sin(z / 17 + 1);
  terrain(w, {
    seed: 61,
    h: (x, z) => {
      const d = Math.abs(x - riverX(z));
      const hills = 25 + 9 * fbm2(x / 42, z / 42, 62) + 3 * fbm2(x / 10, z / 10, 63);
      const mtn = sm(120, 220, z) * (14 + 62 * Math.pow(ridged(x / 36, z / 36, 64), 1.6));
      const bank = sm(3, 16, d);
      return 14 + (hills - 14) * bank + mtn;
    },
    top: M.grass,
    sub: M.dirt,
    deep: M.stone,
    sea: SEA,
    bed: M.sand,
    topAt: (x, z, y, slope) => (y <= SEA + 1 ? M.sand : y > 66 ? M.snow : slope > 1.6 ? M.stone : fbm2(x / 14, z / 14, 65) > 0.56 ? M.flower_grass : null),
  });
  forest(w, (x, z) => (hash(x, z, 66) < 0.5 ? 'birch' : 'oak'), (x, z) => {
    const y = w.top(x, z);
    return y > SEA + 2 && y < 52 && Math.hypot(x - 96, z - 4) > 28 ? 0.01 + 0.06 * Math.max(0, fbm2(x / 30, z / 30, 67) - 0.55) : 0;
  }, 68, SEA + 1, 3);
  return w;
}

function cherry(): World {
  const w = new World(192, 104, 256);
  const SEA = 20;
  terrain(w, {
    seed: 71,
    h: (x, z) => {
      const pond = 1 - sm(10, 26, Math.hypot((x - 104) / 1.4, z - 74));
      const hills = 26 + 10 * fbm2(x / 36, z / 36, 72) + 3 * fbm2(x / 9, z / 9, 73);
      const mtn = sm(130, 220, z) * (14 + 60 * Math.pow(ridged(x / 34, z / 34, 74), 1.6));
      return hills - pond * 12 + mtn;
    },
    top: M.grass,
    sub: M.dirt,
    deep: M.stone,
    sea: SEA,
    bed: M.clay,
    topAt: (x, z, y, slope) => (y <= SEA + 1 ? M.gravel : y > 68 ? M.snow : slope > 1.6 ? M.stone : fbm2(x / 10, z / 10, 75) > 0.5 ? M.cherry_grass : null),
  });
  forest(w, 'cherry', (x, z) => {
    const y = w.top(x, z);
    return y > SEA + 2 && y < 56 && Math.hypot(x - 96, z - 4) > 24 ? 0.03 : 0;
  }, 76, SEA + 1, 4);
  // беседка-фонарь у пруда
  const gy = Math.max(w.top(80, 60), SEA + 2);
  lamp(w, 80, 60, gy, M.sea_lantern, [2.2, 1.8, 1.5]);
  return w;
}

function taiga(): World {
  const w = new World(192, 80, 256);
  const SEA = 18;
  const riverX = (z: number) => 100 + 18 * Math.sin(z / 30);
  terrain(w, {
    seed: 81,
    h: (x, z) => {
      const d = Math.abs(x - riverX(z));
      const base = 26 + 8 * fbm2(x / 34, z / 34, 82);
      const mtn = (sm(0.45, 0.9, Math.abs(x - 96) / 96) * 0.6 + sm(140, 220, z)) * (18 + 40 * ridged(x / 38, z / 38, 83));
      return 15 + (base - 15) * sm(3, 14, d) + mtn;
    },
    top: M.snow_grass,
    sub: M.dirt,
    deep: M.stone,
    sea: SEA,
    seaMat: M.ice,
    bed: M.gravel,
    topAt: (_x, _z, y, slope) => (slope > 1.3 ? M.stone : y > 50 ? M.snow : null),
  });
  forest(w, 'spruce_snow', (x, z) => {
    const y = w.top(x, z);
    return y > SEA + 1 && y < 58 && Math.hypot(x - 96, z - 4) > 22 ? 0.05 : 0;
  }, 84, SEA, 2);
  return w;
}

function skyIslands(): World {
  const w = new World(192, 96, 256);
  const list: [number, number, number, number][] = [
    [96, 60, 62, 15],
    [44, 68, 104, 11],
    [146, 52, 118, 14],
    [98, 74, 168, 19],
    [28, 50, 192, 10],
    [164, 70, 206, 14],
    [76, 42, 228, 11],
    [130, 84, 236, 9],
  ];
  list.forEach(([x, y, z, r], i) => island(w, x, y, z, r, 90 + i * 7));
  // мелкие камни в воздухе
  for (let k = 0; k < 18; k++) {
    const x = 10 + hash(k, 1, 91) * 172;
    const z = 40 + hash(k, 2, 91) * 210;
    const y = 30 + hash(k, 3, 91) * 50;
    island(w, x, y, z, 1.5 + hash(k, 4, 91) * 2.5, 120 + k, M.stone);
  }
  forest(w, (x, z) => (hash(x, z, 92) < 0.35 ? 'birch' : hash(x, z, 93) < 0.5 ? 'cherry' : 'oak'), (x, z) => (w.top(x, z) > 40 && w.get(x, w.top(x, z) - 1, z) === M.grass ? 0.035 : 0), 94, 0, 3);
  // водопады с краёв
  for (const [x, y, z, r] of [list[0], list[2], list[3]]) {
    const fx = Math.round(x + r * 0.95);
    let ty = y;
    for (let k = 0; k < 6 && !w.get(fx - 1, ty, z); k++) ty--;
    for (let yy = ty; yy > ty - 48 && yy > 0; yy--) for (const dz of [0, 1]) w.set(fx, yy, z + dz, M.water);
  }
  return w;
}

function village(): World {
  const w = new World(192, 72, 256);
  const SEA = 17;
  terrain(w, {
    seed: 101,
    h: (x, z) => {
      const lake = 1 - sm(14, 30, Math.hypot((x - 150) / 1.3, z - 120));
      const base = 23 + 4 * fbm2(x / 50, z / 50, 102) + 1.5 * fbm2(x / 12, z / 12, 103);
      const mtn = sm(170, 240, z) * (12 + 34 * ridged(x / 44, z / 44, 104));
      return base - lake * 10 + mtn;
    },
    top: M.grass,
    sub: M.dirt,
    deep: M.stone,
    sea: SEA,
    bed: M.sand,
    topAt: (_x, _z, y, slope) => (y <= SEA + 1 ? M.sand : slope > 1.6 ? M.stone : null),
  });
  const gy = 25;
  // дорога
  for (let z = 30; z < 180; z++) for (let x = 93; x <= 96; x++) {
    const y = gy;
    flatten(w, x, z, x, z, y, hash(x, z, 105) < 0.3 ? M.gravel : M.path);
  }
  const houses: [number, number, number, number, number][] = [
    [80, 52, 7, 6, 4],
    [100, 60, 9, 7, 5],
    [78, 78, 8, 7, 4],
    [102, 92, 7, 6, 4],
    [76, 108, 9, 6, 5],
    [104, 124, 8, 7, 4],
    [82, 140, 7, 6, 4],
  ];
  for (const [x, z, W, D, H] of houses) house(w, x, z, W, D, H, gy, M.planks_dark);
  // поля пшеницы
  for (const [x0, z0] of [[118, 44], [56, 70], [118, 70]]) {
    flatten(w, x0, z0, x0 + 14, z0 + 12, gy);
    for (let z = z0; z <= z0 + 12; z++) for (let x = x0; x <= x0 + 14; x++) {
      if ((x - x0) % 5 === 2) w.set(x, gy - 1, z, M.water);
      else {
        w.set(x, gy - 1, z, M.farmland);
        w.set(x, gy, z, M.wheat);
      }
    }
  }
  for (const [x, z] of [[92, 70], [97, 100], [92, 130]]) lamp(w, x, z, gy);
  // сено
  for (let k = 0; k < 6; k++) w.set(112 + (k % 3), gy + Math.floor(k / 3), 58, M.hay);
  forest(w, 'oak', (x, z) => {
    const y = w.top(x, z);
    const inVillage = x > 50 && x < 136 && z > 40 && z < 150;
    return !inVillage && y > SEA + 2 && y < 50 && Math.hypot(x - 96, z - 6) > 22 ? 0.025 : 0;
  }, 106, SEA + 1, 3);
  return w;
}

function camp(): World {
  const w = new World(192, 72, 256);
  terrain(w, {
    seed: 111,
    h: (x, z) => 20 + 5 * fbm2(x / 30, z / 30, 112) + sm(150, 230, z) * (14 + 38 * ridged(x / 40, z / 40, 113)),
    top: M.grass,
    sub: M.dirt,
    deep: M.stone,
    topAt: (_x, _z, y, slope) => (slope > 1.6 ? M.stone : y > 56 ? M.snow : null),
  });
  const cx = 96;
  const cz = 46;
  const gy = 22;
  flatten(w, cx - 12, cz - 10, cx + 12, cz + 10, gy);
  for (let z = cz - 10; z <= cz + 10; z++) for (let x = cx - 12; x <= cx + 12; x++) if (hash(x, z, 114) < 0.12) w.set(x, gy - 1, z, M.moss);
  // костёр
  for (const [dx, dz] of [[-1, 0], [1, 0], [0, -1], [0, 1]]) w.set(cx + dx, gy, cz + dz, M.log_oak);
  w.set(cx, gy, cz, M.magma);
  w.set(cx, gy + 1, cz, M.shroomlight);
  w.light(cx, gy + 2, cz, [3.4, 1.4, 0.4]);
  // палатка
  const tx = cx - 9;
  const tz = cz + 3;
  for (let r = 0; r < 4; r++) for (let z = tz; z < tz + 6; z++) {
    w.set(tx - 3 + r, gy + r, z, r % 2 ? M.wool_red : M.wool_white);
    w.set(tx + 3 - r, gy + r, z, r % 2 ? M.wool_red : M.wool_white);
  }
  // брёвна-скамейки
  for (let x = cx + 3; x < cx + 7; x++) w.set(x, gy, cz + 4, M.log_spruce);
  for (let z = cz - 6; z < cz - 2; z++) w.set(cx + 4, gy, z, M.log_spruce);
  lamp(w, cx + 8, cz - 6, gy, M.glowstone, [1.8, 1.1, 0.4]);
  forest(w, (x, z) => (hash(x, z, 115) < 0.8 ? 'spruce' : 'oak'), (x, z) => {
    const y = w.top(x, z);
    return y > 18 && y < 54 && Math.hypot(x - cx, z - cz) > 15 && Math.hypot(x - 96, z - 18) > 24 && !(Math.abs(x - 96) < 14 && z > 18 && z < cz) ? 0.055 : 0;
  }, 116, 0, 2);
  return w;
}

function castleNight(): World {
  const w = new World(192, 88, 256);
  const SEA = 16;
  const hx = 96;
  const hz = 128;
  terrain(w, {
    seed: 121,
    h: (x, z) => {
      const lake = 1 - sm(30, 60, Math.hypot((x - 96) / 1.6, z - 60));
      const hill = (1 - sm(10, 40, Math.hypot(x - hx, z - hz))) * 22;
      const base = 22 + 5 * fbm2(x / 30, z / 30, 122);
      const mtn = sm(170, 240, z) * (14 + 40 * ridged(x / 40, z / 40, 123));
      return base - lake * 12 + hill + mtn;
    },
    top: M.grass,
    sub: M.dirt,
    deep: M.stone,
    sea: SEA,
    bed: M.gravel,
    topAt: (_x, _z, y, slope) => (y <= SEA + 1 ? M.gravel : slope > 1.4 ? M.stone : y > 62 ? M.snow : null),
  });
  const gy = Math.round(w.top(hx, hz));
  const x0 = hx - 14;
  const x1 = hx + 14;
  const z0 = hz - 10;
  const z1 = hz + 10;
  flatten(w, x0 - 2, z0 - 2, x1 + 2, z1 + 2, gy, M.cobble);
  // стены с зубцами
  for (let x = x0; x <= x1; x++) for (let z = z0; z <= z1; z++) {
    if (x !== x0 && x !== x1 && z !== z0 && z !== z1) continue;
    for (let y = gy; y < gy + 9; y++) w.set(x, y, z, M.stone_bricks);
    if ((x + z) % 2 === 0) w.set(x, gy + 9, z, M.stone_bricks);
  }
  // ворота
  for (let y = gy; y < gy + 4; y++) for (let x = hx - 1; x <= hx + 1; x++) w.set(x, y, z0, 0);
  // башни по углам и донжон
  const tower = (cx: number, cz: number, r: number, h: number, lit: boolean) => {
    for (let y = gy; y < gy + h; y++)
      for (let dz = -r; dz <= r; dz++)
        for (let dx = -r; dx <= r; dx++) {
          if (Math.abs(dx) !== r && Math.abs(dz) !== r) continue;
          const win = lit && y > gy + 4 && (y - gy) % 5 === 2 && (dx === 0 || dz === 0);
          w.set(cx + dx, y, cz + dz, win ? M.window_warm : M.stone_bricks);
        }
    for (let dz = -r - 1; dz <= r + 1; dz++) for (let dx = -r - 1; dx <= r + 1; dx++) {
      w.set(cx + dx, gy + h, cz + dz, M.stone_bricks);
      if ((Math.abs(dx) === r + 1 || Math.abs(dz) === r + 1) && (dx + dz) % 2 === 0) w.set(cx + dx, gy + h + 1, cz + dz, M.stone_bricks);
    }
    // шатровая крыша
    for (let k = 0; k <= r + 1; k++) for (let dz = -r + k; dz <= r - k; dz++) for (let dx = -r + k; dx <= r - k; dx++) w.set(cx + dx, gy + h + 1 + k, cz + dz, M.planks_dark);
  };
  tower(x0, z0, 2, 14, true);
  tower(x1, z0, 2, 14, true);
  tower(x0, z1, 2, 13, false);
  tower(x1, z1, 2, 13, false);
  tower(hx, hz + 2, 4, 22, true);
  w.light(x0, gy + 7, z0 - 3, [2.6, 1.4, 0.5]);
  w.light(x1, gy + 7, z0 - 3, [2.6, 1.4, 0.5]);
  w.light(hx, gy + 12, hz - 3, [3, 1.6, 0.6]);
  lamp(w, hx - 3, z0 - 3, gy, M.glowstone, [2.4, 1.3, 0.5]);
  lamp(w, hx + 3, z0 - 3, gy, M.glowstone, [2.4, 1.3, 0.5]);
  forest(w, 'spruce', (x, z) => {
    const y = w.top(x, z);
    const inCastle = x > x0 - 6 && x < x1 + 6 && z > z0 - 6 && z < z1 + 6;
    return !inCastle && y > SEA + 2 && y < 60 && Math.hypot(x - 96, z - 6) > 22 ? 0.04 : 0;
  }, 124, SEA + 1, 2);
  return w;
}

function endIslands(): World {
  const w = new World(192, 96, 256);
  island(w, 96, 34, 120, 52, 131, M.end_stone);
  // все слои острова — эндерняк
  for (let i = 0; i < w.data.length; i++) if (w.data[i] === M.dirt || w.data[i] === M.stone) w.data[i] = M.end_stone;
  // кольцо обсидиановых колонн с кристаллами
  for (let k = 0; k < 9; k++) {
    const a = (k / 9) * Math.PI * 2 + 0.3;
    const cx = Math.round(96 + Math.cos(a) * 32);
    const cz = Math.round(126 + Math.sin(a) * 30);
    const r = 2 + (k % 2);
    const h = 26 + Math.round(hash(k, 1, 132) * 22);
    const base = w.top(cx, cz);
    for (let y = base; y < base + h; y++) for (let dz = -r; dz <= r; dz++) for (let dx = -r; dx <= r; dx++) if (dx * dx + dz * dz <= r * r + 1) w.set(cx + dx, y, cz + dz, M.obsidian);
    for (let dz = -1; dz <= 1; dz++) for (let dx = -1; dx <= 1; dx++) w.set(cx + dx, base + h, cz + dz, M.obsidian);
    w.set(cx, base + h + 1, cz, M.end_rod);
    w.set(cx, base + h + 2, cz, M.crying_obsidian);
    w.set(cx, base + h + 3, cz, M.end_rod);
    if (k < 8) w.light(cx, base + h + 2, cz, [3.2, 1.1, 4.4]);
  }
  // город Края на дальнем острове
  island(w, 150, 46, 222, 18, 133, M.end_stone);
  for (let i = 0; i < w.data.length; i++) if (w.data[i] === M.dirt || w.data[i] === M.stone) w.data[i] = M.end_stone;
  let base = w.top(150, 222);
  const tiers = [[6, 7], [5, 6], [4, 7], [3, 6], [2, 8]];
  for (const [r, h] of tiers) {
    for (let y = base; y < base + h; y++) for (let dz = -r; dz <= r; dz++) for (let dx = -r; dx <= r; dx++) {
      if (Math.abs(dx) !== r && Math.abs(dz) !== r && y !== base + h - 1) continue;
      const win = y === base + 2 && (dx === 0 || dz === 0) && (Math.abs(dx) === r || Math.abs(dz) === r);
      w.set(150 + dx, y, 222 + dz, win ? M.end_rod : M.purpur);
    }
    base += h;
  }
  w.light(150, base - 6, 214, [1.6, 1.2, 2.4]);
  // мелкие острова
  for (let k = 0; k < 10; k++) island(w, 20 + hash(k, 1, 134) * 160, 20 + hash(k, 2, 134) * 50, 60 + hash(k, 3, 134) * 190, 3 + hash(k, 4, 134) * 6, 140 + k, M.end_stone);
  for (let i = 0; i < w.data.length; i++) if (w.data[i] === M.dirt || w.data[i] === M.stone) w.data[i] = M.end_stone;
  forest(w, 'chorus', (x, z) => (w.get(x, w.top(x, z) - 1, z) === M.end_stone && Math.hypot(x - 96, z - 126) > 20 ? 0.006 : 0), 135, 0, 4);
  return w;
}

function neonCity(): World {
  const w = new World(192, 104, 256);
  const GY = 6;
  // асфальт и мокрая дорога
  for (let z = 0; z < w.Z; z++) for (let x = 0; x < w.X; x++) {
    for (let y = 0; y < GY; y++) w.set(x, y, z, y === GY - 1 ? M.concrete_gray : M.stone);
  }
  const street = (x: number, z: number) => (x >= 84 && x <= 108) || z % 64 < 12;
  for (let z = 0; z < w.Z; z++) for (let x = 0; x < w.X; x++) if (street(x, z) && fbm2(x / 6, z / 6, 151) > 0.42) w.set(x, GY - 1, z, M.water);
  // кварталы
  for (let bz = 12; bz < w.Z; bz += 64)
    for (const side of [-1, 1]) {
      let z = bz;
      while (z < bz + 50) {
        const D = 10 + Math.floor(hash(z, side, 152) * 12);
        const Wd = 14 + Math.floor(hash(z, side + 3, 152) * 30);
        const H = 20 + Math.floor(Math.pow(hash(z, side + 7, 152), 1.6) * 74) + (bz > 120 ? 10 : 0);
        const x0 = side < 0 ? 82 - Wd : 111;
        const x1 = x0 + Wd;
        const z1 = Math.min(z + D, bz + 50);
        const body = hash(z, side, 153) < 0.5 ? M.concrete_black : M.concrete_gray;
        const neon = [M.window_cyan, M.window_pink, M.window_warm][Math.floor(hash(z, side, 154) * 3)];
        for (let y = GY; y < GY + H; y++)
          for (let zz = z; zz < z1; zz++)
            for (let x = x0; x <= x1; x++) {
              const shell = x === x0 || x === x1 || zz === z || zz === z1 - 1 || y === GY + H - 1;
              if (!shell) continue;
              const facade = (side < 0 && x === x1) || (side > 0 && x === x0) || zz === z;
              const win = facade && y > GY + 1 && y % 3 !== 0 && (x + zz) % 3 !== 0 && y < GY + H - 1;
              const on = hash(x * 3 + zz, y, 155) < 0.42;
              w.set(x, y, zz, win ? (on ? neon : M.glass) : body);
            }
        // неоновая вывеска на фасаде, обращённом к улице
        if (hash(z, side, 156) < 0.7) {
          const sx = side < 0 ? x1 + 1 : x0 - 1;
          const sy = GY + 6 + Math.floor(hash(z, side, 157) * 10);
          const col = hash(z, side, 158) < 0.5 ? M.window_pink : M.window_cyan;
          for (let y = sy; y < sy + 8; y++) w.set(sx, y, z + Math.floor(D / 2), col);
        }
        z = z1 + 2;
      }
    }
  // фонари вдоль улицы, огни в лужах
  const cols: [number, number, number][] = [[2.6, 0.6, 2.4], [0.5, 2.2, 2.8], [2.6, 1.4, 0.6]];
  let n = 0;
  for (let z = 10; z < 200 && n < 14; z += 14) {
    for (const x of [85, 107]) {
      for (let y = GY; y < GY + 5; y++) w.set(x, y, z, M.concrete_black);
      w.set(x, GY + 5, z, M.sea_lantern);
      if (n < 14) w.light(x + (x < 96 ? 1 : -1), GY + 5, z, cols[n % 3]);
      n++;
    }
  }
  return w;
}

/* ============================== свет и камеры ============================== */


export const MORE_SCENES: Scene3D[] = [
  {
    id: 'meadow',
    camera: { pos: [96, 47, 3], yaw: 0.04, pitch: -0.15, fov: 66 },
    env: {
      sunAz: -22,
      sunEl: 9,
      sunCol: [3.0, 2.0, 1.1],
      zenith: [0.1, 0.2, 0.55],
      horizon: [0.95, 0.72, 0.5],
      ground: [0.3, 0.28, 0.22],
      fog: [0.58, 0.46, 0.38],
      fogDensity: 0.0026,
      fogHeight: 20,
      ambUp: [0.3, 0.34, 0.5],
      ambDown: [0.14, 0.13, 0.08],
      clouds: 0.34,
      cloudY: 150,
      cloudCol: [1.15, 0.85, 0.65],
      water: [0.04, 0.12, 0.2],
      rays: 0.6,
      bloom: 0.5,
      bloomThreshold: 1.6,
      exposure: 0.85,
      saturation: 1.15,
      weather: 3,
      weatherCol: [1, 0.9, 0.55],
    },
    build: meadow,
  },
  {
    id: 'cherry',
    camera: { pos: [96, 48, 3], yaw: -0.05, pitch: -0.16, fov: 64 },
    env: {
      sunAz: 16,
      sunEl: 8,
      sunCol: [3.0, 1.8, 1.3],
      zenith: [0.25, 0.38, 0.78],
      horizon: [0.95, 0.72, 0.8],
      ground: [0.3, 0.25, 0.25],
      fog: [0.7, 0.46, 0.52],
      fogDensity: 0.0026,
      fogHeight: 24,
      ambUp: [0.5, 0.44, 0.58],
      ambDown: [0.24, 0.16, 0.18],
      clouds: 0.3,
      cloudY: 150,
      cloudCol: [1.15, 1.0, 1.08],
      water: [0.05, 0.14, 0.22],
      rays: 0.55,
      bloom: 0.6,
      bloomThreshold: 1.5,
      exposure: 0.85,
      saturation: 1.2,
      weather: 1,
      weatherCol: [1, 0.72, 0.86],
    },
    build: cherry,
  },
  {
    id: 'taiga',
    camera: { pos: [96, 46, 2], yaw: 0.02, pitch: -0.14, fov: 66 },
    env: {
      sunAz: 8,
      sunEl: 7,
      sunCol: [3.0, 1.9, 1.1],
      zenith: [0.14, 0.24, 0.5],
      horizon: [0.95, 0.7, 0.55],
      ground: [0.4, 0.42, 0.46],
      fog: [0.6, 0.58, 0.64],
      fogDensity: 0.0042,
      fogHeight: 26,
      ambUp: [0.36, 0.44, 0.66],
      ambDown: [0.24, 0.26, 0.32],
      clouds: 0.4,
      cloudY: 140,
      cloudCol: [1.1, 0.85, 0.75],
      rays: 0.6,
      bloom: 0.5,
      bloomThreshold: 1.6,
      exposure: 0.8,
      saturation: 1.1,
      weather: 1,
      weatherCol: [1, 1, 1],
    },
    build: taiga,
  },
  {
    id: 'sky',
    camera: { pos: [96, 66, 26], yaw: 0.03, pitch: -0.08, fov: 70 },
    env: {
      sunAz: 18,
      sunEl: 11,
      sunCol: [3.0, 2.2, 1.4],
      zenith: [0.05, 0.16, 0.55],
      horizon: [0.85, 0.62, 0.5],
      ground: [0.04, 0.09, 0.24],
      fog: [0.5, 0.46, 0.5],
      fogDensity: 0.0011,
      fogHeight: 10,
      ambUp: [0.45, 0.55, 0.78],
      ambDown: [0.4, 0.42, 0.48],
      clouds: 0.5,
      cloudY: 18,
      cloudCol: [1.15, 1.02, 0.96],
      water: [0.1, 0.3, 0.45],
      rays: 0.6,
      bloom: 0.55,
      bloomThreshold: 1.6,
      exposure: 0.78,
      contrast: 0.45,
      saturation: 1.2,
    },
    build: skyIslands,
  },
  {
    id: 'village',
    camera: { pos: [96, 46, 8], yaw: 0, pitch: -0.2, fov: 64 },
    env: {
      sunAz: -18,
      sunEl: 6,
      sunCol: [3, 1.6, 0.8],
      zenith: [0.12, 0.12, 0.36],
      horizon: [0.98, 0.52, 0.36],
      ground: [0.3, 0.18, 0.14],
      fog: [0.55, 0.32, 0.26],
      fogDensity: 0.0026,
      fogHeight: 26,
      ambUp: [0.3, 0.25, 0.38],
      ambDown: [0.18, 0.11, 0.08],
      clouds: 0.34,
      cloudY: 150,
      cloudCol: [1.1, 0.62, 0.55],
      water: [0.05, 0.1, 0.18],
      rays: 0.55,
      bloom: 0.7,
      bloomThreshold: 1.3,
      exposure: 0.9,
      saturation: 1.25,
    },
    build: village,
  },
  {
    id: 'camp',
    time: 40,
    camera: { pos: [96, 38, 18], yaw: -0.04, pitch: -0.3, fov: 62, sway: [3, 0.6, 2] },
    env: {
      sunAz: 150,
      sunEl: 32,
      sunCol: [0.16, 0.2, 0.32],
      moon: true,
      sunSize: 0.0009,
      zenith: [0.003, 0.006, 0.02],
      horizon: [0.02, 0.035, 0.07],
      ground: [0.01, 0.015, 0.02],
      fog: [0.02, 0.03, 0.05],
      fogDensity: 0.006,
      fogHeight: 22,
      ambUp: [0.05, 0.07, 0.11],
      ambDown: [0.02, 0.02, 0.03],
      stars: 1,
      bloom: 1,
      bloomThreshold: 0.8,
      exposure: 1.25,
      saturation: 1.05,
      weather: 3,
      weatherCol: [0.85, 1, 0.45],
    },
    build: camp,
  },
  {
    id: 'night',
    time: 30,
    camera: { pos: [96, 30, 2], yaw: 0, pitch: 0.03, fov: 62 },
    env: {
      sunAz: 6,
      sunEl: 20,
      sunCol: [0.3, 0.36, 0.55],
      moon: true,
      sunSize: 0.0018,
      zenith: [0.004, 0.008, 0.03],
      horizon: [0.03, 0.05, 0.1],
      ground: [0.01, 0.015, 0.025],
      fog: [0.03, 0.045, 0.08],
      fogDensity: 0.005,
      fogHeight: 20,
      ambUp: [0.06, 0.08, 0.14],
      ambDown: [0.02, 0.025, 0.04],
      stars: 1,
      clouds: 0.22,
      cloudY: 150,
      cloudCol: [0.12, 0.14, 0.22],
      water: [0.02, 0.05, 0.1],
      rays: 0.35,
      bloom: 0.9,
      bloomThreshold: 0.8,
      exposure: 1.45,
    },
    build: castleNight,
  },
  {
    id: 'end',
    time: 25,
    camera: { pos: [96, 52, 40], yaw: 0, pitch: -0.12, fov: 66 },
    env: {
      sunAz: 0,
      sunEl: -40,
      sunCol: [0.18, 0.1, 0.3],
      zenith: [0.015, 0.004, 0.035],
      horizon: [0.07, 0.025, 0.11],
      ground: [0.0, 0.0, 0.01],
      fog: [0.05, 0.02, 0.09],
      fogDensity: 0.004,
      fogHeight: 30,
      ambUp: [0.2, 0.14, 0.3],
      ambDown: [0.06, 0.04, 0.1],
      stars: 0.8,
      aurora: [[0.55, 0.18, 0.95], [0.2, 0.45, 1.0]],
      bloom: 1,
      bloomThreshold: 0.8,
      exposure: 1.3,
      weather: 3,
      weatherCol: [0.8, 0.5, 1],
    },
    build: endIslands,
  },
  {
    id: 'neon',
    time: 15,
    camera: { pos: [96, 16, 2], yaw: 0, pitch: 0.06, fov: 64, sway: [2, 0.4, 3] },
    env: {
      sunAz: 0,
      sunEl: -30,
      sunCol: [0.05, 0.03, 0.08],
      zenith: [0.01, 0.005, 0.03],
      horizon: [0.14, 0.04, 0.18],
      ground: [0.02, 0.01, 0.03],
      fog: [0.09, 0.03, 0.12],
      fogDensity: 0.009,
      fogHeight: 60,
      ambUp: [0.06, 0.04, 0.1],
      ambDown: [0.04, 0.03, 0.06],
      water: [0.03, 0.02, 0.06],
      bloom: 1.2,
      bloomThreshold: 0.75,
      exposure: 1.3,
      saturation: 1.2,
      weather: 4,
      weatherCol: [0.6, 0.7, 1],
    },
    build: neonCity,
  },
];
export { tree };
