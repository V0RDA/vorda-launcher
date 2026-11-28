// Текстуры блоков 16×16 в духе Minecraft — рисуются кодом (свои, не из игры).
// Каждая текстура — функция цвета от клетки; светящиеся клетки ('!' в начале цвета) попадают ещё и в карту свечения.
// Для дальних слоёв (8 и 4 тексела на блок) текстура уменьшается усреднением, как мип-уровень.
import { hash, noise2, mix, shade, rgb } from './util';

/** Цвет клетки: '#rrggbb', '!#rrggbb' — светится, null — прозрачно. */
type Px = string | null;
type TexFn = (x: number, y: number, h: (x: number, y: number, k?: number) => number) => Px;

const pick = (v: number, cols: string[]) => cols[Math.min(cols.length - 1, Math.floor(v * cols.length))];

/** Пятнистая поверхность: тона кучками 2×2 и редкие тёмные/светлые точки. */
function speckle(cols: string[], dark?: string, light?: string, pd = 0.06, pl = 0.05, scale = 2.2): TexFn {
  return (x, y, h) => {
    const r = h(x, y, 7);
    if (dark && r < pd) return dark;
    if (light && r > 1 - pl) return light;
    return pick(noise2(x / scale, y / scale, 3) * 0.6 + h(x, y, 1) * 0.4, cols);
  };
}

/** Боковая грань блока с «шапкой» (трава, снег, мицелий, нилий): шапка свисает неровной бахромой. */
function capped(top: string[], under: TexFn, depth = 3, edge?: string): TexFn {
  return (x, y, h) => {
    const d = depth + (h(x, 99) < 0.45 ? 1 : 0) + (h(x, 98) < 0.18 ? 1 : 0) - (h(x, 97) < 0.12 ? 1 : 0);
    if (y < d) return y === d - 1 && edge && h(x, y, 5) < 0.5 ? edge : pick(h(x, y, 2) * 0.7 + (y === 0 ? 0.3 : 0), top);
    return under(x, y, h);
  };
}

function logSide(dark: string, mid: string, light: string): TexFn {
  return (x, y, h) => {
    const c = h(x, 0, 11);
    const base = c < 0.3 ? dark : c < 0.75 ? mid : light;
    if (h(x, y >> 1, 12) < 0.08) return shade(base, 0.8);
    if (x === 0 || x === 15) return shade(dark, 0.85);
    return base;
  };
}

function leaves(cols: string[], holes = 0.1, accent?: string, pa = 0): TexFn {
  return (x, y, h) => {
    if (h(x, y, 21) < holes) return null;
    if (accent && h(x, y, 22) < pa) return accent;
    return pick(noise2(x / 2.4, y / 2.4, 9) * 0.75 + h(x, y, 23) * 0.25, cols);
  };
}

function planks(cols: string[], line: string): TexFn {
  return (x, y, h) => {
    const row = y >> 2;
    const seam = Math.floor(h(row, 0, 31) * 16);
    if (y % 4 === 3) return line;
    if (x === seam) return shade(line, 1.08);
    const base = cols[row % cols.length];
    return h(x, y, 32) < 0.14 ? shade(base, 0.9) : h(x, y, 33) < 0.08 ? shade(base, 1.06) : base;
  };
}

function bricks(face: string[], mortar: string, rowH = 4, w = 8): TexFn {
  return (x, y, h) => {
    const row = Math.floor(y / rowH);
    const off = row % 2 ? w / 2 : 0;
    if (y % rowH === rowH - 1 || (x + off) % w === 0) return mortar;
    const bx = Math.floor((x + off) / w);
    return pick(h(bx, row, 41) * 0.6 + h(x, y, 42) * 0.4, face);
  };
}

function cobble(cols: string[], mortar: string, seed = 5): TexFn {
  const pts: [number, number][] = [];
  for (let i = 0; i < 7; i++) pts.push([hash(i, 1, seed) * 16, hash(i, 2, seed) * 16]);
  return (x, y, h) => {
    let d1 = 1e9;
    let d2 = 1e9;
    let id = 0;
    for (let i = 0; i < pts.length; i++)
      for (const ox of [-16, 0, 16])
        for (const oy of [-16, 0, 16]) {
          const dx = x + 0.5 - pts[i][0] - ox;
          const dy = y + 0.5 - pts[i][1] - oy;
          const d = Math.sqrt(dx * dx + dy * dy);
          if (d < d1) {
            d2 = d1;
            d1 = d;
            id = i;
          } else if (d < d2) d2 = d;
        }
    if (d2 - d1 < 1.05) return mortar;
    const c = cols[id % cols.length];
    return h(x, y, 51) < 0.18 ? shade(c, 1.1) : h(x, y, 52) < 0.12 ? shade(c, 0.88) : c;
  };
}

