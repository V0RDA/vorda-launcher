// VORDA Genesis — иконки 16×16 и текстуры блоков КОДОМ (docs/genesis/style.md). Никаких картинок-файлов и чужих
// ассетов: силуэт рисуется примитивами (линии, дуги, диски) в сетку оттенков, затем красится рампой материала,
// акцентом тира и рампой рукояти. Одна и та же сетка — в лаунчере (превью), на сайте (проверка) и в моде
// (mod/genesis читает выгрузку SILHOUETTES в genesis/silhouettes.json и красит так же).
// Копия — app/src/lib/genesis/art.mjs (тест сверяет). Правка — здесь, затем `node app/tools/sync-genesis.mjs`.
//
// Коды сетки: '.' пусто · 'o' контур · '1'…'5' рампа материала (тень → блик) · 'p' патина в тени · 'a'/'A' акцент тира
// (тёмный/светлый) · 'h'/'H' рукоять · 'g' свечение (светится в игре) · 'W' белый блик · 'l'/'L' жидкость · 'e' глаз.

export const TIER_RAMPS = Object.freeze([
  ['#2a211b', '#4a3b2f', '#6e5a47', '#937a60', '#b59a7a', '#d8c3a5'],
  ['#1f2420', '#3a423b', '#596459', '#77857a', '#8fb394', '#c3d6c2'],
  ['#2b160d', '#5a2f1a', '#8f4f2c', '#c47843', '#f2a36c', '#ffd2ad'],
  ['#0f1a2a', '#1e3552', '#2f5a85', '#5b8fc0', '#9cd3ff', '#e3f3ff'],
  ['#06070a', '#12131a', '#1f3a36', '#2f6f63', '#6be0c4', '#c9fff0'],
  ['#120c22', '#2a1d4d', '#4b3487', '#7a5bd0', '#b79cff', '#efe6ff'],
]);
export const TIER_NAMES = Object.freeze(['Кора и кремень', 'Мох по камню', 'Медь', 'Иней', 'Патина', 'Аметист']);
const NIGHT = [6, 7, 10];
const WOOD = '#7a5232';
const PATINA = '#3f8f7f';

// ---------- цвет ----------
export function hexToRgb(hex) {
  const m = /^#?([0-9a-f]{6})$/i.exec(String(hex || '').trim());
  const n = m ? parseInt(m[1], 16) : 0x888888;
  return [(n >> 16) & 255, (n >> 8) & 255, n & 255];
}
export const rgbToHex = ([r, g, b]) => '#' + [r, g, b].map((v) => Math.max(0, Math.min(255, Math.round(v))).toString(16).padStart(2, '0')).join('');
function rgbToHsl([r, g, b]) {
  r /= 255; g /= 255; b /= 255;
  const max = Math.max(r, g, b), min = Math.min(r, g, b), l = (max + min) / 2;
  if (max === min) return [0, 0, l];
  const d = max - min, s = l > 0.5 ? d / (2 - max - min) : d / (max + min);
  const h = max === r ? (g - b) / d + (g < b ? 6 : 0) : max === g ? (b - r) / d + 2 : (r - g) / d + 4;
  return [h * 60, s, l];
}
function hslToRgb([h, s, l]) {
  h = ((h % 360) + 360) % 360 / 360;
  if (!s) return [l * 255, l * 255, l * 255];
  const q = l < 0.5 ? l * (1 + s) : l + s - l * s, p = 2 * l - q;
  const f = (t) => { t = (t + 1) % 1; return t < 1 / 6 ? p + (q - p) * 6 * t : t < 1 / 2 ? q : t < 2 / 3 ? p + (q - p) * (2 / 3 - t) * 6 : p; };
  return [f(h + 1 / 3) * 255, f(h) * 255, f(h - 1 / 3) * 255];
}
const mix = (a, b, t) => a.map((v, i) => v + (b[i] - v) * t);
const hueToward = (h, target, amount) => { const d = ((target - h + 540) % 360) - 180; return h + Math.sign(d) * Math.min(Math.abs(d), amount); };

/** Рампа из 6 ступеней: тени холоднее (к ночному синему), блики теплее и светлее — как в style.md §2. */
export function ramp(hex) {
  const [h, s, l] = rgbToHsl(hexToRgb(hex));
  const offs = [-0.34, -0.22, -0.1, 0, 0.13, 0.27];
  return offs.map((o) => {
    const hh = o < 0 ? hueToward(h, 225, -o * 55) : hueToward(h, 48, o * 40);
    const ss = Math.max(0, Math.min(1, s * (o < 0 ? 1 + -o * 0.25 : 1 - o * 0.9)));
    const ll = Math.max(0.05, Math.min(0.95, l + o * (l > 0.7 ? 0.8 : 1)));
    return rgbToHex(hslToRgb([hh, ss, ll]));
  });
}

