// Набор сцен: каждая — описание слоёв, неба и живых деталей. Рисует их renderer.ts.
// Добавить сцену = добавить объект в SCENE_LIST (id — латиница). Готовые картинки/видео владельца — см. PHOTO_LIST.

export interface RidgeSpec {
  k: 'ridge';
  base: number;
  amp: number;
  freq: number;
  block: number;
  color: string;
  top?: string;
  cap?: string;
  capDepth?: number;
  capMin?: number;
  seed: number;
  depth: number;
  haze?: number;
  jag?: number;
  peaks?: { x: number; w: number; h: number }[];
  trees?: { color: string; kind: 'spruce' | 'round' | 'mush' | 'bamboo'; dens: number; snow?: string };
  fogFoot?: number;
  sunLeft?: boolean;
  builds?: Build[];
  tint?: [string, number];
  glowBlur?: number;
}
export interface Deco {
  kind: string;
  dens: number;
  per?: number;
  gap?: number;
  zone?: [number, number];
}
export interface Build {
  kind: 'house' | 'castle' | 'tent' | 'lighthouse' | 'pyramid' | 'igloo' | 'hut' | 'portal' | 'bridge' | 'pillars' | 'endcity' | 'ancient' | 'temple' | 'farm';
  x: number;
  w?: number;
  h?: number;
  n?: number;
  lit?: boolean;
  roof?: string;
}
export interface TerrainSpec {
  k: 'terrain';
  base: number;
  amp: number;
  freq: number;
  block: number;
  seed: number;
  depth: number;
  haze?: number;
  top: string;
  sub: string;
  deep: string;
  subDepth?: number;
  ores?: string[];
  topAlt?: { mat: string; p: number };
  lake?: { level: number; mat: 'water' | 'lava' | 'ice'; bed?: string; lily?: number };
  deco?: Deco[];
  builds?: Build[];
  flat?: [number, number, number?][];
  peaks?: { x: number; w: number; h: number }[];
  dark?: number;
  darkDepth?: number;
  /** Декор только там, где земля выше этой доли кадра (остров над морем) */
  decoAbove?: number;
  falls?: { x: number; w?: number; mat: 'water' | 'lava'; from: 'top' | 'ground'; h?: number; to?: number }[];
  tint?: [string, number];
  glowBlur?: number;
}
export interface CitySpec {
  k: 'city';
  block: number;
  seed: number;
  depth: number;
  minW: number;
  maxW: number;
  minH: number;
  maxH: number;
  lit: number;
  signs?: boolean;
  haze?: number;
  tint?: [string, number];
  glowBlur?: number;
}
export interface CaveSpec {
  k: 'cave';
  block: number;
  seed: number;
  depth: number;
  base: number;
  amp: number;
  freq: number;
  edge: string;
  sub: string;
  deep: string;
  drip?: number;
  dripColor?: string;
  dripGlow?: boolean;
  lichen?: number;
  lichenColor?: string;
  haze?: number;
  tint?: [string, number];
  glowBlur?: number;
}
export interface IslandsSpec {
  k: 'islands';
  block: number;
  seed: number;
  depth: number;
  top: string;
  sub: string;
  deep: string;
  items: { x: number; y: number; w: number; fall?: boolean; tree?: string; trees?: number }[];
  haze?: number;
  tint?: [string, number];
  glowBlur?: number;
}
export type LayerSpec = RidgeSpec | TerrainSpec | CitySpec | CaveSpec | IslandsSpec;

export type PartType = 'snow' | 'petal' | 'leaf' | 'butterfly' | 'firefly' | 'ember' | 'ash' | 'spore' | 'portal' | 'bubble' | 'fish' | 'dust' | 'sculk' | 'rain' | 'sparkle' | 'bird';
export interface PartSpec {
  type: PartType;
  n: number;
  color?: string;
}
export interface CloudSpec {
  /** Высота полосы облаков (доля кадра от верха) */
  y: number;
  /** Разброс по высоте (доля кадра) */
  h: number;
  /** Рисовать перед слоем с этим номером (0 — перед первым) */
  at: number;
  color: string;
  shade: string;
  alpha: number;
  /** Скорость, тексели в секунду */
  speed: number;
  /** Размер клетки облака в текселях */
  cell: number;
  dens: number;
  seed: number;
}

export interface SceneSpec {
  id: string;
  name: string;
  mood: 'day' | 'night' | 'magic';
  /** Показывать в наборе фонов главного экрана */
  home?: boolean;
  sky: string[];
  /** До какой доли высоты идёт градиент неба (дальше — последний цвет) */
  horizon?: number;
  fog: string;
  sun?: { x: number; y: number; size: number; color: string; glow: string; moon?: boolean; halo?: number; rays?: boolean };
  stars?: number;
  shooting?: boolean;
  aurora?: { colors: [string, string]; y: number; h: number };
  clouds?: CloudSpec[];
  /** Море/озеро-зеркало: горизонт на доле высоты от низа, рисуется перед слоем at */
  sea?: { top: number; colors: [string, string]; glint?: string; at: number; lava?: boolean; reflect?: boolean };
  layers: LayerSpec[];
  particles?: PartSpec[];
  /** Световые лучи сверху (подводные, лесные) */
  shafts?: { color: string; alpha: number };
  /** Цветокоррекция поверх всего */
  grade?: { color: string; alpha: number; mode?: GlobalCompositeOperation };
}

const C = (y: number, h: number, at: number, color: string, shade: string, alpha: number, speed: number, cell = 4, dens = 0.5, seed = 1): CloudSpec => ({ y, h, at, color, shade, alpha, speed, cell, dens, seed });

