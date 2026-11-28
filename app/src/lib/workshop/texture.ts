// Текстуры, которые лаунчер рисует сам: скины-«пресеты» (64×64) и плащи (64×32) по модели и палитре вещи.
// Нарисованный скин уходит и в мод (modLook → customSkin), поэтому в игре он тот же, что в Мастерской.
import { palette } from './palettes';

type Rect = [x: number, y: number, w: number, h: number, color: string];

/** Цвета пресет-скина: кожа, волосы, верх, низ, обувь, акцент, глаза. */
const SKINS: Record<string, [string, string, string, string, string, string, string]> = {
  knight: ['#e0b08a', '#5a3a22', '#b8c0cc', '#7a828f', '#3b3f47', '#ffcb45', '#2a4a8a'],
  ninja: ['#e0b08a', '#1a1a1f', '#26262e', '#1a1a1f', '#111114', '#e5484d', '#1a1a1f'],
  pirate: ['#d9a07a', '#2a1a12', '#e9e4d8', '#3a2a1f', '#2a1a12', '#c8332f', '#3a2a1f'],
  mage: ['#e8b896', '#c8452b', '#c8332f', '#5c1a0c', '#2a1610', '#ffcb45', '#ff7a2e'],
  miner: ['#d9a07a', '#3a2a1f', '#6b8fbf', '#3a3f4f', '#2a2018', '#ffd23f', '#2a3a5a'],
  farmer: ['#f0c39e', '#e8b84a', '#e5484d', '#3f6fbf', '#6b4430', '#f2d27a', '#3f8a3a'],
  archer: ['#f0c39e', '#8a4a22', '#3f8a3a', '#5c4630', '#3a2a1f', '#c9a24a', '#2a6a2a'],
  chef: ['#f0c39e', '#3a2a1f', '#f4f4f6', '#2a2a30', '#1a1a1f', '#e5484d', '#3a2a1f'],
  astronaut: ['#f0c39e', '#3a2a1f', '#f4f4f6', '#d7dde8', '#9aa3b5', '#ff8a1f', '#2a4a8a'],
  detective: ['#e8b896', '#3a2a1f', '#8a6a3a', '#3a3a42', '#1a1a1f', '#c9a24a', '#3a2a1f'],
  samurai: ['#e8b896', '#1a1a1f', '#8e2448', '#26262e', '#1a1a1f', '#ffcb45', '#1a1a1f'],
  viking: ['#f0c39e', '#e8a03a', '#7a5234', '#5a5f6a', '#3a2a1f', '#c7ccd4', '#3f8cff'],
  elf: ['#f4d2b0', '#f2e6a0', '#3ddc84', '#16935a', '#6b4430', '#ffcb45', '#3ddc84'],
  vampire: ['#e8e4ee', '#1a1a1f', '#1a1a1f', '#2a2a30', '#111114', '#c8332f', '#c8332f'],
  zombie: ['#6fae5a', '#2e5a2a', '#2f8cbf', '#3f3fa8', '#3a3a42', '#4f7a3a', '#1a1a1f'],
  builder: ['#e0b08a', '#3a2a1f', '#ff8a1f', '#3f5f8a', '#5c4630', '#ffd23f', '#2a3a5a'],
  skater: ['#f0c39e', '#ff8fcf', '#5bc6fa', '#2a2a30', '#f4f4f6', '#ffe45d', '#2a6a8a'],
  gamer: ['#e0b08a', '#2a2a30', '#2a2a30', '#3f3fa8', '#f4f4f6', '#39ff9c', '#3a2a1f'],
  princess: ['#f4d2b0', '#f2d27a', '#ff8fcf', '#ff8fcf', '#d35a9d', '#ffcb45', '#3f8cff'],
  scientist: ['#f0c39e', '#8a4a22', '#f4f4f6', '#3a3f4f', '#1a1a1f', '#4be0e6', '#3a2a1f'],
  netherKnight: ['#d9a07a', '#2a1a12', '#4a4148', '#2c262b', '#1a1418', '#ff5a1f', '#ff5a1f'],
  frostMage: ['#f4e6ee', '#f2f2f2', '#5ab0e6', '#2c3e74', '#18234a', '#bfefff', '#5ab0e6'],
  ender: ['#2a1645', '#120a20', '#1c1030', '#120a20', '#0a0614', '#d17bff', '#d17bff'],
  robot: ['#c7ccd4', '#8b929e', '#8c9bb0', '#5b6577', '#3a3f4f', '#39ff9c', '#39ff9c'],
  shinobi: ['#e8b896', '#2a2a30', '#2c3e74', '#18234a', '#111114', '#e5484d', '#1a1a1f'],
  scout: ['#f0c39e', '#6b4430', '#7d8a3a', '#525c22', '#3a2a1f', '#e8cf7a', '#3a5a2a'],
  beekeeper: ['#f0c39e', '#e8b84a', '#f4f4f6', '#e9e4d8', '#3a2a1f', '#ffcf3d', '#3a2a1f'],
};