// ---------- сетка ----------
const N = 16;
const grid = () => Array.from({ length: N }, () => Array(N).fill('.'));
const inb = (x, y) => x >= 0 && y >= 0 && x < N && y < N;
function put(g, x, y, c) { x = Math.round(x); y = Math.round(y); if (inb(x, y)) g[y][x] = c; }
function line(g, x0, y0, x1, y1, c) {
  const dx = Math.abs(x1 - x0), dy = -Math.abs(y1 - y0), sx = x0 < x1 ? 1 : -1, sy = y0 < y1 ? 1 : -1;
  let err = dx + dy;
  for (;;) {
    put(g, x0, y0, typeof c === 'function' ? c(x0, y0) : c);
    if (x0 === x1 && y0 === y1) break;
    const e2 = 2 * err;
    if (e2 >= dy) { err += dy; x0 += sx; }
    if (e2 <= dx) { err += dx; y0 += sy; }
  }
}
function each(g, test, c) {
  for (let y = 0; y < N; y++) for (let x = 0; x < N; x++) { const v = test(x, y); if (v) g[y][x] = typeof c === 'function' ? c(x, y, v) : c; }
}
/** Свет сверху-слева по сфере: 1…5. */
function sphereShade(x, y, cx, cy, r) {
  const nx = (x - cx) / r, ny = (y - cy) / r, z = Math.sqrt(Math.max(0, 1 - nx * nx - ny * ny));
  const lum = -0.55 * nx - 0.6 * ny + 0.58 * z;
  return lum > 0.72 ? '5' : lum > 0.45 ? '4' : lum > 0.15 ? '3' : lum > -0.2 ? '2' : '1';
}
/** Контур: пустая клетка рядом (по 4 сторонам) с непустой. */
function outline(g) {
  const out = g.map((r) => r.slice());
  for (let y = 0; y < N; y++) for (let x = 0; x < N; x++) {
    if (g[y][x] !== '.') continue;
    if ([[1, 0], [-1, 0], [0, 1], [0, -1]].some(([dx, dy]) => inb(x + dx, y + dy) && g[y + dy][x + dx] !== '.')) out[y][x] = 'o';
  }
  return out;
}
/** Тень снизу-справа: клетка тела, у которой справа или снизу контур, темнеет на ступень. */
function rimShade(g) {
  const dark = { '5': '4', '4': '3', '3': '2', '2': '1' };
  const out = g.map((r) => r.slice());
  for (let y = 0; y < N; y++) for (let x = 0; x < N; x++) {
    const c = g[y][x];
    if (dark[c] && ((inb(x + 1, y) && g[y][x + 1] === 'o') || (inb(x, y + 1) && g[y + 1][x] === 'o')) && !((inb(x - 1, y) && g[y][x - 1] === 'o') || (inb(x, y - 1) && g[y - 1][x] === 'o'))) out[y][x] = dark[c];
  }
  return out;
}
/** Патина: 1–3 клетки самой тёмной ступени металла становятся бирюзой (детерминированно). */
function patina(g, n = 2) {
  const spots = [];
  for (let y = 0; y < N; y++) for (let x = 0; x < N; x++) if (g[y][x] === '1' || g[y][x] === '2') spots.push([x, y]);
  for (let i = 0; i < Math.min(n, spots.length); i++) { const [x, y] = spots[(i * 7 + 3) % spots.length]; g[y][x] = 'p'; }
  return g;
}

// ---------- силуэты ----------
// Рукоять по диагонали из левого нижнего угла (ваниль): клетки (x, 15-x).
function handle(g, from, to) { for (let i = from; i <= to; i++) put(g, i, 14 - i, i % 2 ? 'H' : 'h'); }
function diagBlade(g, x0, y0, len, tier) {
  // клинок шириной 3 вдоль диагонали: левая кромка светлая, середина, правая — тень
  for (let i = 0; i < len; i++) {
    const x = x0 + i, y = y0 - i;
    put(g, x - 1, y, i === len - 1 ? '.' : tier >= 2 ? '5' : '4');
    put(g, x, y, '3');
    put(g, x + 1, y, i === len - 1 ? '.' : '2');
  }
  put(g, x0 + len - 1, y0 - len + 1, 'W');
}