/** Окно со светом: рама, перекрестье, тёплое (или неоновое) свечение. */
function lit(frame: string, glow: string, glow2: string): TexFn {
  return (x, y) => {
    if (x < 2 || x > 13 || y < 2 || y > 13) return frame;
    if (x === 7 || x === 8 || y === 7 || y === 8) return shade(frame, 0.85);
    const t = (y - 2) / 11;
    return '!' + mix(glow, glow2, t);
  };
}

const DIRT = speckle(['#79553a', '#866043', '#8d6646', '#966c4a'], '#5d4128', '#b9855c', 0.08, 0.05);
const NETHERRACK: TexFn = (x, y, h) => {
  const n = noise2(x / 2.2, y / 1.6, 61);
  if (n < 0.18) return '#4a1f1f';
  return pick(n * 0.7 + h(x, y, 62) * 0.3, ['#5c2827', '#6f3534', '#7a3b39', '#8a4141']);
};
const STONE = speckle(['#6e6e6e', '#767676', '#7d7d7d', '#858585'], '#5f5f5f', '#939393', 0.06, 0.05, 2.8);
const DEEPSLATE: TexFn = (x, y, h) => pick(h(x >> 1, y, 71) * 0.5 + noise2(x / 4, y, 72) * 0.5, ['#3a3a3e', '#434347', '#4d4d51', '#56565a']);

