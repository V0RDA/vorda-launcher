// Студия: quests — оформление книги: картинки на холсте главы, тема FTB Quests (фон, линии, рамки), готовые наборы.
// Только то, что умеет FTB Quests 2001+ (1.20.1): ChapterImage, формы квестов, ftb_quests_theme.txt.
import type { Book, Chapter, ChapterImage, Quest } from './types';

/** Тема FTB Quests по умолчанию (ftb-quests 2001.4.22, assets/ftbquests/ftb_quests_theme.txt) — то, что правит Студия. */
export const THEME_DEFAULTS: Record<string, string> = {
  background: 'ftblibrary:textures/gui/background_squares.png; color=#DCFFFFFF; tile_size=64',
  dependency_line_completed_color: '#64DC64',
  dependency_line_uncompleted_color: '#B4CCA3A3',
  dependency_line_thickness: '0.17',
  quest_not_started_color: '#96FFFFFF',
  quest_started_color: '#C800FFFF',
  quest_completed_color: '#C856FF56',
  quest_locked_color: '#FF999999',
};

export const THEME_KEYS = Object.keys(THEME_DEFAULTS);

/** Оформление правится в книгах 1.18+ (SNBT и JSON5 FTB Quests 1802+); в 1.12 и 1.16 — нет. */
export const canDecorate = (b: Book | null) => !!b && !b.readOnly && (b.format === 'snbt' || b.format === 'json5');

export const imagesOf = (c: Chapter): ChapterImage[] => (Array.isArray(c.images) ? c.images : []);

/** Значение темы: своё, иначе как у мода. */
export const themeValue = (values: Record<string, string>, key: string) => values[key] || THEME_DEFAULTS[key] || '';

// ------------------------------------------------------------------------------------------------- цвета