const SHAPES = {
  sword(g, t) {
    diagBlade(g, 6, 8, 8, t);
    const guard = t >= 2 ? [[3, 7], [4, 8], [5, 9], [6, 10], [7, 11]] : [[4, 8], [5, 9], [6, 10]];
    for (const [x, y] of guard) put(g, x, y, 'a');
    put(g, 5, 9, 'A');
    if (t >= 4) { put(g, 5, 9, 'g'); put(g, 2, 6, 'a'); put(g, 8, 12, 'a'); }
    handle(g, 2, 4);
    put(g, 3, 11, 'h'); put(g, 4, 10, 'H'); put(g, 2, 12, 'h');
    put(g, 1, 13, 'A'); put(g, 1, 14, 'a'); put(g, 2, 14, 'a');
    if (t >= 5) { put(g, 13, 4, 'g'); put(g, 14, 5, 'g'); }
  },
  dagger(g, t) {
    diagBlade(g, 7, 8, 5, t);
    for (const [x, y] of [[5, 8], [6, 9], [7, 10]]) put(g, x, y, 'a');
    put(g, 6, 9, 'A');
    put(g, 5, 10, 'H'); put(g, 4, 11, 'h'); put(g, 3, 12, 'H');
    put(g, 2, 13, 'A');
  },
  katana(g, t) {
    // тонкий изогнутый клинок
    for (let i = 0; i < 10; i++) { const x = 5 + i, y = 10 - i - (i > 6 ? 0 : 0); put(g, x, y - (i > 5 ? 1 : 0), '4'); put(g, x + 1, y - (i > 5 ? 1 : 0), '2'); }
    put(g, 15, 0, '.'); put(g, 14, 1, 'W');
    put(g, 4, 10, 'a'); put(g, 5, 11, 'a'); put(g, 3, 9, 'a');
    handle(g, 1, 3); put(g, 3, 11, 'H'); put(g, 2, 12, 'h');
    if (t >= 4) put(g, 4, 10, 'g');
  },
  hammer(g, t) {
    handle(g, 2, 8);
    each(g, (x, y) => { const u = (x - 11) + (y - 4), v = (x - 11) - (y - 4); return Math.abs(u) <= 4 && Math.abs(v) <= 1.5; }, (x, y) => ((x - 11) - (y - 4) < 0 ? '4' : (x - 11) - (y - 4) > 0.5 ? '2' : '3'));
    put(g, 11, 4, 'a'); if (t >= 3) put(g, 11, 4, 'A'); if (t >= 5) put(g, 11, 4, 'g');
  },
  spear(g, t) {
    for (let i = 1; i <= 9; i++) put(g, i, 14 - i, i % 2 ? 'H' : 'h');
    each(g, (x, y) => x >= 10 && y <= 5 && x - y >= 6 && x + y <= 16 && x + y >= 13, (x, y) => (x + y <= 14 ? '4' : x - y >= 9 ? '2' : '3'));
    put(g, 13, 2, 'W'); put(g, 10, 5, 'a'); put(g, 9, 5, 'a'); put(g, 10, 6, 'a');
    if (t >= 4) put(g, 10, 5, 'g');
  },
  scythe(g, t) {
    handle(g, 1, 9);
    each(g, (x, y) => { const d = Math.hypot(x - 6, y - 7); return d > 4.6 && d < 6.6 && y <= 5 && x >= 2 && x <= 11; }, (x, y) => (Math.hypot(x - 6, y - 7) < 5.6 ? '2' : '4'));
    put(g, 10, 4, 'a'); put(g, 2, 4, 'W'); if (t >= 4) put(g, 10, 4, 'g');
  },
  pickaxe(g, t) {
    handle(g, 2, 9);
    each(g, (x, y) => { const d = Math.hypot(x - 2, y - 13); return d > 10.4 && d < 12.6 && x >= 3 && y <= 12; }, (x, y) => (Math.hypot(x - 2, y - 13) < 11.5 ? '2' : '4'));
    put(g, 3, 2, '5'); put(g, 13, 12, '3');
    put(g, 10, 4, 'a'); put(g, 11, 5, 'a'); if (t >= 3) put(g, 10, 4, 'A'); if (t >= 5) put(g, 11, 5, 'g');
  },
  axe(g, t) {
    handle(g, 2, 10);
    each(g, (x, y) => Math.hypot(x - 11.5, y - 3.5) < 4.2 && x - y > 4 && !(x - y === 7 && x > 10), (x, y) => { const d = Math.hypot(x - 13, y - 2); return d > 3.2 ? '2' : d > 2 ? '3' : '5'; });
    put(g, 9, 5, 'a'); put(g, 10, 4, 'a'); if (t >= 3) put(g, 10, 4, 'A'); if (t >= 5) put(g, 12, 2, 'g');
  },
  shovel(g, t) {
    handle(g, 2, 9);
    each(g, (x, y) => Math.hypot(x - 12, y - 3) < 2.9, (x, y) => sphereShade(x, y, 12, 3, 2.9));
    put(g, 10, 5, 'a'); if (t >= 3) put(g, 10, 5, 'A'); if (t >= 5) put(g, 12, 3, 'g');
  },
  hoe(g, t) {
    handle(g, 2, 11);
    for (const [x, y, c] of [[9, 2, '4'], [10, 2, '4'], [11, 2, '3'], [12, 2, '3'], [12, 3, '2'], [13, 3, '2'], [9, 3, '3']]) put(g, x, y, c);
    put(g, 11, 3, 'a'); if (t >= 5) put(g, 12, 2, 'g');
  },
  bow(g, t) {
    each(g, (x, y) => { const d = Math.hypot(x - 14, y - 14); return d > 11.3 && d < 13.1 && x <= 14 && y <= 14; }, (x, y) => (Math.hypot(x - 14, y - 14) > 12.2 ? 'H' : 'h'));
    line(g, 13, 2, 2, 13, 'W');
    put(g, 5, 5, 'a'); put(g, 4, 6, 'A'); put(g, 6, 4, 'A');
    if (t >= 4) put(g, 5, 5, 'g');
  },
  staff(g, t) {
    handle(g, 1, 9);
    each(g, (x, y) => Math.hypot(x - 11.5, y - 3.5) < 2.8, (x, y) => (sphereShade(x, y, 11.5, 3.5, 2.8) >= '4' ? 'g' : sphereShade(x, y, 11.5, 3.5, 2.8)));
    put(g, 10, 3, 'W'); put(g, 9, 6, 'a'); put(g, 8, 5, 'a'); put(g, 10, 7, 'a');
    if (t < 2) g.forEach((r) => r.forEach((c, i) => { if (c === 'g') r[i] = '4'; }));
  },
  ingot(g) {
    // брусок в изометрии: верхняя грань светлее
    for (let y = 6; y <= 7; y++) for (let x = 5 - (y - 6); x <= 12 - (y - 6); x++) put(g, x, y, y === 6 ? '5' : '4');
    for (let y = 8; y <= 10; y++) for (let x = 3; x <= 10; x++) put(g, x, y, y === 10 ? '2' : '3');
    for (let y = 7; y <= 9; y++) put(g, 11 + (7 - y) + 0, y, '2');
    put(g, 12, 6, '3'); put(g, 11, 8, '2'); put(g, 11, 9, '1');
    put(g, 6, 6, 'W'); put(g, 4, 8, 'A');
  },
  gem(g, t) {
    const pts = [];
    each(g, (x, y) => { const dx = Math.abs(x - 7.5), dy = y - 7; return y >= 3 && y <= 12 && (y <= 6 ? dx <= 2 + (y - 3) : dx <= 5 - (y - 6) * 0.85); }, (x, y) => { pts.push([x, y]); return y <= 6 ? (x < 7.5 ? '5' : '4') : x < 6 ? '3' : x > 9 ? '1' : '2'; });
    put(g, 6, 4, 'W'); if (t >= 3) put(g, 7, 8, 'g');
  },
  orb(g) {
    each(g, (x, y) => Math.hypot(x - 7.5, y - 7.5) < 5.6, (x, y) => sphereShade(x, y, 7.5, 7.5, 5.6));
    each(g, (x, y) => Math.hypot(x - 7.5, y - 8.5) < 2.2, 'g');
    put(g, 5, 4, 'W'); put(g, 6, 4, 'W');
  },
  dust(g) {
    each(g, (x, y) => y >= 8 && y <= 12 && Math.abs(x - 7.5) <= (y - 7) * 1.4, (x, y) => ((x + y) % 3 === 0 ? '4' : (x * 3 + y) % 4 === 0 ? '2' : '3'));
    put(g, 7, 8, 'W'); put(g, 3, 6, '4'); put(g, 12, 7, '3'); put(g, 10, 5, '4');
  },
  raw(g) {
    each(g, (x, y) => { const d = Math.hypot(x - 7.5, (y - 8) * 1.2); return d < 5 + Math.sin(x * 1.7 + y) * 0.9; }, (x, y) => sphereShade(x, y, 7.5, 8, 5.4));
    put(g, 6, 7, 'a'); put(g, 9, 9, 'a'); put(g, 5, 10, 'a');
  },
  fruit(g) {
    each(g, (x, y) => Math.hypot(x - 7.5, (y - 9) * 1.05) < 5.2 && !(y === 4 && Math.abs(x - 7.5) < 1), (x, y) => sphereShade(x, y, 7.5, 9, 5.2));
    put(g, 8, 3, 'h'); put(g, 8, 2, 'h'); put(g, 9, 2, 'a'); put(g, 10, 2, 'A'); put(g, 10, 3, 'a');
    put(g, 5, 6, 'W');
  },
  pie(g) {
    each(g, (x, y) => y >= 6 && y <= 12 && Math.abs(x - 7.5) <= 7 - Math.max(0, 8 - y) * 0.9, (x, y) => (y <= 8 ? (x % 3 === 0 && y === 7 ? 'a' : '4') : y >= 11 ? 'h' : 'H'));
    for (let x = 2; x <= 13; x += 3) put(g, x, 8, 'A');
    put(g, 6, 6, '5');
  },
  meat(g) {
    each(g, (x, y) => Math.hypot(x - 8.5, (y - 8) * 1.25) < 5.2, (x, y) => sphereShade(x, y, 8.5, 8, 5.2));
    line(g, 2, 13, 5, 10, 'W'); put(g, 1, 13, 'W'); put(g, 2, 14, 'W');
    put(g, 9, 7, 'a'); put(g, 7, 9, 'a');
  },
  potion(g) {
    for (let y = 2; y <= 4; y++) { put(g, 7, y, y === 2 ? 'h' : 'W'); put(g, 8, y, y === 2 ? 'H' : '3'); }
    each(g, (x, y) => Math.hypot(x - 7.5, y - 10) < 4.7 && y >= 6, (x, y) => (y >= 9 ? (Math.hypot(x - 6, y - 10) < 2 ? 'L' : 'l') : x < 7 ? 'W' : '3'));
    put(g, 5, 8, 'W'); put(g, 9, 11, 'L');
  },
  helmet(g, t) {
    each(g, (x, y) => y >= 3 && y <= 11 && x >= 2 && x <= 13 && !(y >= 8 && x >= 5 && x <= 10) && !(y <= 4 && (x <= 3 || x >= 12)), (x, y) => (y <= 4 ? '5' : x <= 4 ? '4' : x >= 11 ? '2' : '3'));
    for (let x = 4; x <= 11; x++) put(g, x, 6, 'a');
    if (t >= 4) for (let y = 1; y <= 3; y++) put(g, 7, y, y === 1 ? 'A' : 'a');
    if (t >= 5) { put(g, 5, 6, 'g'); put(g, 10, 6, 'g'); }
  },
  chestplate(g, t) {
    each(g, (x, y) => y >= 2 && y <= 13 && x >= 1 && x <= 14 && !(y <= 3 && x >= 5 && x <= 10) && !(y >= 6 && (x <= 3 || x >= 12)), (x, y) => (x <= 3 ? '4' : x >= 12 ? '2' : y <= 5 ? '4' : x === 7 || x === 8 ? '3' : x < 7 ? '4' : '3'));
    for (let y = 7; y <= 12; y++) { put(g, 7, y, '2'); }
    put(g, 7, 5, 'a'); put(g, 8, 5, 'a'); if (t >= 3) { put(g, 5, 9, 'A'); put(g, 10, 9, 'A'); }
    if (t >= 5) put(g, 8, 8, 'g');
  },
  leggings(g, t) {
    each(g, (x, y) => y >= 2 && y <= 14 && x >= 3 && x <= 12 && !(y >= 6 && x >= 7 && x <= 8), (x, y) => (y <= 3 ? '4' : x <= 4 || (x >= 9 && x <= 10) ? '4' : '2'));
    for (let x = 3; x <= 12; x++) put(g, x, 3, 'a');
    if (t >= 4) { put(g, 4, 10, 'A'); put(g, 11, 10, 'A'); }
  },
  boots(g, t) {
    each(g, (x, y) => (y >= 7 && y <= 13 && ((x >= 1 && x <= 5) || (x >= 10 && x <= 14))) || (y >= 11 && y <= 13 && (x === 0 || x === 15)), (x, y) => (y >= 12 ? '2' : y === 7 ? 'a' : x === 1 || x === 10 ? '4' : '3'));
    if (t >= 4) { put(g, 3, 9, 'A'); put(g, 12, 9, 'A'); }
  },
  block(g) {
    // изометрический куб: верх светлый, левая грань средняя, правая — тень
    const k = 3.5 / 6.5;
    each(g, (x, y) => Math.abs(x - 7.5) / 6.6 + Math.abs(y - 4.5) / 3.6 <= 1, (x, y) => ((x + y) % 5 === 0 ? '4' : '5'));
    each(g, (x, y) => g[y][x] === '.' && x >= 1 && x <= 7 && y >= 4.5 + (x - 1) * k && y <= 11.6 + (x - 1) * k, (x, y) => ((x * 3 + y) % 7 === 0 ? '2' : '3'));
    each(g, (x, y) => g[y][x] === '.' && x >= 8 && x <= 14 && y >= 8 - (x - 7.5) * k && y <= 15 - (x - 7.5) * k, (x, y) => ((x + y * 2) % 7 === 0 ? '1' : '2'));
  },
  egg(g) {
    each(g, (x, y) => Math.hypot((x - 7.5) * 1.15, (y - 8.5) * (y < 8 ? 0.85 : 1)) < 5.4, (x, y) => (sphereShade(x, y, 7.5, 8.5, 5.4) >= '4' ? '4' : '3'));
    for (const [x, y] of [[6, 6], [9, 8], [5, 10], [8, 11], [10, 5]]) put(g, x, y, 'a');
    put(g, 5, 5, 'W');
  },
  skull(g, t) {
    each(g, (x, y) => (Math.hypot(x - 7.5, y - 6.5) < 5.6 && y <= 9) || (y >= 10 && y <= 12 && x >= 4 && x <= 11), (x, y) => (y >= 10 ? (x % 2 ? '3' : '2') : sphereShade(x, y, 7.5, 6.5, 5.6)));
    for (const [x, y] of [[5, 7], [6, 7], [9, 7], [10, 7], [5, 8], [10, 8]]) put(g, x, y, t >= 3 ? 'g' : 'o');
    put(g, 7, 9, 'o'); put(g, 8, 9, 'o');
  },
  key(g) {
    each(g, (x, y) => { const d = Math.hypot(x - 4, y - 11); return d < 3.2 && d > 1.4; }, (x, y) => sphereShade(x, y, 4, 11, 3.2));
    line(g, 6, 9, 13, 2, '4'); put(g, 11, 2, '3'); put(g, 12, 1, '3'); put(g, 12, 5, '3'); put(g, 13, 4, '3');
    put(g, 4, 11, '.');
  },
  scroll(g) {
    each(g, (x, y) => x >= 3 && x <= 12 && y >= 3 && y <= 12, (x, y) => (y === 3 || y === 12 ? 'h' : (y % 2 === 0 && x > 4 && x < 11 ? '2' : '4')));
    put(g, 2, 3, 'H'); put(g, 13, 3, 'H'); put(g, 2, 12, 'H'); put(g, 13, 12, 'H'); put(g, 10, 10, 'a');
  },
  eye(g) {
    each(g, (x, y) => Math.hypot(x - 7.5, (y - 8) * 1.8) < 6.4, (x, y) => (Math.hypot(x - 7.5, y - 8) < 3 ? 'e' : sphereShade(x, y, 7.5, 8, 6)));
    put(g, 7, 8, 'o'); put(g, 8, 8, 'o'); put(g, 6, 7, 'W');
  },
  totem(g) {
    each(g, (x, y) => x >= 4 && x <= 11 && y >= 1 && y <= 14 && !(y >= 6 && y <= 7 && (x === 4 || x === 11)), (x, y) => (x <= 5 ? '4' : x >= 10 ? '2' : '3'));
    put(g, 6, 3, 'g'); put(g, 9, 3, 'g'); line(g, 6, 5, 9, 5, 'o'); put(g, 7, 10, 'a'); put(g, 8, 10, 'a'); put(g, 7, 12, 'A');
  },
  shard(g) {
    each(g, (x, y) => x - y >= -3 && x - y <= 2 && x + y >= 9 && x + y <= 20, (x, y) => (x - y <= -1 ? '5' : x - y >= 1 ? '2' : '3'));
    put(g, 7, 4, 'W'); put(g, 9, 9, 'g');
  },
};
export const SHAPE_IDS = Object.freeze(Object.keys(SHAPES));
/** Какой силуэт у класса/вида объекта, если ИИ не указал shape. */
export const DEFAULT_SHAPE = Object.freeze({
  sword: 'sword', longsword: 'sword', greatsword: 'sword', katana: 'katana', dagger: 'dagger', axe: 'axe', battleaxe: 'axe', hammer: 'hammer', mace: 'hammer',
  spear: 'spear', scythe: 'scythe', bow: 'bow', staff: 'staff', wand: 'staff', pickaxe: 'pickaxe', shovel: 'shovel', hoe: 'hoe', excavator: 'shovel',
  helmet: 'helmet', chestplate: 'chestplate', leggings: 'leggings', boots: 'boots',
  ingot: 'ingot', material: 'ingot', gem: 'gem', crystal: 'gem', dust: 'dust', raw: 'raw', orb: 'orb', food: 'fruit', consumable: 'orb', trophy: 'skull', misc: 'key',
  potion: 'potion', egg: 'egg', block: 'block', scroll: 'scroll', key: 'key', eye: 'eye', totem: 'totem', shard: 'shard',
  scale: 'shard', ore: 'raw', staff_item: 'staff',
});

