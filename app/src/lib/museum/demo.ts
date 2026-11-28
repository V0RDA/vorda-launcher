// Демо-постройки и сборка VMUS для мока в браузере и тестов (в Tauri снимки пишет мод, а текстуры даёт ядро).
import { cleanTitle, validState, VMUS, type Build } from './vmus';
import type { BlockLook, Look, Part } from './api';

type Put = (x: number, y: number, z: number, state: string) => void;

function make(sx: number, sy: number, sz: number, title: string, mc: string, draw: (put: Put) => void): Build {
  const palette = ['minecraft:air'];
  const index = new Map<string, number>([['minecraft:air', 0]]);
  const indices = new Uint8Array(sx * sy * sz);
  draw((x, y, z, s) => {
    if (x < 0 || y < 0 || z < 0 || x >= sx || y >= sy || z >= sz) return;
    let i = index.get(s);
    if (i === undefined) {
      i = palette.length;
      palette.push(s);
      index.set(s, i);
    }
    indices[(y * sz + z) * sx + x] = i;
  });
  let blocks = 0;
  for (const v of indices) if (v) blocks++;
  return { sx, sy, sz, title, mc, palette, indices, blocks };
}

export function cottage(): Build {
  return make(11, 9, 11, 'Домик у реки', '1.21.11', (put) => {
    for (let x = 0; x < 11; x++) for (let z = 0; z < 11; z++) put(x, 0, z, z > 8 ? 'minecraft:water[level=0]' : 'minecraft:grass_block[snowy=false]');
    for (let x = 1; x < 10; x++) for (let z = 1; z < 8; z++) put(x, 1, z, 'minecraft:cobblestone');
    for (let y = 2; y < 5; y++)
      for (let x = 1; x < 10; x++)
        for (let z = 1; z < 8; z++) {
          const edge = x === 1 || x === 9 || z === 1 || z === 7;
          if (!edge) continue;
          const corner = (x === 1 || x === 9) && (z === 1 || z === 7);
          put(x, y, z, corner ? 'minecraft:oak_log[axis=y]' : y === 3 && (x === 3 || x === 7 || z === 4) ? 'minecraft:glass_pane[east=true,north=false,south=false,waterlogged=false,west=true]' : 'minecraft:oak_planks');
        }
    put(5, 2, 7, 'minecraft:oak_door[facing=south,half=lower,hinge=left,open=false,powered=false]');
    put(5, 3, 7, 'minecraft:oak_door[facing=south,half=upper,hinge=left,open=false,powered=false]');
    for (let i = 0; i < 5; i++)
      for (let x = 0; x < 11; x++) {
        put(x, 5 + i, 1 + i, 'minecraft:spruce_stairs[facing=south,half=bottom,shape=straight,waterlogged=false]');
        put(x, 5 + i, 7 - i, 'minecraft:spruce_stairs[facing=north,half=bottom,shape=straight,waterlogged=false]');
      }
    for (let x = 0; x < 11; x++) put(x, 8, 4, 'minecraft:spruce_slab[type=bottom,waterlogged=false]');
    for (let z = 2; z < 7; z++) for (let y = 5; y < 5 + Math.min(z - 1, 7 - z); y++) { put(1, y, z, 'minecraft:spruce_planks'); put(9, y, z, 'minecraft:spruce_planks'); }
    put(4, 2, 8, 'minecraft:torch');
    put(6, 2, 8, 'minecraft:torch');
    for (const [x, z] of [[0, 1], [0, 3], [10, 2], [10, 6], [2, 8], [8, 8]]) put(x, 1, z, x % 4 ? 'minecraft:poppy' : 'minecraft:dandelion');
    put(9, 5, 3, 'minecraft:bricks'); put(9, 6, 3, 'minecraft:bricks'); put(9, 7, 3, 'minecraft:bricks'); put(9, 8, 3, 'minecraft:campfire[facing=north,lit=true,signal_fire=false,waterlogged=false]');
  });
}

export function lighthouse(): Build {
  return make(9, 24, 9, 'Маяк', '1.21.1', (put) => {
    for (let x = 0; x < 9; x++) for (let z = 0; z < 9; z++) put(x, 0, z, (x + z) % 3 ? 'minecraft:stone_bricks' : 'minecraft:mossy_stone_bricks');
    for (let y = 1; y < 19; y++)
      for (let x = 2; x < 7; x++)
        for (let z = 2; z < 7; z++) {
          const r = Math.hypot(x - 4, z - 4);
          if (r > 2.4 || r < 1.4) continue;
          put(x, y, z, Math.floor(y / 3) % 2 ? 'minecraft:red_concrete' : 'minecraft:white_concrete');
        }
    for (let x = 1; x < 8; x++) for (let z = 1; z < 8; z++) if (Math.hypot(x - 4, z - 4) < 3.3) put(x, 19, z, 'minecraft:smooth_stone_slab[type=bottom,waterlogged=false]');
    for (let y = 20; y < 22; y++) for (let x = 3; x < 6; x++) for (let z = 3; z < 6; z++) put(x, y, z, x === 4 && z === 4 ? 'minecraft:sea_lantern' : 'minecraft:glass');
    for (let x = 3; x < 6; x++) for (let z = 3; z < 6; z++) put(x, 22, z, 'minecraft:red_concrete');
    put(4, 23, 4, 'minecraft:lightning_rod[facing=up,powered=false,waterlogged=false]');
  });
}