/** Прямоугольники развёртки скина 64×64 для пресета. Чистая функция — проверяется тестом. */
export function skinRects(preset: string): Rect[] {
  const [sk, hair, top, bottom, shoes, acc, eye] = SKINS[preset] ?? SKINS.knight;
  return [
    // голова: всё — кожа, макушка и затылок — волосы, верхняя полоса лица — чёлка
    [0, 0, 32, 16, sk], [8, 0, 8, 8, hair], [0, 8, 32, 2, hair], [24, 8, 8, 8, hair],
    [9, 12, 2, 1, '#ffffff'], [13, 12, 2, 1, '#ffffff'], [10, 12, 1, 1, eye], [13, 12, 1, 1, eye], [11, 14, 2, 1, '#9c5a4a'],
    // тело и рукава (правая рука 40..56, левая 32..48 внизу)
    [16, 16, 24, 16, top], [16, 26, 24, 2, acc], [20, 20, 8, 1, acc],
    [40, 16, 16, 16, top], [40, 26, 16, 6, sk], [32, 48, 16, 16, top], [32, 58, 16, 6, sk],
    // ноги и обувь
    [0, 16, 16, 16, bottom], [0, 29, 16, 3, shoes], [16, 48, 16, 16, bottom], [16, 61, 16, 3, shoes],
  ];
}

export const PRESET_SKINS = Object.keys(SKINS);

const cache = new Map<string, string>();
function canvas(w: number, h: number) {
  const c = document.createElement('canvas');
  c.width = w;
  c.height = h;
  return [c, c.getContext('2d', { willReadFrequently: true })!] as const;
}

/** PNG data URL пресет-скина (кэшируется). */
export function presetSkin(preset: string): string {
  const k = 'skin:' + preset;
  const hit = cache.get(k);
  if (hit) return hit;
  const [c, x] = canvas(64, 64);
  for (const [rx, ry, rw, rh, col] of skinRects(preset)) {
    x.fillStyle = col;
    x.fillRect(rx, ry, rw, rh);
  }
  // лёгкий шум, чтобы не было «пластика»
  const d = x.getImageData(0, 0, 64, 64);
  for (let i = 0; i < d.data.length; i += 4) {
    if (!d.data[i + 3]) continue;
    const n = ((i * 2654435761) >>> 0) % 13 - 6;
    d.data[i] += n; d.data[i + 1] += n; d.data[i + 2] += n;
  }
  x.putImageData(d, 0, 0);
  const url = c.toDataURL('image/png');
  cache.set(k, url);
  return url;
}