const cache = new Map();
/** Сетка оттенков 16×16 (массив строк) — то, что выгружается в мод как silhouettes.json. */
export function silhouette(shape, tier = 2) {
  const t = Math.max(0, Math.min(5, tier | 0));
  const key = shape + ':' + t;
  if (cache.has(key)) return cache.get(key);
  const g = grid();
  (SHAPES[shape] || SHAPES.orb)(g, t);
  let out = outline(g);
  out = rimShade(out);
  if (['sword', 'dagger', 'katana', 'pickaxe', 'axe', 'shovel', 'hoe', 'hammer', 'helmet', 'chestplate', 'leggings', 'boots', 'ingot'].includes(shape) && t >= 1 && t <= 4) patina(out, t >= 3 ? 2 : 1);
  const rows = Object.freeze(out.map((r) => r.join('')));
  cache.set(key, rows);
  return rows;
}

/** Цвета кодов сетки для материала, тира и рукояти. */
export function iconPalette({ color = '#c47843', secondary = WOOD, liquid, tier = 2 } = {}) {
  const m = ramp(color), acc = TIER_RAMPS[Math.max(0, Math.min(5, tier | 0))], wood = ramp(secondary), liq = ramp(liquid || color);
  const out = rgbToHex(mix(hexToRgb(m[0]), NIGHT, 0.45));
  return {
    o: out, '1': m[1], '2': m[2], '3': m[3], '4': m[4], '5': m[5], p: PATINA,
    a: acc[3], A: acc[4], h: wood[1], H: wood[3], g: acc[5] === '#efe6ff' ? '#d9c9ff' : rgbToHex(mix(hexToRgb(acc[4]), [255, 255, 255], 0.35)),
    W: '#f4f2ee', l: liq[2], L: liq[4], e: '#ff3b3b',
  };
}