export function pavilion(): Build {
  return make(13, 10, 13, 'Беседка под сакурой', '26.1', (put) => {
    for (let x = 0; x < 13; x++) for (let z = 0; z < 13; z++) put(x, 0, z, Math.hypot(x - 6, z - 6) < 4 ? 'minecraft:polished_andesite' : 'minecraft:grass_block[snowy=false]');
    for (const [x, z] of [[3, 3], [9, 3], [3, 9], [9, 9]]) for (let y = 1; y < 5; y++) put(x, y, z, 'minecraft:cherry_log[axis=y]');
    for (let x = 2; x < 11; x++) for (let z = 2; z < 11; z++) put(x, 5, z, 'minecraft:cherry_planks');
    for (let y = 6; y < 10; y++)
      for (let x = 0; x < 13; x++)
        for (let z = 0; z < 13; z++) {
          const d = Math.hypot(x - 6, (y - 7) * 1.6, z - 6);
          if (d < 6 && (x * 7 + y * 3 + z * 5) % 4) put(x, y, z, 'minecraft:cherry_leaves[distance=1,persistent=true,waterlogged=false]');
        }
    for (const [x, z] of [[5, 6], [7, 6]]) put(x, 1, z, 'minecraft:cherry_stairs[facing=east,half=bottom,shape=straight,waterlogged=false]');
    put(6, 1, 6, 'minecraft:lantern[hanging=false,waterlogged=false]');
    for (let i = 0; i < 6; i++) put(1 + i * 2, 1, 12, 'minecraft:pink_petals[facing=north,flower_amount=4]');
  });
}

export const DEMO = [cottage, lighthouse, pavilion];

/** Сборка VMUS (те же правила, что и разбор). */
export async function encodeVmus(m: Build): Promise<Uint8Array> {
  const count = m.sx * m.sy * m.sz,
    w = m.palette.length <= 256 ? 1 : 2;
  if (!m.palette.every(validState)) throw new Error('bad palette');
  const raw = new Uint8Array(count * w);
  for (let i = 0; i < count; i++) {
    if (w === 1) raw[i] = m.indices[i];
    else {
      raw[i * 2] = m.indices[i] & 0xff;
      raw[i * 2 + 1] = m.indices[i] >> 8;
    }
  }
  const packed = new Uint8Array(await new Response(new Blob([raw]).stream().pipeThrough(new CompressionStream('deflate'))).arrayBuffer());
  const enc = new TextEncoder();
  const t = enc.encode(cleanTitle(m.title));
  const parts: Uint8Array[] = [Uint8Array.of(0x56, 0x4d, 0x55, 0x53, VMUS.version, 0, m.sx, m.sy, m.sz, m.palette.length & 0xff, m.palette.length >> 8, t.length), t, Uint8Array.of(m.mc.length), enc.encode(m.mc)];
  for (const s of m.palette) parts.push(Uint8Array.of(s.length), enc.encode(s));
  parts.push(Uint8Array.of(packed.length & 0xff, (packed.length >> 8) & 0xff, (packed.length >> 16) & 0xff, packed.length >>> 24), packed);
  const size = parts.reduce((n, p) => n + p.length, 0) + 4;
  const out = new Uint8Array(size);
  let at = 0;
  for (const p of parts) {
    out.set(p, at);
    at += p.length;
  }
  let c = 0xffffffff;
  for (let i = 0; i < at; i++) {
    c ^= out[i];
    for (let k = 0; k < 8; k++) c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1;
  }
  c = (c ^ 0xffffffff) >>> 0;
  out.set([c & 0xff, (c >>> 8) & 0xff, (c >>> 16) & 0xff, c >>> 24], at);
  return out;
}

export function toBase64(b: Uint8Array): string {
  let s = '';
  for (let i = 0; i < b.length; i += 0x8000) s += String.fromCharCode(...b.subarray(i, i + 0x8000));
  return btoa(s);
}