export const SCENE_LIST: SceneSpec[] = [
  /* ------------------------------------------------ день ------------------------------------------------ */
  {
    id: 'meadow',
    name: 'Цветущий луг',
    mood: 'day',
    home: true,
    sky: ['#3d7fd8', '#5f9fe8', '#94c6f2', '#cfe7f6'],
    horizon: 0.66,
    fog: '#cde4f2',
    sun: { x: 0.74, y: 0.17, size: 18, color: '#fffbe8', glow: '#fff2b8', halo: 0.22, rays: true },
    clouds: [C(0.2, 0.08, 0, '#ffffff', '#dfe9f2', 0.9, 2.2, 3, 0.45, 3), C(0.08, 0.06, 2, '#ffffff', '#e2ebf3', 0.95, 4.5, 6, 0.4, 7)],
    layers: [
      { k: 'ridge', base: 0.44, amp: 0.07, freq: 0.045, block: 4, color: '#86a9c6', top: '#a7c2da', cap: '#eef5fa', capDepth: 1.5, capMin: 0.5, seed: 4, depth: 0.06, peaks: [{ x: 0.58, w: 0.22, h: 0.12 }], fogFoot: 0.75 },
      { k: 'ridge', base: 0.33, amp: 0.05, freq: 0.07, block: 4, color: '#5f8f64', top: '#77a874', seed: 8, depth: 0.14, trees: { color: '#4f7e52', kind: 'round', dens: 0.4 }, fogFoot: 0.45 },
      { k: 'terrain', base: 0.22, amp: 0.05, freq: 0.08, block: 8, seed: 12, depth: 0.28, haze: 0.18, top: 'grass', sub: 'dirt', deep: 'stone', deco: [{ kind: 'oak', dens: 0.3, gap: 5 }, { kind: 'birch', dens: 0.25, gap: 5 }, { kind: 'grass', dens: 0.6 }, { kind: 'flower:yellow', dens: 0.15 }, { kind: 'flower:red', dens: 0.1 }], lake: { level: 0.18, mat: 'water', bed: 'sand', lily: 0.2 } },
      { k: 'terrain', base: 0.1, amp: 0.025, freq: 0.1, block: 16, seed: 21, depth: 0.5, top: 'grass', sub: 'dirt', deep: 'stone', ores: ['andesite', 'gravel'], flat: [[0.66, 1]], deco: [{ kind: 'birch', dens: 0.18, gap: 6, zone: [0.05, 0.6] }, { kind: 'grass', dens: 0.85, per: 2 }, { kind: 'flower:red', dens: 0.22 }, { kind: 'flower:yellow', dens: 0.22 }, { kind: 'flower:blue', dens: 0.12 }, { kind: 'flower:white', dens: 0.12 }, { kind: 'tulip:pink', dens: 0.1 }] },
    ],
    particles: [{ type: 'butterfly', n: 7 }, { type: 'dust', n: 26, color: '#fff6c8' }, { type: 'bird', n: 3 }],
  },
  {
    id: 'cherry',
    name: 'Вишнёвая роща',
    mood: 'day',
    home: true,
    sky: ['#79a9e0', '#a9c8ee', '#efd2e2', '#fbe3ea'],
    horizon: 0.7,
    fog: '#f3d9e5',
    sun: { x: 0.3, y: 0.24, size: 16, color: '#fffaf0', glow: '#ffe6ee', halo: 0.25 },
    clouds: [C(0.16, 0.08, 0, '#fff5fa', '#ecd6e2', 0.85, 2, 3, 0.4, 5)],
    layers: [
      { k: 'ridge', base: 0.46, amp: 0.08, freq: 0.05, block: 4, color: '#b4a3c6', top: '#cbbcdc', cap: '#f8f3fb', capDepth: 2, capMin: 0.48, seed: 31, depth: 0.06, peaks: [{ x: 0.7, w: 0.2, h: 0.14 }], fogFoot: 0.8 },
      { k: 'ridge', base: 0.34, amp: 0.05, freq: 0.08, block: 4, color: '#c48fb0', top: '#dea9c6', seed: 33, depth: 0.14, trees: { color: '#e7a9c8', kind: 'round', dens: 0.55 }, fogFoot: 0.5 },
      { k: 'terrain', base: 0.21, amp: 0.05, freq: 0.08, block: 8, seed: 35, depth: 0.28, haze: 0.2, top: 'grass', sub: 'dirt', deep: 'stone', deco: [{ kind: 'cherry', dens: 0.42, gap: 6 }, { kind: 'grass', dens: 0.5 }, { kind: 'flower:pink', dens: 0.2 }] },
      { k: 'terrain', base: 0.1, amp: 0.025, freq: 0.1, block: 16, seed: 37, depth: 0.5, top: 'grass', sub: 'dirt', deep: 'stone', flat: [[0.66, 1]], deco: [{ kind: 'cherry', dens: 0.2, gap: 9, zone: [0.02, 0.6] }, { kind: 'grass', dens: 0.8, per: 2 }, { kind: 'flower:pink', dens: 0.25 }, { kind: 'flower:white', dens: 0.15 }, { kind: 'tulip:pink', dens: 0.1 }] },
    ],
    particles: [{ type: 'petal', n: 70, color: '#f6b6d2' }, { type: 'dust', n: 14, color: '#fff3f8' }],
  },
  {
    id: 'taiga',
    name: 'Снежная тайга',
    mood: 'day',
    home: true,
    sky: ['#6890b8', '#93b5d3', '#c9dbe9', '#e9f1f6'],
    horizon: 0.66,
    fog: '#dbe6ee',
    sun: { x: 0.64, y: 0.26, size: 16, color: '#fffdf5', glow: '#f4f4ec', halo: 0.2 },
    clouds: [C(0.14, 0.08, 1, '#f4f8fb', '#cfdbe6', 0.8, 1.6, 4, 0.45, 9)],
    layers: [
      { k: 'ridge', base: 0.45, amp: 0.1, freq: 0.05, block: 4, color: '#7f97b2', top: '#93a9c0', cap: '#f4f8fb', capDepth: 3, capMin: 0.42, seed: 41, depth: 0.06, peaks: [{ x: 0.42, w: 0.2, h: 0.14 }, { x: 0.78, w: 0.14, h: 0.1 }], jag: 0.02, fogFoot: 0.75 },
      { k: 'ridge', base: 0.32, amp: 0.05, freq: 0.08, block: 4, color: '#3e5a6c', top: '#4c6a7c', seed: 43, depth: 0.14, trees: { color: '#2d4656', kind: 'spruce', dens: 0.6, snow: '#e4edf3' }, fogFoot: 0.55 },
      { k: 'terrain', base: 0.21, amp: 0.05, freq: 0.08, block: 8, seed: 45, depth: 0.28, haze: 0.25, top: 'snow_grass', sub: 'dirt', deep: 'stone', deco: [{ kind: 'spruce_snow', dens: 0.45, gap: 3 }], builds: [{ kind: 'igloo', x: 0.47, w: 7 }] },
      { k: 'terrain', base: 0.1, amp: 0.03, freq: 0.1, block: 16, seed: 47, depth: 0.5, top: 'snow_grass', sub: 'dirt', deep: 'stone', flat: [[0.66, 1]], lake: { level: 0.08, mat: 'ice', bed: 'gravel' }, deco: [{ kind: 'spruce_snow', dens: 0.22, gap: 6, zone: [0, 0.6] }, { kind: 'grass:snow', dens: 0.25 }] },
    ],
    particles: [{ type: 'snow', n: 150 }],
  },
  {
    id: 'desert',
    name: 'Пустыня',
    mood: 'day',
    sky: ['#3f85d6', '#7bb0e6', '#d4e2e2', '#f6e0b4'],
    horizon: 0.68,
    fog: '#f1dcae',
    sun: { x: 0.7, y: 0.16, size: 20, color: '#ffffff', glow: '#fff3c0', halo: 0.28, rays: true },
    layers: [
      { k: 'ridge', base: 0.42, amp: 0.05, freq: 0.03, block: 4, color: '#c98c5e', top: '#d9a274', seed: 51, depth: 0.06, peaks: [{ x: 0.3, w: 0.08, h: 0.06 }, { x: 0.82, w: 0.06, h: 0.05 }], fogFoot: 0.6 },
      { k: 'ridge', base: 0.32, amp: 0.04, freq: 0.03, block: 4, color: '#dcbe82', top: '#ead09a', seed: 53, depth: 0.14, fogFoot: 0.35, builds: [{ kind: 'pyramid', x: 0.56, w: 15 }] },
      { k: 'terrain', base: 0.2, amp: 0.04, freq: 0.06, block: 8, seed: 55, depth: 0.28, haze: 0.18, top: 'sand', sub: 'sand', deep: 'sandstone', deco: [{ kind: 'cactus', dens: 0.18, gap: 5 }, { kind: 'deadbush', dens: 0.15 }] },
      { k: 'terrain', base: 0.1, amp: 0.025, freq: 0.08, block: 16, seed: 57, depth: 0.5, top: 'sand', sub: 'sand', deep: 'sandstone', flat: [[0.66, 1]], deco: [{ kind: 'cactus', dens: 0.14, gap: 6, zone: [0, 0.62] }, { kind: 'deadbush', dens: 0.2 }] },
    ],
    particles: [{ type: 'dust', n: 50, color: '#f4e2b0' }, { type: 'bird', n: 2 }],
  },
  {
    id: 'jungle',
    name: 'Джунгли',
    mood: 'day',
    sky: ['#4f9cd0', '#7fc0e0', '#bde6d8', '#dcf3e4'],
    horizon: 0.7,
    fog: '#b9dfcb',
    sun: { x: 0.6, y: 0.14, size: 16, color: '#fffbe8', glow: '#f0ffd8', halo: 0.2, rays: true },
    clouds: [C(0.14, 0.06, 1, '#ffffff', '#dceee6', 0.8, 2, 4, 0.35, 11)],
    layers: [
      { k: 'ridge', base: 0.42, amp: 0.1, freq: 0.06, block: 4, color: '#6a9a86', top: '#7fae98', seed: 61, depth: 0.06, jag: 0.06, peaks: [{ x: 0.5, w: 0.08, h: 0.16 }, { x: 0.72, w: 0.06, h: 0.12 }], fogFoot: 0.8, trees: { color: '#5f8f78', kind: 'round', dens: 0.6 } },
      { k: 'terrain', base: 0.26, amp: 0.06, freq: 0.07, block: 8, seed: 63, depth: 0.2, haze: 0.3, top: 'grass_lush', sub: 'dirt', deep: 'stone', deco: [{ kind: 'jungle', dens: 0.45, gap: 6 }, { kind: 'bush', dens: 0.3 }], builds: [{ kind: 'temple', x: 0.6, w: 11 }] },
      { k: 'terrain', base: 0.1, amp: 0.03, freq: 0.1, block: 16, seed: 65, depth: 0.5, top: 'grass_lush', sub: 'dirt', deep: 'stone', flat: [[0.66, 1]], deco: [{ kind: 'jungle', dens: 0.25, gap: 9, zone: [0, 0.45] }, { kind: 'fern', dens: 0.4 }, { kind: 'bush', dens: 0.2 }, { kind: 'grass', dens: 0.6 }, { kind: 'flower:orange', dens: 0.08 }] },
    ],
    particles: [{ type: 'leaf', n: 26, color: '#5fa03a' }, { type: 'dust', n: 26, color: '#f4ffd8' }, { type: 'butterfly', n: 4 }],
    shafts: { color: '#fff8d0', alpha: 0.12 },
  },
  {
    id: 'bamboo',
    name: 'Бамбуковый лес',
    mood: 'day',
    sky: ['#9fd0a0', '#c4e6b8', '#e6f4d6', '#f2f9e8'],
    horizon: 0.7,
    fog: '#d6eac4',
    sun: { x: 0.68, y: 0.2, size: 14, color: '#fffff0', glow: '#f8ffe0', halo: 0.3 },
    layers: [
      { k: 'ridge', base: 0.48, amp: 0.1, freq: 0.05, block: 4, color: '#8db89a', top: '#a2c8ac', seed: 71, depth: 0.05, jag: 0.03, fogFoot: 0.85 },
      { k: 'ridge', base: 0.3, amp: 0.04, freq: 0.08, block: 4, color: '#7aa870', top: '#8cb880', seed: 73, depth: 0.12, trees: { color: '#6a9a5e', kind: 'bamboo', dens: 0.8 }, fogFoot: 0.6 },
      { k: 'terrain', base: 0.2, amp: 0.04, freq: 0.08, block: 8, seed: 75, depth: 0.26, haze: 0.35, top: 'grass_lush', sub: 'dirt', deep: 'stone', deco: [{ kind: 'bamboo', dens: 0.7, gap: 1 }, { kind: 'fern', dens: 0.3 }] },
      { k: 'terrain', base: 0.1, amp: 0.025, freq: 0.1, block: 16, seed: 77, depth: 0.5, top: 'grass_lush', sub: 'dirt', deep: 'stone', flat: [[0.66, 1]], deco: [{ kind: 'bamboo', dens: 0.55, gap: 2, zone: [0, 0.6] }, { kind: 'fern', dens: 0.35 }, { kind: 'grass', dens: 0.6 }] },
    ],
    particles: [{ type: 'leaf', n: 22, color: '#7ab04a' }, { type: 'dust', n: 30, color: '#ffffe0' }],
    shafts: { color: '#fffbe0', alpha: 0.16 },
  },
  {
    id: 'sky',
    name: 'Небесные острова',
    mood: 'day',
    home: true,
    sky: ['#2a72da', '#4f97ec', '#9ccbf7', '#e4f2ff'],
    horizon: 0.8,
    fog: '#d6e9fa',
    sun: { x: 0.78, y: 0.14, size: 18, color: '#ffffff', glow: '#fff8d8', halo: 0.26, rays: true },
    clouds: [C(0.3, 0.06, 0, '#ffffff', '#dbe8f4', 0.7, 1.5, 3, 0.45, 13), C(0.86, 0.1, 1, '#ffffff', '#d8e6f2', 1, 3, 6, 0.95, 17), C(0.94, 0.06, 3, '#ffffff', '#e2edf6', 1, 6, 10, 1, 19)],
    layers: [
      { k: 'islands', block: 4, seed: 81, depth: 0.08, top: 'grass', sub: 'dirt', deep: 'stone', haze: 0.45, items: [{ x: 0.2, y: 0.42, w: 14, trees: 2 }, { x: 0.62, y: 0.36, w: 18, trees: 3 }, { x: 0.9, y: 0.48, w: 10 }] },
      { k: 'islands', block: 8, seed: 83, depth: 0.22, top: 'grass', sub: 'dirt', deep: 'stone', haze: 0.18, items: [{ x: 0.42, y: 0.5, w: 14, fall: true, tree: 'oak', trees: 2 }, { x: 0.78, y: 0.32, w: 9, tree: 'birch', trees: 1 }] },
      { k: 'islands', block: 16, seed: 85, depth: 0.5, top: 'grass', sub: 'dirt', deep: 'stone', items: [{ x: 0.83, y: 0.86, w: 14, fall: true, tree: 'oak', trees: 1 }] },
    ],
    particles: [{ type: 'bird', n: 4 }, { type: 'dust', n: 20, color: '#ffffff' }],
  },
  {
    id: 'sunset-sea',
    name: 'Закат над морем',
    mood: 'day',
    home: true,
    sky: ['#232552', '#583f86', '#c76078', '#f59060', '#ffcf8c'],
    horizon: 0.62,
    fog: '#ef9e72',
    sun: { x: 0.5, y: 0.44, size: 30, color: '#fff2c4', glow: '#ff9850', halo: 0.5 },
    clouds: [C(0.16, 0.1, 0, '#f7a88c', '#b0607e', 0.9, 2, 4, 0.5, 21), C(0.34, 0.06, 0, '#ffc49a', '#d07a80', 0.85, 3, 3, 0.4, 23)],
    sea: { top: 0.38, colors: ['#e08a6a', '#20214a'], glint: '#ffe2a8', at: 1, reflect: true },
    layers: [
      { k: 'ridge', base: 0.405, amp: 0.012, freq: 0.06, block: 4, color: '#5a3d6e', top: '#6e4a7c', seed: 91, depth: 0.05, peaks: [{ x: 0.1, w: 0.12, h: 0.035 }, { x: 0.61, w: 0.07, h: 0.07 }], fogFoot: 0.35, builds: [{ kind: 'lighthouse', x: 0.598, w: 3, h: 11 }] },
      { k: 'terrain', base: 0.05, amp: 0.01, freq: 0.1, block: 16, seed: 95, depth: 0.5, top: 'sand', sub: 'sand', deep: 'sandstone', flat: [[0.6, 1, 0.02]], peaks: [{ x: 0.95, w: 0.2, h: 0.06 }], deco: [{ kind: 'grass:dry', dens: 0.2, zone: [0.7, 1] }, { kind: 'deadbush', dens: 0.1 }], tint: ['#5a3050', 0.3] },
    ],
    particles: [{ type: 'bird', n: 4 }],
  },
  {
    id: 'village',
    name: 'Деревня на закате',
    mood: 'day',
    home: true,
    sky: ['#34407e', '#7c5492', '#e2826a', '#ffc07c'],
    horizon: 0.64,
    fog: '#eea27e',
    sun: { x: 0.5, y: 0.4, size: 24, color: '#ffe8b0', glow: '#ff9850', halo: 0.45, rays: true },
    clouds: [C(0.18, 0.08, 0, '#f6b49c', '#a86082', 0.85, 2, 4, 0.45, 25)],
    layers: [
      { k: 'ridge', base: 0.42, amp: 0.05, freq: 0.05, block: 4, color: '#8a587a', top: '#9e6a88', seed: 101, depth: 0.06, fogFoot: 0.55 },
      { k: 'ridge', base: 0.32, amp: 0.04, freq: 0.08, block: 4, color: '#5e3f5c', top: '#6e4a68', seed: 103, depth: 0.13, trees: { color: '#4e344c', kind: 'round', dens: 0.45 }, fogFoot: 0.4 },
      { k: 'terrain', base: 0.2, amp: 0.035, freq: 0.07, block: 8, seed: 105, depth: 0.27, haze: 0.22, top: 'grass', sub: 'dirt', deep: 'stone', builds: [{ kind: 'house', x: 0.42, w: 7, h: 4 }, { kind: 'house', x: 0.56, w: 9, h: 5, roof: 'planks_dark' }, { kind: 'farm', x: 0.72, w: 10 }, { kind: 'farm', x: 0.24, w: 8 }], deco: [{ kind: 'oak', dens: 0.22, gap: 6 }, { kind: 'grass', dens: 0.5 }], tint: ['#5a2a40', 0.12] },
      { k: 'terrain', base: 0.1, amp: 0.02, freq: 0.1, block: 16, seed: 107, depth: 0.5, top: 'grass', sub: 'dirt', deep: 'stone', topAlt: { mat: 'path', p: 0.12 }, flat: [[0.62, 1]], deco: [{ kind: 'oak', dens: 0.14, gap: 8, zone: [0, 0.5] }, { kind: 'grass', dens: 0.7, per: 2 }, { kind: 'pumpkin:lit', dens: 0.05 }, { kind: 'lantern', dens: 0.04 }, { kind: 'flower:orange', dens: 0.1 }, { kind: 'flower:yellow', dens: 0.1 }], tint: ['#5a2a40', 0.18] },
    ],
    particles: [{ type: 'firefly', n: 12 }, { type: 'bird', n: 3 }],
  },

  /* ------------------------------------------------ ночь ------------------------------------------------ */
  {
    id: 'camp',
    name: 'Ночной привал',
    mood: 'night',
    home: true,
    sky: ['#04060e', '#0a1226', '#152446', '#243656'],
    horizon: 0.66,
    fog: '#18233e',
    sun: { x: 0.72, y: 0.18, size: 14, color: '#eef3ff', glow: '#9fb6ff', moon: true, halo: 0.22 },
    stars: 0.85,
    shooting: true,
    layers: [
      { k: 'ridge', base: 0.42, amp: 0.08, freq: 0.05, block: 4, color: '#121a30', top: '#1a2440', cap: '#45577a', capDepth: 1.5, capMin: 0.5, seed: 111, depth: 0.06, fogFoot: 0.4 },
      { k: 'ridge', base: 0.3, amp: 0.05, freq: 0.08, block: 4, color: '#0b1222', top: '#101a2e', seed: 113, depth: 0.14, trees: { color: '#080e1a', kind: 'spruce', dens: 0.7 }, fogFoot: 0.25 },
      { k: 'terrain', base: 0.1, amp: 0.02, freq: 0.1, block: 16, seed: 115, depth: 0.5, top: 'grass', sub: 'dirt', deep: 'stone', flat: [[0.4, 1]], builds: [{ kind: 'tent', x: 0.52, w: 11 }], deco: [{ kind: 'spruce', dens: 0.22, gap: 6, zone: [0, 0.38] }, { kind: 'grass', dens: 0.6 }, { kind: 'mushroom:brown', dens: 0.05 }], tint: ['#0a1428', 0.55] },
    ],
    particles: [{ type: 'firefly', n: 22 }],
  },
  {
    id: 'night',
    name: 'Лунная крепость',
    mood: 'night',
    home: true,
    sky: ['#03050e', '#08102c', '#16265a', '#2a3c70'],
    horizon: 0.66,
    fog: '#1e2c58',
    sun: { x: 0.68, y: 0.2, size: 22, color: '#eef4ff', glow: '#aac0ff', moon: true, halo: 0.32 },
    stars: 1,
    shooting: true,
    clouds: [C(0.3, 0.06, 0, '#3a4c80', '#22305a', 0.65, 1.4, 4, 0.35, 27)],
    layers: [
      { k: 'ridge', base: 0.4, amp: 0.06, freq: 0.05, block: 4, color: '#141e44', top: '#1c2852', seed: 121, depth: 0.06, fogFoot: 0.35 },
      { k: 'terrain', base: 0.2, amp: 0.04, freq: 0.07, block: 8, seed: 123, depth: 0.22, haze: 0.15, top: 'grass', sub: 'dirt', deep: 'stone', peaks: [{ x: 0.6, w: 0.16, h: 0.12 }], builds: [{ kind: 'castle', x: 0.5, w: 17, h: 10 }], deco: [{ kind: 'spruce', dens: 0.3, gap: 4 }], tint: ['#0c1638', 0.5] },
      { k: 'terrain', base: 0.1, amp: 0.02, freq: 0.1, block: 16, seed: 125, depth: 0.5, top: 'grass', sub: 'dirt', deep: 'stone', flat: [[0.62, 1]], deco: [{ kind: 'spruce', dens: 0.2, gap: 7, zone: [0, 0.5] }, { kind: 'grass', dens: 0.6 }, { kind: 'flower:blue', dens: 0.08 }], tint: ['#081030', 0.62] },
    ],
    particles: [{ type: 'firefly', n: 10, color: '#c8e0ff' }],
  },
  {
    id: 'aurora',
    name: 'Северное сияние',
    mood: 'night',
    home: true,
    sky: ['#02070f', '#051426', '#0b233c', '#14304a'],
    horizon: 0.64,
    fog: '#10283e',
    stars: 1,
    shooting: true,
    aurora: { colors: ['#38ffa8', '#9a5cff'], y: 0.08, h: 0.42 },
    sea: { top: 0.2, colors: ['#0e2a40', '#050f1c'], at: 2, reflect: true },
    layers: [
      { k: 'ridge', base: 0.4, amp: 0.09, freq: 0.05, block: 4, color: '#14243a', top: '#1c3048', cap: '#9fb8d2', capDepth: 2.5, capMin: 0.45, seed: 131, depth: 0.05, peaks: [{ x: 0.6, w: 0.18, h: 0.1 }], fogFoot: 0.35 },
      { k: 'ridge', base: 0.27, amp: 0.04, freq: 0.08, block: 4, color: '#08121e', top: '#0c1826', seed: 133, depth: 0.12, trees: { color: '#050c16', kind: 'spruce', dens: 0.7, snow: '#506a86' }, fogFoot: 0.2 },
      { k: 'terrain', base: 0.06, amp: 0.02, freq: 0.1, block: 16, seed: 135, depth: 0.5, top: 'snow_grass', sub: 'dirt', deep: 'stone', peaks: [{ x: 0.0, w: 0.18, h: 0.08 }, { x: 1.0, w: 0.3, h: 0.08 }], deco: [{ kind: 'spruce_snow', dens: 0.25, gap: 6, zone: [0, 0.15] }], tint: ['#06142a', 0.55] },
    ],
    particles: [{ type: 'snow', n: 40 }],
  },
  {
    id: 'swamp',
    name: 'Туманное болото',
    mood: 'night',
    sky: ['#142424', '#263f3a', '#4c6a50', '#7a9060'],
    horizon: 0.68,
    fog: '#5f7a5a',
    sun: { x: 0.28, y: 0.26, size: 14, color: '#f0ffe0', glow: '#c0e0a0', moon: true, halo: 0.25 },
    stars: 0.3,
    layers: [
      { k: 'ridge', base: 0.38, amp: 0.04, freq: 0.06, block: 4, color: '#34483a', top: '#3e5444', seed: 141, depth: 0.06, trees: { color: '#2a3c30', kind: 'round', dens: 0.7 }, fogFoot: 0.7 },
      { k: 'terrain', base: 0.18, amp: 0.05, freq: 0.08, block: 8, seed: 143, depth: 0.24, haze: 0.4, top: 'grass_dry', sub: 'dirt', deep: 'stone', lake: { level: 0.17, mat: 'water', bed: 'clay', lily: 0.3 }, deco: [{ kind: 'mangrove', dens: 0.35, gap: 6 }], builds: [{ kind: 'hut', x: 0.58, w: 7 }] },
      { k: 'terrain', base: 0.1, amp: 0.03, freq: 0.1, block: 16, seed: 145, depth: 0.5, top: 'grass_dry', sub: 'dirt', deep: 'stone', lake: { level: 0.09, mat: 'water', bed: 'clay', lily: 0.35 }, flat: [[0.66, 1, 0.02]], deco: [{ kind: 'mangrove', dens: 0.2, gap: 8, zone: [0, 0.5] }, { kind: 'grass:dry', dens: 0.6 }, { kind: 'mushroom:brown', dens: 0.08 }, { kind: 'cane', dens: 0.06 }], tint: ['#0e1a14', 0.35] },
    ],
    particles: [{ type: 'firefly', n: 40, color: '#d8ff80' }],
    grade: { color: '#6f8f6a', alpha: 0.08, mode: 'screen' },
  },
  {
    id: 'neon',
    name: 'Неоновый город',
    mood: 'night',
    home: true,
    sky: ['#04030c', '#120a28', '#2a0f48', '#4c1a5c'],
    horizon: 0.7,
    fog: '#3a1a5a',
    stars: 0.25,
    layers: [
      { k: 'city', block: 4, seed: 151, depth: 0.06, minW: 3, maxW: 7, minH: 0.3, maxH: 0.7, lit: 0.45, haze: 0.45 },
      { k: 'city', block: 8, seed: 153, depth: 0.18, minW: 3, maxW: 6, minH: 0.22, maxH: 0.55, lit: 0.4, signs: true, haze: 0.15 },
      { k: 'terrain', base: 0.07, amp: 0, freq: 0.1, block: 16, seed: 155, depth: 0.5, top: 'concrete_gray', sub: 'concrete_black', deep: 'concrete_black', subDepth: 1, deco: [{ kind: 'lantern', dens: 0.06 }], tint: ['#1a0a30', 0.3] },
    ],
    particles: [{ type: 'rain', n: 160 }],
    grade: { color: '#ff40c0', alpha: 0.05, mode: 'screen' },
  },

  /* ------------------------------------------------ магия ------------------------------------------------ */
  {
    id: 'mushroom',
    name: 'Грибной остров',
    mood: 'magic',
    sky: ['#241e4a', '#523c78', '#b8749a', '#f0b28a'],
    horizon: 0.62,
    fog: '#c48ea8',
    sun: { x: 0.6, y: 0.44, size: 22, color: '#ffe0b0', glow: '#ff9a7a', halo: 0.42 },
    clouds: [C(0.18, 0.08, 0, '#d89ab0', '#7a5088', 0.8, 1.5, 4, 0.4, 29)],
    sea: { top: 0.36, colors: ['#9a6a9a', '#221c48'], glint: '#ffd0a8', at: 1, reflect: true },
    layers: [
      { k: 'ridge', base: 0.39, amp: 0.02, freq: 0.08, block: 4, color: '#5a4478', top: '#6a5288', seed: 161, depth: 0.05, peaks: [{ x: 0.22, w: 0.08, h: 0.04 }], fogFoot: 0.3, trees: { color: '#4a3868', kind: 'mush', dens: 0.3 } },
      { k: 'terrain', base: -0.06, amp: 0.02, freq: 0.1, block: 8, seed: 163, depth: 0.22, haze: 0.1, top: 'mycelium', sub: 'dirt', deep: 'stone', peaks: [{ x: 0.56, w: 0.3, h: 0.3 }], decoAbove: 0.13, deco: [{ kind: 'mush_red', dens: 0.35, gap: 6 }, { kind: 'mush_brown', dens: 0.25, gap: 6 }, { kind: 'mushroom:red', dens: 0.25 }, { kind: 'mushroom:brown', dens: 0.2 }], tint: ['#3a2050', 0.15] },
      { k: 'terrain', base: -0.08, amp: 0.02, freq: 0.1, block: 16, seed: 165, depth: 0.5, top: 'mycelium', sub: 'dirt', deep: 'stone', peaks: [{ x: 1.0, w: 0.32, h: 0.2 }], decoAbove: 0.04, deco: [{ kind: 'mushroom:red', dens: 0.2 }, { kind: 'mushroom:brown', dens: 0.2 }], tint: ['#3a2050', 0.25] },
    ],
    particles: [{ type: 'spore', n: 50, color: '#f0c8ff' }],
  },
  {
    id: 'reef',
    name: 'Коралловый риф',
    mood: 'magic',
    sky: ['#46c2dc', '#1f86b4', '#0f5288', '#0a2c58'],
    horizon: 1,
    fog: '#1a6a98',
    layers: [
      { k: 'ridge', base: 0.4, amp: 0.08, freq: 0.06, block: 4, color: '#145680', top: '#1a6690', seed: 171, depth: 0.06, jag: 0.03, fogFoot: 0.5 },
      { k: 'terrain', base: 0.2, amp: 0.06, freq: 0.08, block: 8, seed: 173, depth: 0.22, haze: 0.4, top: 'sand', sub: 'sand', deep: 'sandstone', topAlt: { mat: 'prismarine', p: 0.15 }, deco: [{ kind: 'kelp', dens: 0.35 }, { kind: 'coral:pink', dens: 0.2 }, { kind: 'coral:yellow', dens: 0.2 }, { kind: 'seagrass', dens: 0.4 }] },
      { k: 'terrain', base: 0.1, amp: 0.03, freq: 0.1, block: 16, seed: 175, depth: 0.5, top: 'sand', sub: 'sand', deep: 'sandstone', topAlt: { mat: 'coral_blue', p: 0.1 }, flat: [[0.66, 1]], deco: [{ kind: 'kelp', dens: 0.18, zone: [0, 0.6] }, { kind: 'coral:pink', dens: 0.2 }, { kind: 'coral:yellow', dens: 0.16 }, { kind: 'coral:blue', dens: 0.16 }, { kind: 'coral:red', dens: 0.12 }, { kind: 'coral:purple', dens: 0.12 }, { kind: 'seagrass', dens: 0.5 }] },
    ],
    particles: [{ type: 'bubble', n: 40 }, { type: 'fish', n: 14 }],
    shafts: { color: '#c8f8ff', alpha: 0.18 },
    grade: { color: '#0a4a7a', alpha: 0.12, mode: 'multiply' },
  },
  {
    id: 'nether',
    name: 'Нижний мир',
    mood: 'magic',
    home: true,
    sky: ['#160404', '#320a08', '#621a0e', '#a03e18'],
    horizon: 0.72,
    fog: '#7e2812',
    sea: { top: 0.19, colors: ['#ff9a28', '#c8380a'], glint: '#ffe890', at: 3, lava: true },
    layers: [
      { k: 'cave', block: 8, seed: 181, depth: 0.1, base: 0.1, amp: 0.05, freq: 0.09, edge: 'netherrack', sub: 'netherrack', deep: 'netherrack', drip: 0.15, dripColor: '#5a2422', lichen: 0.18, lichenColor: '#ffd070' },
      { k: 'ridge', base: 0.4, amp: 0.08, freq: 0.06, block: 4, color: '#4a120c', top: '#5a1a10', seed: 183, depth: 0.08, jag: 0.06, fogFoot: 0.55, builds: [{ kind: 'bridge', x: 0.12, w: 60, h: 5 }] },
      { k: 'ridge', base: 0.28, amp: 0.05, freq: 0.07, block: 4, color: '#2e0a08', top: '#3e0e0a', seed: 185, depth: 0.16, trees: { color: '#5a0a12', kind: 'mush', dens: 0.4 }, fogFoot: 0.3 },
      { k: 'terrain', base: 0.12, amp: 0.03, freq: 0.1, block: 16, seed: 187, depth: 0.5, top: 'crimson_nylium', sub: 'netherrack', deep: 'netherrack', ores: ['magma', 'soul_sand'], peaks: [{ x: 0.0, w: 0.35, h: 0.06 }], flat: [[0.62, 1]], builds: [{ kind: 'portal', x: 0.46, w: 4 }], deco: [{ kind: 'crimson', dens: 0.25, gap: 7, zone: [0, 0.4] }, { kind: 'roots:crimson', dens: 0.5 }, { kind: 'mushroom:red', dens: 0.06 }] },
    ],
    particles: [{ type: 'ash', n: 70 }, { type: 'ember', n: 26 }, { type: 'spore', n: 22, color: '#ff4a3a' }],
    grade: { color: '#ff6020', alpha: 0.06, mode: 'screen' },
  },
  {
    id: 'end',
    name: 'Острова Края',
    mood: 'magic',
    home: true,
    sky: ['#040209', '#0c071c', '#190f34', '#271946'],
    horizon: 0.7,
    fog: '#281a46',
    stars: 0.7,
    layers: [
      { k: 'ridge', base: 0.34, amp: 0.03, freq: 0.07, block: 4, color: '#3a2c54', top: '#4a3a64', seed: 191, depth: 0.05, fogFoot: 0.4, builds: [{ kind: 'endcity', x: 0.66, w: 7 }, { kind: 'endcity', x: 0.3, w: 7 }] },
      { k: 'terrain', base: 0.2, amp: 0.03, freq: 0.08, block: 8, seed: 193, depth: 0.2, haze: 0.25, top: 'end_stone', sub: 'end_stone', deep: 'end_stone', builds: [{ kind: 'pillars', x: 0.2, w: 60, n: 6 }], deco: [{ kind: 'chorus', dens: 0.2, gap: 5 }] },
      { k: 'terrain', base: 0.1, amp: 0.03, freq: 0.1, block: 16, seed: 195, depth: 0.5, top: 'end_stone', sub: 'end_stone', deep: 'obsidian', subDepth: 2, flat: [[0.62, 1]], deco: [{ kind: 'chorus', dens: 0.2, gap: 6, zone: [0, 0.5] }, { kind: 'endrod', dens: 0.04 }] },
    ],
    particles: [{ type: 'portal', n: 70 }],
  },
  {
    id: 'deep-dark',
    name: 'Глубокая тьма',
    mood: 'night',
    sky: ['#010305', '#03080c', '#061018', '#08161f'],
    horizon: 1,
    fog: '#0a1a24',
    layers: [
      { k: 'cave', block: 8, seed: 201, depth: 0.1, base: 0.14, amp: 0.05, freq: 0.08, edge: 'sculk', sub: 'deepslate', deep: 'deepslate', drip: 0.2, dripColor: '#2a2a30', lichen: 0.12, lichenColor: '#7af0e0' },
      { k: 'ridge', base: 0.42, amp: 0.06, freq: 0.06, block: 4, color: '#0b151c', top: '#0f1c24', seed: 203, depth: 0.06, fogFoot: 0.3 },
      { k: 'terrain', base: 0.2, amp: 0.02, freq: 0.08, block: 8, seed: 205, depth: 0.22, haze: 0.3, top: 'sculk_deep', sub: 'deepslate', deep: 'deepslate', builds: [{ kind: 'ancient', x: 0.44, w: 15, h: 11 }], deco: [{ kind: 'sensor', dens: 0.1 }] },
      { k: 'terrain', base: 0.1, amp: 0.02, freq: 0.1, block: 16, seed: 207, depth: 0.5, top: 'sculk_deep', sub: 'deepslate', deep: 'deepslate', flat: [[0.62, 1]], deco: [{ kind: 'sensor', dens: 0.1 }, { kind: 'soul_lantern', dens: 0.04 }] },
    ],
    particles: [{ type: 'sculk', n: 40 }],
  },
  {
    id: 'amethyst',
    name: 'Аметистовая жеода',
    mood: 'magic',
    sky: ['#09051a', '#170c30', '#21123e', '#12081f'],
    horizon: 1,
    fog: '#2a1648',
    layers: [
      { k: 'cave', block: 8, seed: 211, depth: 0.1, base: 0.16, amp: 0.06, freq: 0.09, edge: 'amethyst', sub: 'calcite', deep: 'smooth_basalt', drip: 0.35, dripColor: '#9a7ad8', dripGlow: true },
      { k: 'ridge', base: 0.44, amp: 0.06, freq: 0.07, block: 4, color: '#2a1850', top: '#3a2266', seed: 213, depth: 0.06, fogFoot: 0.4 },
      { k: 'terrain', base: 0.2, amp: 0.05, freq: 0.08, block: 8, seed: 215, depth: 0.22, haze: 0.3, top: 'amethyst', sub: 'calcite', deep: 'smooth_basalt', subDepth: 1, deco: [{ kind: 'amethyst', dens: 0.3 }] },
      { k: 'terrain', base: 0.1, amp: 0.03, freq: 0.1, block: 16, seed: 217, depth: 0.5, top: 'amethyst', sub: 'calcite', deep: 'smooth_basalt', subDepth: 1, flat: [[0.62, 1]], deco: [{ kind: 'amethyst', dens: 0.35 }] },
    ],
    particles: [{ type: 'sparkle', n: 50, color: '#e0c8ff' }],
  },
  {
    id: 'volcano',
    name: 'Вулкан',
    mood: 'magic',
    sky: ['#0c0404', '#2a0c08', '#5a1a0e', '#8a3216'],
    horizon: 0.7,
    fog: '#5c2214',
    sea: { top: 0.14, colors: ['#ff8a20', '#b8300a'], glint: '#ffe890', at: 2, lava: true },
    layers: [
      { k: 'ridge', base: 0.24, amp: 0.03, freq: 0.06, block: 4, color: '#24120f', top: '#341a14', seed: 221, depth: 0.05, peaks: [{ x: 0.58, w: 0.32, h: 0.4 }], fogFoot: 0.4, cap: '#ff7a1a', capDepth: 1, capMin: 0.25 },
      { k: 'terrain', base: 0.16, amp: 0.04, freq: 0.08, block: 8, seed: 223, depth: 0.2, haze: 0.2, top: 'basalt', sub: 'blackstone', deep: 'blackstone', topAlt: { mat: 'magma', p: 0.2 }, falls: [{ x: 0.55, w: 1, mat: 'lava', from: 'ground', h: 0.25 }] },
      { k: 'terrain', base: 0.09, amp: 0.03, freq: 0.1, block: 16, seed: 225, depth: 0.5, top: 'blackstone', sub: 'basalt', deep: 'blackstone', topAlt: { mat: 'magma', p: 0.25 }, flat: [[0.62, 1]], deco: [{ kind: 'deadbush', dens: 0.08 }] },
    ],
    particles: [{ type: 'ash', n: 80 }, { type: 'ember', n: 40 }],
    grade: { color: '#ff5010', alpha: 0.07, mode: 'screen' },
  },
  {
    id: 'studio',
    name: 'Обсидиановая студия',
    mood: 'night',
    sky: ['#0d0c12', '#15131c', '#1b1824', '#100e14'],
    horizon: 1,
    fog: '#1c1826',
    layers: [
      { k: 'ridge', base: 0.34, amp: 0, freq: 0.1, block: 8, color: '#17141e', top: '#1d1a26', seed: 231, depth: 0.06, fogFoot: 0.2, builds: [{ kind: 'pillars', x: 0.02, w: 120, n: 4 }] },
      { k: 'terrain', base: 0.1, amp: 0, freq: 0.1, block: 16, seed: 233, depth: 0.4, top: 'obsidian', sub: 'obsidian', deep: 'obsidian', deco: [{ kind: 'endrod', dens: 0.03 }] },
    ],
    particles: [{ type: 'dust', n: 30, color: '#b8a8ff' }],
    shafts: { color: '#c8b8ff', alpha: 0.08 },
  },
];

export const SCENE_BY_ID: Record<string, SceneSpec> = Object.fromEntries(SCENE_LIST.map((s) => [s.id, s]));

/** Готовые фоны главного экрана — лучшие сцены, в порядке показа. */
export const HOME_SCENES = SCENE_LIST.filter((s) => s.home);

/**
 * Готовые картинки/видео (например, скриншоты владельца). Положить файл в app/public/backgrounds/
 * и добавить строку: { id: 'photo-…', name: '…', src: '/backgrounds/….webp', kind: 'image' | 'video', poster?: '…' }.
 */
export interface PhotoBg {
  id: string;
  name: string;
  src: string;
  kind: 'image' | 'video';
  poster?: string;
}
export const PHOTO_LIST: PhotoBg[] = [];

/** id сцены Мастерской (поле m вещи «Фон») → сцена движка. Старые m сохранены. */
export const WORKSHOP_SCENE: Record<string, string> = { deepdark: 'deep-dark', geode: 'amethyst' };
export function sceneForWorkshop(m: string | null | undefined): SceneSpec {
  const id = m ? (WORKSHOP_SCENE[m] ?? m) : 'studio';
  return SCENE_BY_ID[id] ?? SCENE_BY_ID.studio;
}
