// Материалы 3D-мира: id блока → плитки атласа (бок/верх/низ), прозрачность, вода/лава, свечение.
// Текстуры боков — из blocks.ts (свои, кодом); верхние грани дорисовываются здесь.
import { blockTex, TEX } from '../blocks';
import { hash, noise2, rgb } from '../util';

export const F_CUTOUT = 1;
export const F_WATER = 2;
export const F_LAVA = 4;
export const F_GLASS = 8;

export interface MatDef {
  name: string;
  side: string;
  top?: string;
  bottom?: string;
  flags?: number;
  /** Свечение 0…1 (умножает светящиеся клетки текстуры; у лавы — весь блок) */
  glow?: number;
}

/** Порядок = id (0 — воздух). Добавлять только в конец: id хранятся в сценах. */
export const MATS: MatDef[] = [
  { name: 'air', side: 'stone' },
  { name: 'grass', side: 'grass', top: 'top:grass', bottom: 'dirt' },
  { name: 'dirt', side: 'dirt' },
  { name: 'stone', side: 'stone' },
  { name: 'sand', side: 'sand' },
  { name: 'sandstone', side: 'sandstone', top: 'top:sandstone' },
  { name: 'snow_grass', side: 'snow_grass', top: 'snow', bottom: 'dirt' },
  { name: 'snow', side: 'snow' },
  { name: 'ice', side: 'ice', flags: F_GLASS },
  { name: 'water', side: 'water', flags: F_WATER },
  { name: 'lava', side: 'lava', flags: F_LAVA, glow: 1 },
  { name: 'log_oak', side: 'log_oak', top: 'top:log_oak' },
  { name: 'leaves_oak', side: 'leaves_oak', flags: F_CUTOUT },
  { name: 'log_spruce', side: 'log_spruce', top: 'top:log_spruce' },
  { name: 'leaves_spruce', side: 'leaves_spruce', flags: F_CUTOUT },
  { name: 'leaves_cherry', side: 'leaves_cherry', flags: F_CUTOUT },
  { name: 'log_cherry', side: 'log_cherry', top: 'top:log_cherry' },
  { name: 'planks_oak', side: 'planks_oak' },
  { name: 'cobble', side: 'cobble' },
  { name: 'stone_bricks', side: 'stone_bricks' },
  { name: 'window_warm', side: 'window_warm', top: 'planks_oak', glow: 0.9 },
  { name: 'glowstone', side: 'glowstone', glow: 1 },
  { name: 'netherrack', side: 'netherrack' },
  { name: 'crimson_nylium', side: 'crimson_nylium', top: 'top:crimson', bottom: 'netherrack' },
  { name: 'nether_bricks', side: 'nether_bricks' },
  { name: 'basalt', side: 'basalt', top: 'top:basalt' },
  { name: 'obsidian', side: 'obsidian' },
  { name: 'end_stone', side: 'end_stone' },
  { name: 'purpur', side: 'purpur' },
  { name: 'gravel', side: 'gravel' },
  { name: 'leaves_spruce_snow', side: 'leaves_spruce_snow', top: 'snow', flags: F_CUTOUT },
  { name: 'planks_spruce', side: 'planks_spruce' },
  { name: 'mycelium', side: 'mycelium', top: 'top:mycelium', bottom: 'dirt' },
  { name: 'mush_red', side: 'mush_red' },
  { name: 'stem_mush', side: 'stem_mush' },
  { name: 'sea_lantern', side: 'sea_lantern', glow: 1 },
  { name: 'amethyst', side: 'amethyst', glow: 0.8 },
  { name: 'deepslate', side: 'deepslate' },
  { name: 'sculk', side: 'sculk', glow: 1 },
  { name: 'leaves_jungle', side: 'leaves_jungle', flags: F_CUTOUT },
  { name: 'log_jungle', side: 'log_jungle', top: 'top:log_jungle' },
  { name: 'packed_ice', side: 'packed_ice' },
  { name: 'calcite', side: 'calcite' },
  { name: 'quartz', side: 'quartz' },
  { name: 'red_concrete', side: 'red_concrete' },
  { name: 'magma', side: 'magma', glow: 1 },
  { name: 'shroomlight', side: 'shroomlight', glow: 1 },
  { name: 'nether_wart', side: 'nether_wart' },
  { name: 'glass', side: 'glass', flags: F_CUTOUT },
  { name: 'planks_dark', side: 'planks_dark' },
  { name: 'log_birch', side: 'log_birch', top: 'top:log_oak' },
  { name: 'leaves_birch', side: 'leaves_birch', flags: F_CUTOUT },
  { name: 'crying_obsidian', side: 'crying_obsidian', glow: 1 },
  { name: 'stem_crimson', side: 'stem_crimson' },
  { name: 'warped_nylium', side: 'warped_nylium', top: 'top:warped', bottom: 'netherrack' },
  { name: 'warped_wart', side: 'warped_wart' },
  { name: 'mossy', side: 'mossy' },
  { name: 'terracotta', side: 'terracotta' },
  { name: 'terracotta_light', side: 'terracotta_light' },
  { name: 'clay', side: 'clay' },
  { name: 'concrete_black', side: 'concrete_black' },
  { name: 'concrete_gray', side: 'concrete_gray' },
  { name: 'window_cyan', side: 'window_cyan', top: 'concrete_black', glow: 1 },
  { name: 'window_pink', side: 'window_pink', top: 'concrete_black', glow: 1 },
  { name: 'wool_white', side: 'wool_white' },
  { name: 'wool_red', side: 'wool_red' },
  { name: 'portal', side: 'portal', flags: F_GLASS, glow: 1 },
  { name: 'end_rod', side: 'sea_lantern', glow: 1 },
  { name: 'hay', side: 'hay', top: 'top:hay' },
  { name: 'coral_pink', side: 'coral_pink' },
  { name: 'coral_yellow', side: 'coral_yellow' },
  { name: 'coral_blue', side: 'coral_blue' },
  { name: 'prismarine', side: 'prismarine' },
  { name: 'moss', side: 'moss' },
  { name: 'bamboo', side: 'bamboo_block', top: 'top:bamboo' },
  { name: 'leaves_azalea', side: 'leaves_azalea', flags: F_CUTOUT },
  { name: 'chorus', side: 'chorus' },
  { name: 'chorus_flower', side: 'chorus_flower', glow: 0.4 },
  { name: 'blackstone', side: 'blackstone' },
  { name: 'flower_grass', side: 'grass', top: 'top:flowers', bottom: 'dirt' },
  { name: 'wheat', side: 'wheat', top: 'top:wheat', flags: F_CUTOUT },
  { name: 'path', side: 'path', top: 'top:path', bottom: 'dirt' },
  { name: 'farmland', side: 'dirt', top: 'top:farmland' },
  { name: 'cherry_grass', side: 'grass', top: 'top:petals', bottom: 'dirt' },
];