/** Нейтральный цвет по названию (как neutral_color в ядре): когда файлов игры нет. */
export function neutralColor(state: string): number {
  const n = state.replace(/\[.*$/, '').replace(/^.*:/, '');
  const dyes: [string, number][] = [
    ['light_blue', 0x3aafd9], ['light_gray', 0x9d9d97], ['white', 0xe9ecec], ['orange', 0xf07613], ['magenta', 0xbd44b3], ['yellow', 0xf8c527],
    ['lime', 0x70b919], ['pink', 0xed8dac], ['gray', 0x3e4447], ['cyan', 0x158991], ['purple', 0x792aac], ['blue', 0x35399d],
    ['brown', 0x724728], ['green', 0x546d1b], ['red', 0xa12722], ['black', 0x141519],
  ];
  const d = dyes.find(([k]) => n.startsWith(k + '_'));
  if (d) return d[1];
  const words: [string, number][] = [
    ['glass', 0xc0e0f0], ['water', 0x3f76e4], ['lava', 0xe0641c], ['cherry_leaves', 0xf0a8c8], ['leaves', 0x4f8a2a], ['grass', 0x6aa84f], ['moss', 0x5a7a2a],
    ['brick', 0x965a48], ['cherry', 0xe2b0a8], ['spruce', 0x6e4e2e], ['plank', 0xa2824e], ['log', 0x6b5130], ['wood', 0x8a6a40], ['door', 0x9c7a4c],
    ['dirt', 0x7a5a3a], ['sand', 0xdccf9a], ['snow', 0xf4f8fb], ['ice', 0xa0c0f0], ['gold', 0xf2d34b], ['iron', 0xd8d8d8], ['diamond', 0x5fd8d0],
    ['quartz', 0xeae5de], ['torch', 0xffc860], ['lantern', 0xffd27a], ['poppy', 0xd83a2a], ['dandelion', 0xf2d34b], ['campfire', 0xff8a3a], ['copper', 0xc06a45], ['lightning_rod', 0xc06a45],
  ];
  const w = words.find(([k]) => n.includes(k));
  if (w) return w[1];
  let h = 0;
  for (const c of n) h = (Math.imul(h, 31) + c.charCodeAt(0)) >>> 0;
  const g = 0x78 + (h % 0x28);
  return (g << 16) | ((g + ((h >>> 8) % 8)) << 8) | (g + ((h >>> 16) % 10));
}

/** Примерная форма без файлов игры: плиты, ковры, факелы, двери, панели, цветы. */
export function roughParts(state: string): Part[] {
  const n = state.replace(/^.*:/, '');
  const box = (x0: number, y0: number, z0: number, x1: number, y1: number, z1: number): Part[] => [{ from: [x0, y0, z0], to: [x1, y1, z1], faces: [] }];
  if (n.includes('_slab')) return n.includes('type=top') ? box(0, 8, 0, 16, 16, 16) : n.includes('type=double') ? [] : box(0, 0, 0, 16, 8, 16);
  if (n.includes('carpet') || n.includes('pink_petals') || n.includes('pressure_plate')) return box(0, 0, 0, 16, 1, 16);
  if (n.startsWith('torch') || n.startsWith('lightning_rod') || n.endsWith('_rod')) return box(7, 0, 7, 9, n.startsWith('torch') ? 10 : 16, 9);
  if (n.includes('lantern') && !n.includes('sea_lantern')) return box(5, 0, 5, 11, 9, 11);
  if (n.includes('_door')) return n.includes('facing=north') || n.includes('facing=south') ? box(0, 0, 13, 16, 16, 16) : box(13, 0, 0, 16, 16, 16);
  if (n.includes('_pane') || n.includes('_bars')) return box(0, 0, 7, 16, 16, 9);
  if (n.includes('fence') || n.includes('_wall')) return box(6, 0, 6, 10, 16, 10);
  if (n.includes('campfire')) return box(0, 0, 0, 16, 7, 16);
  if (/(poppy|dandelion|tulip|orchid|allium|bluet|daisy|cornflower|lily|sapling|fern|short_grass|bush)/.test(n)) return box(5, 0, 5, 11, 10, 11);
  return [];
}

/** Внешний вид без файлов игры (мок и запасной путь): нейтральные цвета и примерные формы. */
export function colorLook(palette: string[]): Look {
  const blocks: BlockLook[] = palette.map((s) => {
    const id = s.replace(/\[.*$/, '');
    const air = id === 'minecraft:air' || id === 'minecraft:cave_air' || id === 'minecraft:void_air';
    return { kind: air ? 'air' : 'color', parts: air ? [] : roughParts(s), tint: 0x91bd59, color: neutralColor(s), translucent: /glass|water|(^|:)ice/.test(id) };
  });
  return { textures: [], blocks, source: '', missing: blocks.filter((b) => b.kind === 'color').length };
}