// Символы для плащей-гербов: 7×7, «#» — акцент, «+» — второй цвет.
const GLYPH: Record<string, string[]> = {
  creeper: ['       ', ' ## ## ', ' ## ## ', '   #   ', '  ###  ', '  # #  ', '       '],
  heart: ['       ', ' ## ## ', '#######', '#######', ' ##### ', '  ###  ', '   #   '],
  skull: [' ##### ', '#######', '# # # #', '#######', ' ##### ', ' # # # ', '       '],
  star: ['   #   ', '   #   ', '#######', ' ##### ', '  ###  ', ' ## ## ', '#     #'],
  moon: ['  ###  ', ' ##    ', '##     ', '##     ', '##     ', ' ##    ', '  ###  '],
  sun: ['# # # #', ' ##### ', '##+++##', '#+++++#', '##+++##', ' ##### ', '# # # #'],
  swords: ['#     #', ' #   # ', '  # #  ', '   #   ', '  # #  ', ' +   + ', '+     +'],
  lightning: ['   ### ', '  ###  ', ' ###   ', '#####  ', '  ###  ', ' ##    ', '#      '],
  gem: ['  ###  ', ' #+++# ', '#+++++#', ' #+++# ', '  #+#  ', '   #   ', '       '],
  tree: ['   #   ', '  ###  ', ' ##### ', '  ###  ', ' ##### ', '#######', '   +   '],
  vorda: ['#     #', '#     #', ' #   # ', ' #   # ', '  # #  ', '  # #  ', '   #   '],
  paw: [' #   # ', '  # #  ', '#     #', '  ###  ', ' ##### ', ' ##### ', '       '],
  snowflake: ['   #   ', ' # # # ', '  ###  ', '#######', '  ###  ', ' # # # ', '   #   '],
  eye: ['       ', ' ##### ', '##+++##', '#++#++#', '##+++##', ' ##### ', '       '],
  anchor: ['   #   ', '  ###  ', '   #   ', '   #   ', '#  #  #', ' # # # ', '  ###  '],
};
const GLYPH_OF: Record<string, string> = {
  creeper: 'creeper', heart: 'heart', hearts: 'heart', skull: 'skull', moon: 'moon', moonstar: 'moon', sun: 'sun', swords: 'swords',
  lightning: 'lightning', storm: 'lightning', gem: 'gem', pickaxe: 'swords', tree: 'tree', bamboo: 'tree', vorda: 'vorda', paw: 'paw',
  cat: 'paw', wolf: 'paw', tiger: 'paw', snowflake: 'snowflake', frostbloom: 'snowflake', eye: 'eye', anchor: 'anchor', trident: 'anchor',
  shield: 'gem', royal: 'gem', dragon: 'skull', rose: 'heart', lotus: 'heart', potion: 'gem', bee: 'star', mushroom: 'tree', rocket: 'star',
  planet: 'sun', yinyang: 'sun', phoenix: 'star',
};
/** Палитра плаща, если у вещи своей нет: по модели. */
const CAPE_PAL: Record<string, string> = {
  aurora: 'mint', aurora2: 'aqua', sakura: 'sakura', creeper: 'emerald', moon: 'navy', sun: 'gold', flame: 'fire', snowflake: 'frost',
  heart: 'pink', skull: 'black', royal: 'violetgold', lightning: 'indigo', wave: 'ocean', tree: 'emerald', galaxy: 'void', nebula: 'violet',
  lava: 'magma', void: 'void', portal: 'obsidian', matrix: 'neon', soulfire: 'soul', storm: 'navy', waterfall: 'ocean', constellation: 'navy',
  ember: 'ember', phoenix: 'fire', koi: 'ocean', tiger: 'autumn', zebra: 'black', leopard: 'autumn', camo: 'olive', honeycomb: 'bee',
  circuit: 'neon', fireflies: 'navy', greatwave: 'ocean', vorda: 'aqua', rainbow: 'rainbow', starburst: 'gold', ermine: 'white',
};

