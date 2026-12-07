// Студия: quests — пиксель-арт для оформления книги, нарисованный кодом (без ИИ-картинок): искры, кристаллы, листья,
// пламя, руны, уголки рамки, плашка версии и плитки фона. Стиль Minecraft: 16×16, жёсткие пиксели, 3–5 тонов.
// Свой PNG-кодировщик (RGBA, deflate без сжатия) — работает и в тестах, и без canvas.

export interface Bitmap {
  w: number;
  h: number;
  /** RGBA построчно */
  px: Uint8Array;
}

export type RGBA = [number, number, number, number];

export function bitmap(w: number, h: number): Bitmap {
  return { w, h, px: new Uint8Array(w * h * 4) };
}

export function hex(c: string, a = 255): RGBA {
  const h = c.replace('#', '');
  return [parseInt(h.slice(0, 2), 16), parseInt(h.slice(2, 4), 16), parseInt(h.slice(4, 6), 16), a];
}

function put(b: Bitmap, x: number, y: number, c: RGBA): void {
  if (x < 0 || y < 0 || x >= b.w || y >= b.h) return;
  const i = (y * b.w + x) * 4;
  b.px[i] = c[0];
  b.px[i + 1] = c[1];
  b.px[i + 2] = c[2];
  b.px[i + 3] = c[3];
}

export function get(b: Bitmap, x: number, y: number): RGBA {
  const i = (y * b.w + x) * 4;
  return [b.px[i], b.px[i + 1], b.px[i + 2], b.px[i + 3]];
}