export const M: Record<string, number> = Object.fromEntries(MATS.map((m, i) => [m.name, i]));

type Px = string | null;
const pick = (v: number, cols: string[]) => cols[Math.min(cols.length - 1, Math.floor(v * cols.length))];
/** Верхние грани (то, чего нет у боковых текстур blocks.ts). */
const TOPS: Record<string, (x: number, y: number) => Px> = {
  'top:grass': (x, y) => pick(noise2(x / 2.5, y / 2.5, 5) * 0.65 + hash(x, y, 6) * 0.35, ['#4f8a31', '#5d9b3a', '#6aab43', '#77b94d', '#82c457']),
  'top:sandstone': (x, y) => pick(hash(x, y, 7) * 0.5 + noise2(x / 4, y / 4, 8) * 0.5, ['#d8cc98', '#ddd2a2', '#e3d9ad']),
  'top:crimson': (x, y) => pick(hash(x, y, 9), ['#8a1717', '#a11d1d', '#b52424', '#7a1414']),
  'top:warped': (x, y) => pick(hash(x, y, 10), ['#167e7e', '#1d9090', '#24a0a0', '#106a6a']),
  'top:mycelium': (x, y) => (hash(x, y, 11) < 0.08 ? '#c0b0c8' : pick(hash(x, y, 12), ['#6f6370', '#7d6f7e', '#8b7b8c'])),
  'top:basalt': (x, y) => (Math.max(Math.abs(x - 7.5), Math.abs(y - 7.5)) > 6 ? '#3f3f45' : pick(hash(x, y, 13), ['#4a4a50', '#55565c', '#5f6066'])),
  'top:hay': (x, y) => (Math.max(Math.abs(x - 7.5), Math.abs(y - 7.5)) > 6.5 ? '#8a6a1a' : pick(hash(x, y, 14), ['#c9a227', '#d4ad2e', '#bf9822'])),
  'top:bamboo': (x, y) => (Math.max(Math.abs(x - 7.5), Math.abs(y - 7.5)) > 6 ? '#5f8a2a' : '#c8d890'),
};
function ringTop(bark: string, light: string, dark: string) {
  return (x: number, y: number): Px => {
    const d = Math.max(Math.abs(x - 7.5), Math.abs(y - 7.5));
    if (d > 6.5) return bark;
    return Math.floor(d) % 2 ? dark : light;
  };
}
TOPS['top:flowers'] = (x, y) => {
  const f = hash(x >> 1, y >> 1, 15);
  if (f > 0.9 && (x + y) % 2 === 0) return ['#e8484a', '#fff060', '#6a8af0', '#ffffff', '#f8a0d0', '#ff9a40'][Math.floor(hash(x >> 1, y >> 1, 16) * 6)];
  return TOPS['top:grass'](x, y);
};
TOPS['top:petals'] = (x, y) => (hash(x, y, 17) > 0.78 ? (hash(x, y, 18) > 0.5 ? '#f5b3d3' : '#eea0c6') : TOPS['top:grass'](x, y));
TOPS['top:wheat'] = (x, y) => ((x + (y >> 2)) % 3 === 0 ? '#c8a43a' : (x * 7 + y * 3) % 5 === 0 ? '#e0bc50' : null);
TOPS['top:path'] = (x, y) => pick(hash(x, y, 19) * 0.6 + noise2(x / 3, y / 3, 20) * 0.4, ['#9c7f4a', '#a88a52', '#b39660']);
TOPS['top:farmland'] = (x, y) => (y % 4 === 0 ? '#3a2614' : pick(hash(x, y, 21), ['#5a3d22', '#6a4a2a', '#4f341c']));
TOPS['top:log_oak'] = ringTop('#5a4325', '#b8945a', '#9c7a44');
TOPS['top:log_spruce'] = ringTop('#3b2914', '#7a5a34', '#664a2a');
TOPS['top:log_cherry'] = ringTop('#4a2c33', '#e2b7ae', '#c89a92');
TOPS['top:log_jungle'] = ringTop('#5f4b22', '#b8945a', '#9a7a44');
TEX.portal = (x, y) => '!' + pick(Math.sin((x + y * 0.7) * 0.6 + hash(x >> 2, y >> 2, 2) * 3) * 0.5 + 0.5, ['#4a0aa0', '#6a1ad0', '#9a40f0', '#d890ff']);