export const TEX: Record<string, TexFn> = {
  dirt: DIRT,
  grass: capped(['#5d9b3a', '#6aab43', '#77b94d', '#82c457'], DIRT, 3, '#4f8a31'),
  grass_dry: capped(['#8aa24a', '#98b055', '#a6bd61'], DIRT, 3, '#7a9140'),
  grass_lush: capped(['#3f8f3a', '#4ea045', '#5cb04f'], DIRT, 4, '#367d31'),
  path: capped(['#a88a52', '#b39660', '#9c7f4a'], DIRT, 2),
  snow_grass: capped(['#e8f2f8', '#f4fbff', '#ffffff', '#dbe7ef'], DIRT, 4, '#c5d6e2'),
  snow_stone: capped(['#e8f2f8', '#f4fbff', '#ffffff'], STONE, 4, '#c5d6e2'),
  mycelium: capped(['#6f6370', '#7d6f7e', '#8b7b8c', '#9a8a9b'], DIRT, 3, '#5d505e'),
  stone: STONE,
  andesite: speckle(['#7c7c7e', '#868688', '#8e8e90'], '#69696b', '#a0a0a2', 0.1, 0.08, 1.6),
  cobble: cobble(['#7a7a7a', '#8a8a8a', '#6a6a6a', '#959595'], '#4a4a4a'),
  mossy: cobble(['#7a7a7a', '#5f7f42', '#6a6a6a', '#6f8f4a'], '#40483a', 9),
  deepslate: DEEPSLATE,
  deepslate_bricks: bricks(['#47474b', '#505054', '#3f3f43'], '#2a2a2e', 4, 8),
  gravel: speckle(['#7f7a78', '#8f8986', '#6d6866', '#9d9896'], '#55504e', '#b0aaa8', 0.12, 0.1, 1.2),
  clay: speckle(['#9aa0ab', '#a1a7b2', '#a8aeb9'], '#8c919b', undefined, 0.05, 0, 3),
  sand: speckle(['#d6c995', '#dbcf9f', '#e1d6a8', '#e6dcb1'], '#c4b47f', '#efe7c4', 0.07, 0.05),
  sandstone: (x, y, h) => (y < 4 ? pick(h(x, y, 81), ['#e3d9ad', '#ddd2a2']) : y % 4 === 0 ? '#c9b985' : pick(h(x, y, 82), ['#d8cc98', '#d2c58f', '#dbcf9f'])),
  snow: speckle(['#eef6fb', '#f4fbff', '#ffffff', '#e6eff5'], '#d5e2ec', undefined, 0.06, 0, 3),
  ice: (x, y, h) => ((x + y * 2) % 11 < 2 && h(x, y, 91) > 0.3 ? '#cfe3ff' : pick(h(x, y, 92) * 0.4 + noise2(x / 4, y / 4, 93) * 0.6, ['#8db4ee', '#9fc3f5', '#a9cbf7'])),
  packed_ice: speckle(['#8fb3ea', '#99bcf0', '#a3c4f2'], '#7ea3dd', '#c4dcfb', 0.05, 0.06, 3),
  log_oak: logSide('#5a4325', '#6b5130', '#7a5d38'),
  log_spruce: logSide('#2e1f10', '#3b2914', '#4a341b'),
  log_dark: logSide('#2c2014', '#3a2a1a', '#46331f'),
  log_jungle: logSide('#4f3e1c', '#5f4b22', '#6f5a2b'),
  log_cherry: logSide('#3a2228', '#4a2c33', '#5a3640'),
  log_mangrove: logSide('#4b2a22', '#5a332a', '#6a3d32'),
  log_birch: (x, y, h) => (h(x >> 1, y >> 1, 101) < 0.16 || (h(x, y, 102) < 0.05) ? '#2f2f2f' : pick(h(x, y, 103), ['#d8d7d2', '#e3e2dd', '#cfcec8'])),
  stem_crimson: logSide('#5a1830', '#6e1f3a', '#842746'),
  stem_warped: logSide('#1f4a4a', '#2a5c5a', '#3a6e6a'),
  stem_mush: (x, y, h) => (x % 5 === 0 ? '#bdb6a6' : pick(h(x, y, 111), ['#cbc5b8', '#d5d0c4', '#c3bdae'])),
  leaves_oak: leaves(['#2f6b1f', '#3a7d27', '#478f30', '#53a039'], 0.12),
  leaves_birch: leaves(['#4f7f2f', '#5f9139', '#6fa344', '#7cb04d'], 0.12),
  leaves_spruce: leaves(['#1f3f2c', '#284d36', '#2f5a3f', '#386648'], 0.1),
  leaves_spruce_snow: (x, y, h) => (y < 4 + (h(x, 0, 120) < 0.5 ? 1 : 0) && h(x, y, 121) > 0.1 ? pick(h(x, y, 122), ['#eef6fb', '#ffffff', '#dbe7ef']) : leaves(['#1f3f2c', '#284d36', '#2f5a3f'], 0.08)(x, y, h)),
  leaves_jungle: leaves(['#2b6e14', '#36801b', '#429323', '#50a52c'], 0.08, '#7a4a1a', 0.012),
  leaves_cherry: leaves(['#e58fb8', '#eea0c6', '#f5b3d3', '#f9c6df'], 0.1, '#ffffff', 0.03),
  leaves_azalea: leaves(['#4e7a2a', '#5c8a32', '#6a9a3a'], 0.1, '#d97ad9', 0.05),
  leaves_mangrove: leaves(['#3d6b24', '#4a7d2c', '#578e34'], 0.1),
  vine_leaves: leaves(['#2a5a18', '#33701d', '#3e8024'], 0.35),
  planks_oak: planks(['#a2824e', '#9c7c48', '#a88754', '#9a7a46'], '#6e5532'),
  planks_spruce: planks(['#72532f', '#6b4e2c', '#785833'], '#4a3520'),
  planks_dark: planks(['#4a3220', '#42301e', '#503724'], '#2a1e12'),
  planks_cherry: planks(['#e2b7ae', '#d9aca3', '#e8c0b8'], '#b5837b'),
  planks_crimson: planks(['#6a3448', '#5e2e40', '#743a50'], '#3e1e2a'),
  stone_bricks: bricks(['#7a7a7a', '#838383', '#717171', '#8b8b8b'], '#505050', 8, 16),
  bricks: bricks(['#96503e', '#a05a46', '#8a4836'], '#c8b8a8', 4, 8),
  nether_bricks: bricks(['#2c1519', '#341a1f', '#2a1418', '#3b1d22'], '#160a0c', 4, 8),
  purpur: (x, y, h) => (x % 8 === 0 || y % 8 === 0 ? '#8c638c' : pick(h(x, y, 131), ['#a77ba7', '#ae84ae', '#9f749f'])),
  netherrack: NETHERRACK,
  crimson_nylium: capped(['#8a1717', '#a11d1d', '#b52424', '#7a1414'], NETHERRACK, 3, '#5c1010'),
  warped_nylium: capped(['#167e7e', '#1d9090', '#24a0a0', '#106a6a'], NETHERRACK, 3, '#0c5555'),
  soul_sand: (x, y, h) => (noise2(x / 3, y / 3, 141) < 0.22 ? '#3a2b22' : pick(h(x, y, 142), ['#513f32', '#5b4738', '#4a392d'])),
  basalt: (x, y, h) => pick(h(x, 0, 151) * 0.6 + h(x, y >> 2, 152) * 0.4, ['#3f3f45', '#4a4a50', '#55565c', '#5f6066']),
  blackstone: speckle(['#2a2328', '#302830', '#252025'], '#1a161a', '#3e353e', 0.1, 0.06),
  glowstone: (x, y, h) => (x % 4 === 0 || y % 4 === 0 ? (h(x, y, 161) < 0.5 ? '#8a6a3a' : '#a07a40') : '!' + pick(h(x >> 2, y >> 2, 162) * 0.5 + h(x, y, 163) * 0.5, ['#f0b04a', '#f8c460', '#ffd78a', '#fff0c0'])),
  shroomlight: (x, y, h) => (h(x, y, 165) < 0.15 ? '#c8642a' : '!' + pick(h(x, y, 166), ['#f09a40', '#ffb35a', '#ffc878'])),
  magma: (x, y, h) => (noise2(x / 2.5, y / 2.5, 171) > 0.62 ? '!' + pick(h(x, y, 172), ['#ff7a1a', '#ffa03a', '#e85a10']) : pick(h(x, y, 173), ['#4a1a10', '#5a2014', '#3a140c'])),
  lava: (x, y, h) => '!' + pick(noise2(x / 3 + y / 6, y / 2.5, 181) * 0.8 + h(x, y, 182) * 0.2, ['#c8400a', '#e0600f', '#f08018', '#ffa22a', '#ffd04a']),
  water: (x, y, h) => pick(noise2(x / 4, y / 2, 191) * 0.7 + h(x, y, 192) * 0.3, ['#2a56c4', '#2f60d0', '#3569da', '#3d74e4']),
  end_stone: (x, y, h) => (h(x, y, 201) < 0.07 ? '#b8bb78' : noise2(x / 3, y / 3, 202) < 0.2 ? '#cfd28f' : pick(h(x, y, 203), ['#dbdea0', '#e3e6aa', '#d5d897'])),
  obsidian: (x, y, h) => (h(x, y, 211) < 0.06 ? '#4a3a70' : pick(noise2(x / 3, y / 3, 212) * 0.7 + h(x, y, 213) * 0.3, ['#0e0a16', '#140f1f', '#1c1530', '#261c40'])),
  crying_obsidian: (x, y, h) => (noise2(x / 2, y / 3, 215) > 0.7 ? '!' + pick(h(x, y, 216), ['#7a2ad0', '#9a4af0', '#b86aff']) : TEX_OBS(x, y, h)),
  amethyst: (x, y, h) => {
    const d = (x + y * 2 + Math.floor(h(x >> 2, y >> 2, 221) * 6)) % 7;
    if (d === 0) return '!' + '#d6c2ff';
    return pick(h(x, y, 222) * 0.5 + noise2(x / 3, y / 3, 223) * 0.5, ['#5e3f9c', '#6f4cb0', '#8463c6', '#9a7ad8']);
  },
  calcite: speckle(['#dcdcd6', '#e3e3de', '#d4d4ce'], '#c2c2bb', undefined, 0.06, 0, 2),
  smooth_basalt: speckle(['#45444a', '#4b4a50', '#403f45'], '#35343a', undefined, 0.05, 0, 3),
  sculk: (x, y, h) => {
    const n = noise2(x / 2.5, y / 2.5, 231);
    if (n > 0.8 && h(x, y, 232) < 0.6) return '!' + pick(h(x, y, 233), ['#29d6e0', '#5ff0f5']);
    return pick(n * 0.7 + h(x, y, 234) * 0.3, ['#071419', '#0a1b22', '#0d2530', '#12303c']);
  },
  sculk_deep: capped(['#0a1b22', '#0d2530', '#12303c'], DEEPSLATE, 4, '!#1fb8c4'),
  mush_red: (x, y, h) => (noise2(x / 2.2, y / 2.2, 241) > 0.72 ? pick(h(x, y, 242), ['#e8e3d9', '#f2eee6']) : pick(h(x, y, 243), ['#b02a28', '#bf3330', '#a32522'])),
  mush_brown: speckle(['#8c6a4b', '#977251', '#a07a57'], '#7a5c40', undefined, 0.08, 0),
  coral_pink: (x, y, h) => (h(x, y, 251) < 0.14 ? '#b0507a' : pick(noise2(x / 2, y / 2, 252), ['#d8649a', '#e676a8', '#f088b6'])),
  coral_yellow: (x, y, h) => (h(x, y, 253) < 0.14 ? '#b09a20' : pick(noise2(x / 2, y / 2, 254), ['#e0c93a', '#ecd44a', '#f5e060'])),
  coral_blue: (x, y, h) => (h(x, y, 255) < 0.14 ? '#2a3fb0' : pick(noise2(x / 2, y / 2, 256), ['#3a56d8', '#4a68e6', '#5a7af0'])),
  coral_red: (x, y, h) => (h(x, y, 257) < 0.14 ? '#8a1820' : pick(noise2(x / 2, y / 2, 258), ['#c02a32', '#d0383e', '#e04a4a'])),
  prismarine: speckle(['#5a9e8e', '#63ab9a', '#6db8a6', '#4f8f80'], '#3d7a6c', '#8ad0be', 0.08, 0.06, 2),
  sea_lantern: (x, y, h) => (x % 5 === 0 || y % 5 === 0 ? '!#a8d8d0' : '!' + pick(h(x, y, 261), ['#d8f0ec', '#e8f8f4', '#c8e8e2'])),
  hay: (x, y, h) => (y % 6 === 0 ? '#8a6a1a' : x % 3 === 0 ? '#b8901e' : pick(h(x, y, 271), ['#c9a227', '#d4ad2e', '#bf9822'])),
  wheat: (x, y, h) => (y < 3 ? null : y < 8 ? (h(x, y, 281) < 0.5 ? '#c8a43a' : '#b8942e') : x % 3 === 0 && h(x, y, 282) > 0.3 ? '#6f8a2a' : null),
  terracotta: speckle(['#9a5a3a', '#a15f3e', '#945638'], '#844c30', undefined, 0.05, 0, 3),
  terracotta_light: speckle(['#c79f86', '#cfa68d', '#bf977e'], '#b08a72', undefined, 0.05, 0, 3),
  terracotta_yellow: speckle(['#b8862a', '#c08c2e', '#ae7f26'], '#9a7020', undefined, 0.05, 0, 3),
  cactus: (x, y, h) => (x < 1 || x > 14 ? null : x === 1 || x === 14 ? '#2f5a1e' : x % 4 === 2 ? '#3f7a28' : h(x, y, 291) < 0.04 ? '#e6e0b0' : pick(h(x, y, 292), ['#4a8c30', '#559a37', '#5ea640'])),
  bamboo_block: logSide('#5f8a2a', '#6f9e32', '#80b03c'),
  moss: speckle(['#4f7a2a', '#5a8a30', '#638f36', '#6c9c3c'], '#3f6622', '#7ab046', 0.08, 0.06),
  concrete_black: speckle(['#0f1014', '#121318', '#15161b'], '#0b0c10', undefined, 0.05, 0, 3),
  concrete_gray: speckle(['#2c2f36', '#31343b', '#363940'], '#25282e', undefined, 0.05, 0, 3),
  concrete_steel: speckle(['#3a3f4a', '#414652', '#474c58'], '#30343e', undefined, 0.05, 0, 3),
  window_warm: lit('#5a4325', '#ffd27a', '#ff9a3a'),
  window_cyan: lit('#1a1c22', '#7af6ff', '#1aa8ff'),
  window_pink: lit('#1a1c22', '#ff8af0', '#c03aff'),
  window_white: lit('#1a1c22', '#fff4d8', '#ffd090'),
  window_off: (x, y) => (x < 2 || x > 13 || y < 2 || y > 13 ? '#1a1c22' : x === 7 || x === 8 || y === 7 || y === 8 ? '#14161b' : y < 6 ? '#262a36' : '#1d2029'),
  nether_wart: leaves(['#6e0e0e', '#7f1212', '#901818', '#a01f1f'], 0.04),
  warped_wart: leaves(['#0f6f6a', '#138078', '#189088', '#1fa096'], 0.04),
  chorus: speckle(['#5f3a5f', '#6a426a', '#553455'], '#452a45', '#7d567d', 0.08, 0.08, 2),
  chorus_flower: (x, y, h) => (x === 0 || x === 15 || y === 0 || y === 15 ? '#7d567d' : pick(h(x, y, 301), ['#c39ac3', '#d0abd0', '#b58bb5'])),
  mush_under: speckle(['#d8cdb8', '#e0d6c2', '#cfc3ad'], '#b8ab94', undefined, 0.1, 0, 1.5),
  quartz: speckle(['#ece6dd', '#f2ede5', '#e6dfd5'], '#d8d0c4', undefined, 0.04, 0, 3),
  red_concrete: speckle(['#9e2a24', '#a82e28', '#94261f'], '#86221c', undefined, 0.04, 0, 3),
  wool_white: speckle(['#e6e6e6', '#eeeeee', '#dcdcdc'], '#cfcfcf', undefined, 0.06, 0, 1.5),
  wool_red: speckle(['#a12722', '#ab2c26', '#962420'], '#861e1a', undefined, 0.06, 0, 1.5),
  glass: (x, y) => (x === 0 || x === 15 || y === 0 || y === 15 ? '#cfe6ef' : (x - y + 16) % 16 === 3 || (x - y + 16) % 16 === 5 ? '#eaf6fa' : null),
};
function TEX_OBS(x: number, y: number, h: (x: number, y: number, k?: number) => number): Px {
  return TEX.obsidian(x, y, h);
}