/** Детерминированный шум: одна и та же картинка при каждом запуске (и одно имя файла в сборке). */
function rand(seed: number): () => number {
  let a = seed >>> 0;
  return () => {
    a = (a + 0x6d2b79f5) >>> 0;
    let t = a;
    t = Math.imul(t ^ (t >>> 15), t | 1);
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

const hash = (x: number, y: number, s: number) => {
  let h = (x * 374761393 + y * 668265263 + s * 2147483647) | 0;
  h = Math.imul(h ^ (h >>> 13), 1274126177);
  return ((h ^ (h >>> 16)) >>> 0) / 4294967296;
};

/** Обводка тёмным по контуру непрозрачных пикселей (как у предметов Minecraft). */
function outline(b: Bitmap, c: RGBA): void {
  const solid = (x: number, y: number) => x >= 0 && y >= 0 && x < b.w && y < b.h && b.px[(y * b.w + x) * 4 + 3] > 0;
  const add: [number, number][] = [];
  for (let y = 0; y < b.h; y++)
    for (let x = 0; x < b.w; x++)
      if (!solid(x, y) && (solid(x - 1, y) || solid(x + 1, y) || solid(x, y - 1) || solid(x, y + 1))) add.push([x, y]);
  for (const [x, y] of add) put(b, x, y, c);
}

// ------------------------------------------------------------------------------------------- спрайты 16×16

/** Четырёхлучевая искра: белое ядро, бледно-жёлтое тело, золотые кончики. */
function sparkle(p: { core: string; mid: string; tip: string }): Bitmap {
  const b = bitmap(16, 16);
  const c = 7;
  for (let y = 0; y < 16; y++)
    for (let x = 0; x < 16; x++) {
      const dx = Math.abs(x - c);
      const dy = Math.abs(y - c);
      const arm = (dx === 0 && dy <= 6) || (dy === 0 && dx <= 6);
      const body = dx + dy <= 2;
      if (!arm && !body) continue;
      const d = Math.max(dx, dy);
      put(b, x, y, hex(dx + dy <= 1 ? p.core : d <= 3 ? p.mid : p.tip, d >= 6 ? 170 : 255));
    }
  // искорки по диагонали
  for (const [x, y] of [
    [3, 3],
    [11, 11],
  ])
    put(b, x, y, hex(p.mid, 200));
  return b;
}

/** Маленькая звёздочка 5×5 в центре, для россыпи. */
function twinkle(core: string, ray: string): Bitmap {
  const b = bitmap(16, 16);
  for (const [x, y, k] of [
    [7, 5, 1],
    [7, 6, 0],
    [5, 7, 1],
    [6, 7, 0],
    [7, 7, 0],
    [8, 7, 0],
    [9, 7, 1],
    [7, 8, 0],
    [7, 9, 1],
  ] as const)
    put(b, x, y, hex(k ? ray : core, k ? 190 : 255));
  return b;
}

/** Светлячок: пиксельный круг с затуханием по ступеням. */
function orb(inner: string, outer: string): Bitmap {
  const b = bitmap(16, 16);
  for (let y = 0; y < 16; y++)
    for (let x = 0; x < 16; x++) {
      const r = Math.hypot(x - 7.5, y - 7.5);
      if (r <= 1.6) put(b, x, y, hex('#ffffff'));
      else if (r <= 3) put(b, x, y, hex(inner));
      else if (r <= 4.6) put(b, x, y, hex(outer, 150));
      else if (r <= 6.2) put(b, x, y, hex(outer, 60));
    }
  return b;
}

/** Кристалл: вытянутый ромб, светлая левая грань, тёмная правая, блик. */
function crystal(light: string, mid: string, dark: string, edge: string): Bitmap {
  const b = bitmap(16, 16);
  for (let y = 1; y < 15; y++)
    for (let x = 3; x < 13; x++) {
      const dx = x - 7.5;
      const dy = y - 7.5;
      if (Math.abs(dx) * 2.2 + Math.abs(dy) > 8.2) continue;
      put(b, x, y, hex(dx < -1 ? light : dx < 1 ? mid : dark));
    }
  put(b, 6, 4, hex('#ffffff'));
  put(b, 6, 5, hex('#ffffff', 200));
  outline(b, hex(edge));
  return b;
}

/** Лист под 45° с прожилкой. */
function leaf(light: string, dark: string, vein: string, edge: string): Bitmap {
  const b = bitmap(16, 16);
  for (let y = 0; y < 16; y++)
    for (let x = 0; x < 16; x++) {
      // ось листа — диагональ из (3,12) в (12,3)
      const u = (x - y) / Math.SQRT2; // поперёк
      const v = (x + y - 15) / Math.SQRT2; // вдоль
      const half = 3.4 * Math.cos((v / 6.8) * (Math.PI / 2));
      if (Math.abs(v) > 6.4 || Math.abs(u) > half) continue;
      put(b, x, y, hex(Math.abs(u) < 0.6 ? vein : u < 0 ? light : dark));
    }
  outline(b, hex(edge));
  for (const [x, y] of [
    [3, 12],
    [2, 13],
    [1, 14],
  ])
    put(b, x, y, hex(edge));
  return b;
}

/** Язычок пламени: красный край, оранжевое тело, жёлтая сердцевина. */
function flame(outer: string, body: string, core: string): Bitmap {
  const b = bitmap(16, 16);
  for (let y = 1; y < 15; y++) {
    const t = (y - 1) / 13; // 0 — верх
    const half = t < 0.55 ? t * 9 : 4.95 - (t - 0.55) * 4;
    const sway = Math.round(Math.sin(t * 3.2) * 1.2);
    for (let x = 0; x < 16; x++) {
      const dx = x - 7.5 - sway * (1 - t);
      if (Math.abs(dx) > half) continue;
      const k = Math.abs(dx) / Math.max(half, 0.01);
      put(b, x, y, hex(k > 0.7 || t < 0.2 ? outer : k > 0.35 || t < 0.45 ? body : core));
    }
  }
  return b;
}

/** Рунный камень: серый камень, светящийся знак. */
function rune(stone: string, shade: string, glow: string): Bitmap {
  const b = bitmap(16, 16);
  for (let y = 2; y < 15; y++)
    for (let x = 2; x < 14; x++) {
      const r = Math.hypot((x - 7.5) / 5.8, (y - 8.2) / 6.4);
      if (r > 1) continue;
      put(b, x, y, hex(hash(x, y, 7) < 0.25 ? shade : stone));
    }
  // знак: «вилка» — вертикаль с двумя ветвями и точкой
  for (const [x, y] of [
    [7, 4],
    [7, 5],
    [7, 6],
    [7, 7],
    [7, 8],
    [7, 9],
    [7, 10],
    [7, 11],
    [6, 6],
    [5, 5],
    [8, 6],
    [9, 5],
    [6, 9],
    [8, 9],
    [5, 10],
    [9, 10],
  ])
    put(b, x, y, hex(glow));
  outline(b, hex('#2a2a2e'));
  return b;
}

/** Цветок: четыре лепестка и сердцевина. */
function flower(petal: string, shade: string, center: string): Bitmap {
  const b = bitmap(16, 16);
  for (let y = 0; y < 16; y++)
    for (let x = 0; x < 16; x++) {
      const dx = x - 7.5;
      const dy = y - 7.5;
      const r = Math.hypot(dx, dy);
      const a = Math.atan2(dy, dx);
      const petalR = 3.2 + 2.6 * Math.abs(Math.cos(2 * a));
      if (r > petalR) continue;
      put(b, x, y, hex(r < 1.8 ? center : r > petalR - 1.2 ? shade : petal));
    }
  outline(b, hex('#3a1f2a'));
  return b;
}

/** Уголок рамки (левый верхний): двойная золотая линия с завитком. */
function corner(gold: string, dark: string): Bitmap {
  const b = bitmap(16, 16);
  for (let i = 1; i < 15; i++) {
    put(b, i, 1, hex(gold));
    put(b, 1, i, hex(gold));
  }
  for (let i = 4; i < 12; i++) {
    put(b, i, 4, hex(dark));
    put(b, 4, i, hex(dark));
  }
  for (const [x, y] of [
    [2, 2],
    [3, 3],
    [6, 6],
    [7, 6],
    [6, 7],
    [14, 2],
    [2, 14],
  ])
    put(b, x, y, hex(gold));
  return b;
}

/** Разделитель-завиток 32×8: тянется между квестами или под заголовком. */
function divider(gold: string, dark: string): Bitmap {
  const b = bitmap(32, 8);
  for (let x = 2; x < 30; x++) put(b, x, 4, hex(x % 2 ? gold : dark));
  for (const [x, y] of [
    [15, 2],
    [16, 2],
    [14, 3],
    [17, 3],
    [14, 5],
    [17, 5],
    [15, 6],
    [16, 6],
    [15, 4],
    [16, 4],
    [1, 3],
    [1, 5],
    [0, 4],
    [30, 3],
    [30, 5],
    [31, 4],
  ])
    put(b, x, y, hex(gold));
  return b;
}

// ---------------------------------------------------------------------------------------- пиксельный шрифт 3×5

const FONT: Record<string, string> = {
  '0': '111101101101111',
  '1': '010110010010111',
  '2': '111001111100111',
  '3': '111001111001111',
  '4': '101101111001001',
  '5': '111100111001111',
  '6': '111100111101111',
  '7': '111001010010010',
  '8': '111101111101111',
  '9': '111101111001111',
  '.': '000000000000010',
  '-': '000000111000000',
  v: '000000101101010',
};

/** Плашка версии «v1.4»: тёмная пластина с золотой рамкой и светлыми цифрами. Ширина — по тексту. */
export function badge(text: string, ink = '#fff2c2', frame = '#ffc44d', plate = '#20160a'): Bitmap {
  const chars = [...text.toLowerCase()].filter((c) => FONT[c]).slice(0, 10);
  const glyphW = (c: string) => (c === '.' ? 1 : 3);
  const textW = chars.reduce((a, c) => a + glyphW(c) + 1, -1);
  const w = Math.max(16, textW + 8);
  const b = bitmap(w, 11);
  for (let y = 0; y < 11; y++)
    for (let x = 0; x < w; x++) {
      const edge = y === 0 || y === 10 || x === 0 || x === w - 1;
      const cornerPx = (x === 0 || x === w - 1) && (y === 0 || y === 10);
      if (cornerPx) continue;
      put(b, x, y, hex(edge ? frame : y === 1 ? '#3a2a12' : plate));
    }
  let cx = Math.floor((w - textW) / 2);
  for (const c of chars) {
    const g = FONT[c];
    const gw = glyphW(c);
    for (let y = 0; y < 5; y++)
      for (let x = 0; x < 3; x++) {
        if (g[y * 3 + x] !== '1') continue;
        put(b, cx + (gw === 1 ? 0 : x), 3 + y, hex(ink));
      }
    cx += gw + 1;
  }
  return b;
}

/** Версия из названия книги: «&dEdenium 1.4» → «1.4». */
export const versionOf = (title: string) => /(\d+(?:\.\d+)+)/.exec(title.replace(/[&§][0-9a-fk-or]/gi, ''))?.[1] ?? '';

// ------------------------------------------------------------------------------------------- плитки фона 32×32

function tile(seed: number, fn: (x: number, y: number, r: number) => string): Bitmap {
  const b = bitmap(32, 32);
  for (let y = 0; y < 32; y++) for (let x = 0; x < 32; x++) put(b, x, y, hex(fn(x, y, hash(x, y, seed))));
  return b;
}

/** Ночное небо: тёмно-синий с редкими звёздами разной яркости. */
const night = () =>
  tile(11, (x, y, r) => {
    if (r > 0.993) return '#e8eeff';
    if (r > 0.982) return '#8796c8';
    const n = hash(x >> 2, y >> 2, 3);
    return n > 0.7 ? '#121a3a' : n > 0.35 ? '#0e1531' : '#0b1129';
  });

/** Кожа переплёта: тёмно-коричневая, с зерном. */
const leather = () =>
  tile(23, (x, y, r) => {
    const n = hash(x >> 1, y >> 1, 5);
    return r > 0.94 ? '#4a3020' : n > 0.66 ? '#3a2518' : n > 0.3 ? '#332015' : '#2b1b11';
  });

/** Кладка глубинного сланца: кирпичи 16×8 со швами. */
const bricks = () =>
  tile(37, (x, y, r) => {
    const row = y >> 3;
    const off = row % 2 ? 8 : 0;
    const seam = y % 8 === 7 || (x + off) % 16 === 15;
    if (seam) return '#121216';
    const top = y % 8 === 0;
    return top ? '#3a3a42' : r > 0.8 ? '#2c2c33' : r > 0.4 ? '#26262c' : '#222227';
  });

/** Мох: зелёные пятна разной глубины. */
const moss = () =>
  tile(41, (x, y, r) => {
    const n = hash(x >> 2, y >> 2, 9) * 0.6 + r * 0.4;
    return n > 0.75 ? '#2f4a22' : n > 0.5 ? '#26401c' : n > 0.28 ? '#1f3517' : '#192c13';
  });

/** Бездна: фиолетово-чёрная, с пылью. */
const abyss = () =>
  tile(53, (x, y, r) => {
    if (r > 0.99) return '#b18cff';
    const n = hash(x >> 3, y >> 3, 13);
    return n > 0.6 ? '#1a1030' : n > 0.3 ? '#150c28' : '#110a21';
  });

// ------------------------------------------------------------------------------------------------ каталог

export interface Sprite {
  id: string;
  name: string;
  draw: () => Bitmap;
}

export const SPRITES: Sprite[] = [
  { id: 'spark_gold', name: 'Искра золотая', draw: () => sparkle({ core: '#ffffff', mid: '#fff3a0', tip: '#ffc44d' }) },
  { id: 'spark_blue', name: 'Искра голубая', draw: () => sparkle({ core: '#ffffff', mid: '#b8ecff', tip: '#4fb6ff' }) },
  { id: 'spark_pink', name: 'Искра розовая', draw: () => sparkle({ core: '#ffffff', mid: '#ffd0f4', tip: '#e06cd0' }) },
  { id: 'twinkle', name: 'Звёздочка', draw: () => twinkle('#ffffff', '#c9d6ff') },
  { id: 'firefly', name: 'Светлячок', draw: () => orb('#f4ff9a', '#9de35a') },
  { id: 'wisp', name: 'Огонёк души', draw: () => orb('#b6fbff', '#3fc6d8') },
  { id: 'crystal_amethyst', name: 'Аметист', draw: () => crystal('#e3b6ff', '#b37ae8', '#7e4bb8', '#3d1f63') },
  { id: 'crystal_emerald', name: 'Изумруд', draw: () => crystal('#a9ffc4', '#41d57a', '#1f9a4f', '#0e4a26') },
  { id: 'leaf_green', name: 'Лист', draw: () => leaf('#7fcf4a', '#4f9a2c', '#a8e27a', '#21401a') },
  { id: 'leaf_autumn', name: 'Осенний лист', draw: () => leaf('#f2a43a', '#c76a1f', '#ffd27a', '#5a2a0e') },
  { id: 'flower_rose', name: 'Цветок', draw: () => flower('#ff7aa8', '#d44a7c', '#ffd84a') },
  { id: 'flame', name: 'Пламя', draw: () => flame('#c8321e', '#ff8a1e', '#ffe35a') },
  { id: 'flame_soul', name: 'Пламя души', draw: () => flame('#1f6f86', '#3fc6d8', '#c9fbff') },
  { id: 'rune', name: 'Рунный камень', draw: () => rune('#6d6d75', '#5a5a62', '#7ff0ff') },
  { id: 'corner_gold', name: 'Уголок рамки', draw: () => corner('#ffc44d', '#8a5a14') },
  { id: 'divider_gold', name: 'Завиток', draw: () => divider('#ffc44d', '#8a5a14') },
];

export interface Tile {
  id: string;
  name: string;
  draw: () => Bitmap;
}

export const TILES: Tile[] = [
  { id: 'bg_night', name: 'Ночное небо', draw: night },
  { id: 'bg_leather', name: 'Кожа переплёта', draw: leather },
  { id: 'bg_bricks', name: 'Сланцевая кладка', draw: bricks },
  { id: 'bg_moss', name: 'Мох', draw: moss },
  { id: 'bg_abyss', name: 'Бездна', draw: abyss },
];

// -------------------------------------------------------------------------------------------------- PNG

const CRC = (() => {
  const t = new Uint32Array(256);
  for (let n = 0; n < 256; n++) {
    let c = n;
    for (let k = 0; k < 8; k++) c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1;
    t[n] = c >>> 0;
  }
  return t;
})();

function crc32(parts: Uint8Array[]): number {
  let c = 0xffffffff;
  for (const p of parts) for (let i = 0; i < p.length; i++) c = CRC[(c ^ p[i]) & 0xff] ^ (c >>> 8);
  return (c ^ 0xffffffff) >>> 0;
}

const be32 = (n: number) => new Uint8Array([(n >>> 24) & 255, (n >>> 16) & 255, (n >>> 8) & 255, n & 255]);
const ascii = (s: string) => new Uint8Array([...s].map((c) => c.charCodeAt(0)));

function chunk(type: string, data: Uint8Array): Uint8Array[] {
  const t = ascii(type);
  return [be32(data.length), t, data, be32(crc32([t, data]))];
}

/** zlib без сжатия: блоки «stored» по 65535 байт. Картинки крошечные — размер не важен. */
function zlibStored(raw: Uint8Array): Uint8Array {
  const blocks = Math.max(1, Math.ceil(raw.length / 65535));
  const out = new Uint8Array(2 + raw.length + blocks * 5 + 4);
  out[0] = 0x78;
  out[1] = 0x01;
  let o = 2;
  for (let i = 0; i < blocks; i++) {
    const part = raw.subarray(i * 65535, Math.min(raw.length, (i + 1) * 65535));
    out[o++] = i === blocks - 1 ? 1 : 0;
    out[o++] = part.length & 255;
    out[o++] = part.length >>> 8;
    out[o++] = ~part.length & 255;
    out[o++] = (~part.length >>> 8) & 255;
    out.set(part, o);
    o += part.length;
  }
  let a = 1;
  let b = 0;
  for (let i = 0; i < raw.length; i++) {
    a = (a + raw[i]) % 65521;
    b = (b + a) % 65521;
  }
  out.set(be32(((b << 16) | a) >>> 0), o);
  return out;
}

export function png(b: Bitmap): Uint8Array {
  const raw = new Uint8Array((b.w * 4 + 1) * b.h);
  for (let y = 0; y < b.h; y++) {
    raw[y * (b.w * 4 + 1)] = 0;
    raw.set(b.px.subarray(y * b.w * 4, (y + 1) * b.w * 4), y * (b.w * 4 + 1) + 1);
  }
  const ihdr = new Uint8Array([...be32(b.w), ...be32(b.h), 8, 6, 0, 0, 0]);
  const parts = [new Uint8Array([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]), ...chunk('IHDR', ihdr), ...chunk('IDAT', zlibStored(raw)), ...chunk('IEND', new Uint8Array())];
  const out = new Uint8Array(parts.reduce((a, p) => a + p.length, 0));
  let o = 0;
  for (const p of parts) {
    out.set(p, o);
    o += p.length;
  }
  return out;
}

/** Увеличить без сглаживания (иконке нужно ≥16, плашке — чтобы FTB не размыл при масштабе). */
export function scale(b: Bitmap, k: number): Bitmap {
  const o = bitmap(b.w * k, b.h * k);
  for (let y = 0; y < o.h; y++) for (let x = 0; x < o.w; x++) put(o, x, y, get(b, Math.floor(x / k), Math.floor(y / k)));
  return o;
}

/** data:URL для превью в Студии. */
export function dataUrl(bytes: Uint8Array): string {
  let s = '';
  for (let i = 0; i < bytes.length; i++) s += String.fromCharCode(bytes[i]);
  return `data:image/png;base64,${btoa(s)}`;
}

/** Сколько непрозрачных пикселей — для тестов и проверки «не пусто». */
export function filled(b: Bitmap): number {
  let n = 0;
  for (let i = 3; i < b.px.length; i += 4) if (b.px[i]) n++;
  return n;
}

export { rand };