/** `#RRGGBB` или `#AARRGGBB` (как в теме FTB) → каналы. */
export function argb(s: string): { r: number; g: number; b: number; a: number } | null {
  const h = s.trim().replace(/^#/, '');
  if (!/^([0-9a-f]{6}|[0-9a-f]{8})$/i.test(h)) return null;
  const n = (i: number) => parseInt(h.slice(i, i + 2), 16);
  return h.length === 6 ? { r: n(0), g: n(2), b: n(4), a: 255 } : { a: n(0), r: n(2), g: n(4), b: n(6) };
}

export function cssColor(s: string, fallback = 'rgba(255,255,255,.4)'): string {
  const c = argb(s);
  return c ? `rgba(${c.r},${c.g},${c.b},${+(c.a / 255).toFixed(3)})` : fallback;
}

/** `#RRGGBB` для <input type=color> */
export const rgbOf = (s: string) => {
  const c = argb(s);
  return c ? `#${[c.r, c.g, c.b].map((v) => v.toString(16).padStart(2, '0')).join('')}` : '#ffffff';
};

/** Цвет из <input type=color> с прежней прозрачностью темы → `#AARRGGBB`. */
export function withAlpha(rgb: string, alpha: number): string {
  const a = Math.max(0, Math.min(255, Math.round(alpha)));
  return `#${a.toString(16).padStart(2, '0')}${rgb.replace('#', '')}`.toUpperCase();
}

// ---------------------------------------------------------------------------------------------------- фон

export interface Bg {
  texture: string;
  color: string;
  tile: number;
}

export function parseBg(v: string): Bg {
  const [tex, ...rest] = v.split(';').map((s) => s.trim());
  const bg: Bg = { texture: tex, color: '#FFFFFFFF', tile: 64 };
  for (const p of rest) {
    const [k, val] = p.split('=');
    if (k === 'color' && argb(val)) bg.color = val;
    if (k === 'tile_size' && +val > 0) bg.tile = +val;
  }
  return bg;
}

export const bgValue = (b: Bg) => `${b.texture}; color=${b.color}; tile_size=${Math.round(b.tile)}`;

// ---------------------------------------------------------------------------------------------- картинки

export function newImage(image: string, x: number, y: number, w = 1, h = 1): ChapterImage {
  return { k: -1, x, y, width: w, height: h, rotation: 0, image, hover: [], click: '', color: 0xffffff, alpha: 255, order: 0, dependency: '', corner: false, dev: false };
}

/** Картинка из готовых наборов Студии (можно снять одной кнопкой). */
export const isDeco = (i: ChapterImage) => /^vorda_studio:textures\/(studio|icons)\/deco_/.test(i.image);

/** Квадрат картинки на холсте: центр и половины сторон (с corner — от угла). */
export function imageBox(i: ChapterImage): { cx: number; cy: number; hw: number; hh: number } {
  const hw = i.width / 2;
  const hh = i.height / 2;
  return i.corner ? { cx: i.x + hw, cy: i.y + hh, hw, hh } : { cx: i.x, cy: i.y, hw, hh };
}

// ----------------------------------------------------------------------------------------------- наборы

export interface Preset {
  id: string;
  name: string;
  desc: string;
  /** плитка фона (pixel.ts TILES) */
  tile: string;
  /** спрайты-украшения (pixel.ts SPRITES), по кругу */
  decor: string[];
  shape: string;
  lineDone: string;
  lineTodo: string;
  /** рамка квеста, который ещё не начат */
  outline: string;
  /** сколько украшений на квест */
  density: number;
}

export const PRESETS: Preset[] = [
  {
    id: 'night',
    name: 'Звёздная ночь',
    desc: 'Тёмно-синее небо, золотые искры и звёздочки, золотые связи',
    tile: 'bg_night',
    decor: ['spark_gold', 'twinkle', 'twinkle', 'spark_blue'],
    shape: 'hexagon',
    lineDone: '#FFFFC44D',
    lineTodo: '#B48FA3C8',
    outline: '#C8C9D6FF',
    density: 1.2,
  },
  {
    id: 'grimoire',
    name: 'Гримуар',
    desc: 'Кожаный переплёт, аметисты и розовые искры, лиловые связи',
    tile: 'bg_leather',
    decor: ['crystal_amethyst', 'spark_pink', 'twinkle'],
    shape: 'rsquare',
    lineDone: '#FFE3B6FF',
    lineTodo: '#B4A07AA0',
    outline: '#C8FFD9A0',
    density: 0.9,
  },
  {
    id: 'dungeon',
    name: 'Подземелье',
    desc: 'Сланцевая кладка, огни и рунные камни, огненные связи',
    tile: 'bg_bricks',
    decor: ['flame', 'rune', 'flame_soul'],
    shape: 'gear',
    lineDone: '#FFFF8A1E',
    lineTodo: '#B47A6A60',
    outline: '#C8FFB070',
    density: 0.7,
  },
  {
    id: 'garden',
    name: 'Сад',
    desc: 'Мох, листья, цветы и светлячки, зелёные связи',
    tile: 'bg_moss',
    decor: ['leaf_green', 'flower_rose', 'firefly', 'leaf_autumn'],
    shape: 'circle',
    lineDone: '#FFA8E27A',
    lineTodo: '#B47A9A6A',
    outline: '#C8E8FFD0',
    density: 1,
  },
  {
    id: 'end',
    name: 'Край',
    desc: 'Бездна, изумруды и огоньки души, бирюзовые связи',
    tile: 'bg_abyss',
    decor: ['crystal_emerald', 'wisp', 'twinkle'],
    shape: 'diamond',
    lineDone: '#FF7FF0FF',
    lineTodo: '#B47A6AA8',
    outline: '#C8B6FBFF',
    density: 0.9,
  },
];

function rng(seed: number): () => number {
  let a = seed >>> 0 || 1;
  return () => {
    a ^= a << 13;
    a ^= a >>> 17;
    a ^= a << 5;
    return (a >>> 0) / 4294967296;
  };
}

const seedOf = (s: string) => [...s].reduce((h, c) => Math.imul(h ^ c.charCodeAt(0), 16777619) >>> 0, 2166136261);

/**
 * Места для украшений вокруг квестов: рядом (0,8–1,4 клетки от центра), не на квестах и не друг на друге.
 * Одна и та же глава — одни и те же места (зерно — id главы).
 */
export function scatter(quests: Quest[], count: number, seed: string): { x: number; y: number; size: number; rotation: number }[] {
  if (!quests.length || count <= 0) return [];
  const r = rng(seedOf(seed));
  const out: { x: number; y: number; size: number; rotation: number }[] = [];
  const clear = (x: number, y: number, s: number) =>
    quests.every((q) => Math.hypot(q.x - x, q.y - y) >= ((q.size || 1) * 0.5 + s * 0.5) * 1.05) && out.every((o) => Math.hypot(o.x - x, o.y - y) >= (o.size + s) * 0.55);
  for (let tries = 0; out.length < count && tries < count * 40; tries++) {
    const q = quests[Math.floor(r() * quests.length)];
    const a = r() * Math.PI * 2;
    const d = (q.size || 1) * 0.5 + 0.35 + r() * 0.6;
    const size = Math.round((0.4 + r() * 0.35) * 20) / 20;
    const x = Math.round((q.x + Math.cos(a) * d) * 100) / 100;
    const y = Math.round((q.y + Math.sin(a) * d) * 100) / 100;
    if (!clear(x, y, size)) continue;
    out.push({ x, y, size, rotation: Math.round((r() - 0.5) * 50) });
  }
  return out;
}

/** Где поставить плашку версии: над левым верхним краем квестов главы. */
export function badgeSpot(quests: Quest[]): { x: number; y: number } {
  if (!quests.length) return { x: 0, y: -2 };
  const x0 = Math.min(...quests.map((q) => q.x));
  const y0 = Math.min(...quests.map((q) => q.y));
  return { x: x0 + 0.5, y: y0 - 1.6 };
}