export interface BlockTex {
  /** Блок n×n */
  img: HTMLCanvasElement;
  /** Только светящиеся клетки (или null) */
  glow: HTMLCanvasElement | null;
  /** Средний цвет — для силуэтов и дальних слоёв */
  avg: string;
}

const cache = new Map<string, BlockTex>();

function canvas(w: number, h: number): HTMLCanvasElement {
  const c = document.createElement('canvas');
  c.width = w;
  c.height = h;
  return c;
}

/** Текстура блока размером n (16, 8 или 4 тексела). Вариант v — сдвиг зерна, чтобы соседние блоки не повторялись. */
export function blockTex(name: string, n = 16, v = 0): BlockTex {
  const key = `${name}:${n}:${v}`;
  const hit = cache.get(key);
  if (hit) return hit;
  const fn = TEX[name] ?? TEX.stone;
  const seed = (v + 1) * 7919 + name.length * 131;
  const h = (x: number, y: number, k = 0) => hash(x, y, seed + k * 977);
  // 16×16 — исходник; меньше — усреднение (как мип-уровень), прозрачность по большинству
  const col = new Float32Array(16 * 16 * 3);
  const alpha = new Uint8Array(256);
  const lit = new Uint8Array(256);
  let sr = 0;
  let sg = 0;
  let sb = 0;
  let cnt = 0;
  for (let y = 0; y < 16; y++)
    for (let x = 0; x < 16; x++) {
      let c = fn(x, y, h);
      const i = y * 16 + x;
      if (!c) continue;
      if (c[0] === '!') {
        lit[i] = 1;
        c = c.slice(1);
      }
      const [r, g, b] = rgb(c);
      col[i * 3] = r;
      col[i * 3 + 1] = g;
      col[i * 3 + 2] = b;
      alpha[i] = 1;
      sr += r;
      sg += g;
      sb += b;
      cnt++;
    }
  const k = 16 / n;
  const img = canvas(n, n);
  const glowC = canvas(n, n);
  const ctx = img.getContext('2d')!;
  const gctx = glowC.getContext('2d')!;
  const id = ctx.createImageData(n, n);
  const gd = gctx.createImageData(n, n);
  let anyGlow = false;
  for (let y = 0; y < n; y++)
    for (let x = 0; x < n; x++) {
      let r = 0;
      let g = 0;
      let b = 0;
      let a = 0;
      let l = 0;
      for (let yy = 0; yy < k; yy++)
        for (let xx = 0; xx < k; xx++) {
          const i = (y * k + yy) * 16 + x * k + xx;
          if (!alpha[i]) continue;
          r += col[i * 3];
          g += col[i * 3 + 1];
          b += col[i * 3 + 2];
          a++;
          l += lit[i];
        }
      const o = (y * n + x) * 4;
      if (a * 2 < k * k) continue;
      id.data[o] = r / a;
      id.data[o + 1] = g / a;
      id.data[o + 2] = b / a;
      id.data[o + 3] = 255;
      if (l * 2 >= a) {
        anyGlow = true;
        gd.data[o] = r / a;
        gd.data[o + 1] = g / a;
        gd.data[o + 2] = b / a;
        gd.data[o + 3] = 255;
      }
    }
  ctx.putImageData(id, 0, 0);
  if (anyGlow) gctx.putImageData(gd, 0, 0);
  const avg = cnt ? '#' + [sr, sg, sb].map((v) => Math.round(v / cnt).toString(16).padStart(2, '0')).join('') : '#000000';
  const t: BlockTex = { img, glow: anyGlow ? glowC : null, avg };
  cache.set(key, t);
  return t;
}