/** Атлас: 16 плиток в ряд, у каждой RGBA; альфа 0 — дырка (листва), 200 — светящаяся клетка, 255 — обычная. */
export interface Atlas {
  data: Uint8Array;
  w: number;
  h: number;
  /** Для каждого материала: [бок, верх, низ, флаги] и свечение */
  table: Uint8Array;
}

export function buildAtlas(): Atlas {
  const tiles: string[] = [];
  const idx = (name: string) => {
    let i = tiles.indexOf(name);
    if (i < 0) i = tiles.push(name) - 1;
    return i;
  };
  const table = new Uint8Array(MATS.length * 8);
  MATS.forEach((m, i) => {
    table[i * 8] = idx(m.side);
    table[i * 8 + 1] = idx(m.top ?? m.side);
    table[i * 8 + 2] = idx(m.bottom ?? m.top ?? m.side);
    table[i * 8 + 3] = m.flags ?? 0;
    table[i * 8 + 4] = Math.round((m.glow ?? 0) * 255);
  });
  const cols = 16;
  const rows = Math.ceil(tiles.length / cols);
  const w = cols * 16;
  const h = rows * 16;
  const data = new Uint8Array(w * h * 4);
  tiles.forEach((name, t) => {
    const ox = (t % cols) * 16;
    const oy = Math.floor(t / cols) * 16;
    const put = (x: number, y: number, c: string, a: number) => {
      const [r, g, b] = rgb(c);
      const o = ((oy + y) * w + ox + x) * 4;
      data[o] = r;
      data[o + 1] = g;
      data[o + 2] = b;
      data[o + 3] = a;
    };
    const top = TOPS[name];
    if (top) {
      for (let y = 0; y < 16; y++) for (let x = 0; x < 16; x++) {
        const c = top(x, y);
        if (c) put(x, y, c.replace('!', ''), c[0] === '!' ? 200 : 255);
      }
      return;
    }
    const bt = blockTex(name, 16, 0);
    const id = bt.img.getContext('2d')!.getImageData(0, 0, 16, 16).data;
    const gd = bt.glow ? bt.glow.getContext('2d')!.getImageData(0, 0, 16, 16).data : null;
    for (let p = 0; p < 256; p++) {
      if (!id[p * 4 + 3]) continue;
      const o = ((oy + (p >> 4)) * w + ox + (p & 15)) * 4;
      data[o] = id[p * 4];
      data[o + 1] = id[p * 4 + 1];
      data[o + 2] = id[p * 4 + 2];
      data[o + 3] = gd && gd[p * 4 + 3] ? 200 : 255;
    }
  });
  return { data, w, h, table };
}