/** RGBA 16×16 иконки. glowMask — какие клетки светятся (для слоя свечения в игре и в превью). */
export function renderIcon(opts = {}) {
  const shape = opts.shape && SHAPES[opts.shape] ? opts.shape : DEFAULT_SHAPE[opts.shape] || DEFAULT_SHAPE[opts.kind] || 'orb';
  const rows = silhouette(shape, opts.tier ?? 2);
  const pal = iconPalette(opts);
  const rgba = new Uint8ClampedArray(N * N * 4), glow = new Uint8Array(N * N);
  for (let y = 0; y < N; y++) for (let x = 0; x < N; x++) {
    const c = rows[y][x];
    if (c === '.') continue;
    const [r, g, b] = hexToRgb(pal[c] || pal['3']);
    const i = (y * N + x) * 4;
    rgba[i] = r; rgba[i + 1] = g; rgba[i + 2] = b; rgba[i + 3] = 255;
    if (c === 'g' || (opts.glow && (c === 'A' || c === 'L'))) glow[y * N + x] = 1;
  }
  return { size: N, rgba, glow, shape };
}

// ---------- блоки ----------
function rng(seed) {
  let s = (seed >>> 0) || 1;
  return () => { s ^= s << 13; s >>>= 0; s ^= s >> 17; s ^= s << 5; s >>>= 0; return s / 4294967296; };
}
export function hashSeed(text) { let h = 2166136261; for (const ch of String(text)) { h ^= ch.codePointAt(0); h = Math.imul(h, 16777619) >>> 0; } return h; }
export const BLOCK_KINDS = Object.freeze(['stone', 'ore', 'deepslate_ore', 'storage', 'bricks', 'planks', 'crystal', 'lamp', 'pillar', 'flesh', 'moss', 'glass', 'rune']);