export type CapeStyle = 'gradient' | 'stripes' | 'diagonal' | 'checker' | 'tartan' | 'stars' | 'waves' | 'fire' | 'glyph' | 'rainbow' | 'spots';
export function capeStyle(m: string): CapeStyle {
  if (GLYPH_OF[m]) return 'glyph';
  if (['stripes', 'zebra', 'circuit'].includes(m)) return 'stripes';
  if (['diagonal', 'starburst'].includes(m)) return 'diagonal';
  if (['checker', 'honeycomb', 'scales', 'stained'].includes(m)) return 'checker';
  if (['tartan', 'ermine'].includes(m)) return 'tartan';
  if (['galaxy', 'nebula', 'constellation', 'void', 'fireflies', 'matrix', 'portal'].includes(m)) return 'stars';
  if (['aurora', 'aurora2', 'wave', 'greatwave', 'waterfall', 'rainglass', 'heartbeat', 'koi', 'mountains', 'sakura'].includes(m)) return 'waves';
  if (['flame', 'lava', 'ember', 'soulfire'].includes(m)) return 'fire';
  if (m === 'rainbow') return 'rainbow';
  if (['camo', 'leopard', 'tiger'].includes(m)) return 'spots';
  return 'gradient';
}

/** PNG data URL плаща 64×32 по модели и палитре вещи (кэшируется). */
export function capeTexture(m: string, p: string): string {
  const k = `cape:${m}:${p}`;
  const hit = cache.get(k);
  if (hit) return hit;
  const [a, b, c] = palette(p || CAPE_PAL[m], m);
  const [cv, x] = canvas(64, 32);
  const style = capeStyle(m);
  const R = (rx: number, ry: number, w: number, h: number, col: string) => ((x.fillStyle = col), x.fillRect(rx, ry, w, h));
  // Две лицевые грани плаща: 1..11 и 12..22 по x, 1..17 по y. Рисуем один узор в обе.
  for (const ox of [1, 12]) {
    for (let y = 0; y < 16; y++) {
      for (let xx = 0; xx < 10; xx++) {
        let col = a;
        const t = y / 15;
        if (style === 'gradient') col = t < 0.5 ? a : b;
        else if (style === 'stripes') col = xx % 3 === 0 ? b : a;
        else if (style === 'diagonal') col = (xx + y) % 4 < 2 ? a : b;
        else if (style === 'checker') col = (Math.floor(xx / 2) + Math.floor(y / 2)) % 2 ? a : b;
        else if (style === 'tartan') col = xx % 4 === 1 || y % 4 === 1 ? c : (xx + y) % 2 ? a : b;
        else if (style === 'stars') col = ((xx * 7 + y * 13) % 17 === 0 ? c : t > 0.6 ? b : a);
        else if (style === 'waves') col = Math.sin(xx * 0.9 + y * 0.6) > 0.3 ? b : Math.sin(xx * 0.5 - y * 0.8) > 0.6 ? c : a;
        else if (style === 'fire') col = y > 11 ? c : (xx * 3 + y * 5) % 7 > 4 - t * 4 ? b : a;
        else if (style === 'rainbow') col = ['#ff5d5d', '#ff9a3c', '#ffe45d', '#5dd96b', '#5db8ff', '#9b6bff'][Math.floor(y / 2.7)];
        else if (style === 'spots') col = (xx * 5 + y * 3) % 6 === 0 || (xx * 3 + y * 7) % 9 === 0 ? b : a;
        else col = t < 0.5 ? a : b;
        R(ox + xx, 1 + y, 1, 1, col);
      }
    }
    if (style === 'glyph') {
      const g = GLYPH[GLYPH_OF[m]];
      for (let gy = 0; gy < 7; gy++) for (let gx = 0; gx < 7; gx++) {
        const ch = g[gy][gx];
        if (ch === '#') R(ox + 1 + gx, 4 + gy, 1, 1, c);
        else if (ch === '+') R(ox + 1 + gx, 4 + gy, 1, 1, b);
      }
    }
    // кайма
    R(ox, 1, 10, 1, b);
    R(ox, 16, 10, 1, b);
  }
  // торцы
  R(0, 1, 1, 16, b); R(11, 1, 1, 16, b); R(1, 0, 10, 1, b); R(11, 0, 10, 1, b);
  const url = cv.toDataURL('image/png');
  cache.set(k, url);
  return url;
}

/** Фоны витрины (поле m у вещей «Фон»): подложка, пока живая сцена (lib/backgrounds) строит кадр. */
export const SCENES: Record<string, string> = {
  studio: 'radial-gradient(ellipse at 50% 80%, #241f2c 0%, #0e0d12 70%)',
  meadow: 'linear-gradient(#3d7fd8 0%, #94c6f2 36%, #cfe7f6 72%, #5f8f64 72%, #3f6a2c 100%)',
  cherry: 'linear-gradient(#79a9e0 0%, #efd2e2 36%, #fbe3ea 72%, #c48fb0 72%, #5e8a40 100%)',
  taiga: 'linear-gradient(#6890b8 0%, #c9dbe9 36%, #e9f1f6 72%, #3e5a6c 72%, #e8f2f8 100%)',
  desert: 'linear-gradient(#3f85d6 0%, #d4e2e2 36%, #f6e0b4 72%, #dcbe82 72%, #c9a052 100%)',
  jungle: 'linear-gradient(#4f9cd0 0%, #bde6d8 36%, #dcf3e4 72%, #6a9a86 72%, #2f6a2a 100%)',
  mushroom: 'linear-gradient(#241e4a 0%, #b8749a 32%, #f0b28a 64%, #9a6a9a 64%, #221c48 100%)',
  sky: 'linear-gradient(#2a72da 0%, #9ccbf7 40%, #e4f2ff 80%, #ffffff 80%, #dbe8f4 100%)',
  reef: 'linear-gradient(#46c2dc 0%, #1f86b4 40%, #0f5288 75%, #0a2c58 100%)',
  village: 'linear-gradient(#34407e 0%, #e2826a 33%, #ffc07c 66%, #5e3f5c 66%, #3a2a20 100%)',
  camp: 'linear-gradient(#04060e 0%, #152446 36%, #243656 72%, #0b1222 72%, #060a12 100%)',
  night: 'linear-gradient(#03050e 0%, #16265a 36%, #2a3c70 72%, #141e44 72%, #081030 100%)',
  aurora: 'linear-gradient(170deg, #02070f 0%, #0b2a3a 30%, #1c6b5a 46%, #3a2a6a 58%, #0b233c 70%, #0e2a40 100%)',
  swamp: 'linear-gradient(#142424 0%, #4c6a50 36%, #7a9060 72%, #34483a 72%, #1a2a20 100%)',
  nether: 'linear-gradient(#160404 0%, #621a0e 35%, #a03e18 70%, #ff8a20 70%, #5a1a10 100%)',
  end: 'linear-gradient(#040209 0%, #190f34 37%, #271946 74%, #3a2c54 74%, #dbdea0 100%)',
  deepdark: 'radial-gradient(ellipse at 50% 70%, #0f3a4a 0%, #050a10 70%)',
  geode: 'radial-gradient(ellipse at 50% 60%, #8a64cc 0%, #2a1850 45%, #09051a 80%)',
  volcano: 'linear-gradient(#0c0404 0%, #5a1a0e 35%, #8a3216 70%, #24120f 70%, #ff6a1a 100%)',
  bamboo: 'linear-gradient(#9fd0a0 0%, #e6f4d6 36%, #f2f9e8 72%, #7aa870 72%, #3f6b2a 100%)',
  'sunset-sea': 'linear-gradient(#232552 0%, #c76078 31%, #ffcf8c 62%, #e08a6a 62%, #20214a 100%)',
  neon: 'linear-gradient(#04030c 0%, #2a0f48 35%, #4c1a5c 70%, #2a0a3a 70%, #120a20 100%)',
};