/** RGBA 16×16 грани блока; side — 'side' | 'top' (для колонны). */
export function renderBlock({ kind = 'stone', color = '#8a8f98', accent, seed = 1, side = 'side' } = {}) {
  const r = rng(seed), m = ramp(color), a = ramp(accent || color);
  const px = Array.from({ length: N * N }, () => m[3]);
  const set = (x, y, c) => { if (inb(x, y)) px[y * N + x] = c; };
  const noise = (shades, k = 1) => { for (let i = 0; i < N * N; i++) { const v = r(); px[i] = v < 0.18 * k ? shades[0] : v < 0.55 ? shades[1] : v < 0.85 * (2 - k) ? shades[2] : shades[3] ?? shades[2]; } };
  const glow = new Uint8Array(N * N);
  if (kind === 'stone' || kind === 'ore' || kind === 'deepslate_ore') {
    const base = kind === 'stone' ? m : ramp(kind === 'deepslate_ore' ? '#4a4a52' : '#7f8086');
    noise([base[1], base[2], base[3], base[4]]);
    // мягкие «пятна» камня
    for (let k = 0; k < 6; k++) { const cx = Math.floor(r() * 16), cy = Math.floor(r() * 16); set(cx, cy, base[2]); set(cx + 1, cy, base[2]); set(cx, cy + 1, base[1]); }
    if (kind !== 'stone') {
      const spots = 4 + Math.floor(r() * 2);
      for (let k = 0; k < spots; k++) {
        const cx = 2 + Math.floor(r() * 11), cy = 2 + Math.floor(r() * 11);
        const cells = [[0, 0], [1, 0], [0, 1], [1, 1], [r() < 0.5 ? -1 : 2, Math.floor(r() * 2)]];
        for (const [dx, dy] of cells) set(cx + dx, cy + dy, dy === 0 && dx <= 0 ? a[5] : dx === 1 && dy === 1 ? a[2] : a[4]);
        for (const [dx, dy] of [[-1, 0], [0, -1], [2, 1], [1, 2], [-1, 1], [1, -1]]) if (!cells.some(([x, y]) => x === dx && y === dy)) set(cx + dx, cy + dy, base[0]);
      }
    }
  } else if (kind === 'storage') {
    for (let y = 0; y < N; y++) for (let x = 0; x < N; x++) {
      const edge = x === 0 || y === 0 || x === 15 || y === 15, inner = x === 1 || y === 1 || x === 14 || y === 14;
      set(x, y, edge ? m[1] : inner ? (x === 1 || y === 1 ? m[5] : m[2]) : (x + y) % 7 === 0 ? m[4] : m[3]);
    }
    for (const [x, y] of [[3, 3], [12, 3], [3, 12], [12, 12]]) { set(x, y, a[5]); set(x + 1, y + 1, m[1]); }
    set(7, 7, a[4]); set(8, 8, a[2]);
  } else if (kind === 'bricks') {
    for (let y = 0; y < N; y++) for (let x = 0; x < N; x++) {
      const row = Math.floor(y / 4), off = row % 2 ? 4 : 0, mortar = y % 4 === 3 || (x + off) % 8 === 7;
      set(x, y, mortar ? m[1] : y % 4 === 0 ? m[4] : r() < 0.2 ? m[2] : m[3]);
    }
  } else if (kind === 'planks') {
    for (let y = 0; y < N; y++) for (let x = 0; x < N; x++) {
      const seam = y % 4 === 3, joint = (y % 8 < 4 ? x === 11 : x === 4) && !seam;
      set(x, y, seam ? m[1] : joint ? m[2] : r() < 0.12 ? m[2] : y % 4 === 0 ? m[4] : m[3]);
    }
  } else if (kind === 'crystal' || kind === 'glass') {
    noise([m[2], m[3], m[3], m[4]], 0.6);
    for (let k = 0; k < 5; k++) { const x0 = Math.floor(r() * 16), y0 = Math.floor(r() * 16); for (let i = 0; i < 5; i++) set(x0 + i, y0 - i, m[5]); }
    for (let i = 0; i < N; i++) { set(i, 0, m[1]); set(0, i, m[1]); set(i, 15, m[1]); set(15, i, m[1]); }
    set(3, 3, '#f4f2ee'); set(4, 3, '#f4f2ee');
    if (kind === 'crystal') for (let i = 0; i < N * N; i++) if (px[i] === m[5]) glow[i] = 1;
  } else if (kind === 'lamp' || kind === 'rune') {
    for (let y = 0; y < N; y++) for (let x = 0; x < N; x++) {
      const frame = x <= 1 || y <= 1 || x >= 14 || y >= 14;
      set(x, y, frame ? (x === 0 || y === 0 ? m[2] : m[1]) : a[(x * 7 + y * 3) % 5 === 0 ? 5 : 4]);
      if (!frame) glow[y * N + x] = 1;
    }
    if (kind === 'rune') {
      for (let y = 2; y < 14; y++) for (let x = 2; x < 14; x++) { set(x, y, m[2]); glow[y * N + x] = 0; }
      const glyph = ['..........', '....aa....', '...a..a...', '...a..a...', '....aa....', '.aaaaaaaa.', '....aa....', '...a..a...', '..a....a..', '..........'];
      glyph.forEach((row, y) => [...row].forEach((c, x) => { if (c === 'a') { set(x + 3, y + 3, a[5]); glow[(y + 3) * N + x + 3] = 1; } }));
    } else {
      for (let i = 2; i < 14; i++) { set(i, 7, m[2]); set(7, i, m[2]); glow[7 * N + i] = 0; glow[i * N + 7] = 0; }
    }
  } else if (kind === 'pillar') {
    if (side === 'top') {
      for (let y = 0; y < N; y++) for (let x = 0; x < N; x++) { const d = Math.hypot(x - 7.5, y - 7.5); set(x, y, d > 7 ? m[1] : Math.floor(d) % 3 === 0 ? m[2] : m[4]); }
    } else {
      for (let y = 0; y < N; y++) for (let x = 0; x < N; x++) set(x, y, y <= 1 || y >= 14 ? (y === 0 || y === 14 ? m[4] : m[1]) : x % 4 === 0 ? m[2] : x % 4 === 1 ? m[4] : m[3]);
    }
  } else if (kind === 'flesh' || kind === 'moss') {
    noise([m[1], m[2], m[3], m[4]]);
    // прожилки
    for (let k = 0; k < 3; k++) {
      let x = Math.floor(r() * 16), y = 0;
      while (y < 16) { set(x, y, kind === 'flesh' ? a[2] : a[4]); if (kind === 'flesh') set(x + 1, y, a[1]); x += r() < 0.5 ? -1 : 1; x = (x + 16) % 16; y++; }
    }
    if (kind === 'flesh') for (let k = 0; k < 2; k++) { const x = 3 + Math.floor(r() * 10), y = 3 + Math.floor(r() * 10); set(x, y, '#ffefe0'); set(x + 1, y, '#20060a'); glow[y * N + x] = 1; }
  } else {
    noise([m[1], m[2], m[3], m[4]]);
  }
  const rgba = new Uint8ClampedArray(N * N * 4);
  px.forEach((c, i) => { const [rr, gg, bb] = hexToRgb(c); rgba.set([rr, gg, bb, 255], i * 4); });
  return { size: N, rgba, glow };
}

/** Все силуэты для мода: { shape: { tier: [16 строк] } }. */
export function exportSilhouettes() {
  const out = {};
  for (const s of SHAPE_IDS) { out[s] = {}; for (let t = 0; t <= 5; t++) out[s][t] = silhouette(s, t); }
  return out;
}
