// Цвета иконок (22.11, L2b). Одна световая логика на весь набор: заливка делится по диагонали
// на три полосы — блик сверху-слева, основной цвет, тень снизу-справа (жёсткие границы, как пиксели);
// контур — основной цвет чуть светлее, детали — второй цвет. Насыщенность общая: цвета взяты
// из одной «полки» (не кислотные, под тёмный фон #06070A), ни одного чистого #f00/#0f0.
import type { IconName } from './icons';

/** [основной, второй?, контур?] */
export type Pal = readonly [main: string, accent?: string, outline?: string];

// Общие оттенки набора
const GOLD = '#f5c451';
const WOOD = '#b77a45';
const STEEL = '#aab4c6';
const SKY = '#5ab8f5';
const LEAF = '#6cd08a';
const ROSE = '#f0606e';
const AMETHYST = '#b39cff';
const EMBER = '#f5893d';
const BONE = '#eadfc8';
const CREAM = '#efe2c2';
const FROST = '#bfe3ff';
const INK = '#2a2233';

export const PALETTE: Record<IconName, Pal> = {
  home: [EMBER, WOOD],
  packs: [AMETHYST, GOLD],
  library: [WOOD, SKY],
  worlds: [SKY, LEAF],
  friends: [LEAF, EMBER],
  search: [FROST],
  quest: [ROSE, GOLD],
  bell: [GOLD],
  bellOff: [STEEL],
  coin: [GOLD, '#8a5a14'],
  ai: [SKY, AMETHYST],
  user: [FROST],
  settings: [STEEL, GOLD],
  play: [LEAF],
  pause: [GOLD],
  stop: [ROSE],
  download: [SKY],
  check: [LEAF],
  x: [STEEL],
  back: [STEEL],
  next: [STEEL],
  down: [STEEL],
  up: [STEEL],
  plus: [LEAF],
  minus: [STEEL],
  more: [STEEL],
  folder: [GOLD],
  trash: [ROSE],
  wrench: [STEEL],
  refresh: [SKY],
  share: [AMETHYST],
  copy: [FROST],
  clock: [GOLD, '#5a3a10'],
  cpu: [LEAF, STEEL],
  memory: [LEAF, GOLD],
  shield: [SKY],
  filter: [AMETHYST],
  list: [STEEL, AMETHYST],
  grid: [STEEL],
  sun: [GOLD, EMBER],
  moon: ['#f2dc8c'],
  volume: [FROST, SKY],
  mute: [STEEL, ROSE],
  mic: [STEEL, LEAF],
  micOff: [STEEL, ROSE],
  music: ['#f07ac0', AMETHYST],
  bolt: ['#ffd447'],
  message: [SKY],
  phone: [LEAF],
  flag: [ROSE, CREAM],
  userPlus: [FROST, LEAF],
  link: [FROST],
  server: [STEEL, LEAF],
  cloud: [FROST],
  monitor: [SKY, STEEL],
  lock: [GOLD, STEEL],
  mail: [CREAM, ROSE],
  key: [GOLD],
  logout: [ROSE],
  swap: [SKY],
  history: [AMETHYST],
  camera: [STEEL, SKY],
  layers: [SKY, AMETHYST],
  sliders: [STEEL, EMBER],
  info: [SKY],
  alert: ['#f7a541', '#3a2208'],
  star: ['#ffd447'],
  heart: [ROSE],
  gamepad: [AMETHYST, ROSE],
  puzzle: [LEAF],
  image: [LEAF, GOLD, SKY],
  external: [STEEL],
  arrow: [STEEL],
  send: [SKY],
  terminal: [LEAF, LEAF],
  palette: ['#e9bf86', ROSE],
  eye: [FROST, '#24324e'],
  keyboard: [STEEL],
  cube: [AMETHYST],
  fire: [EMBER, '#ffd447'],
  trophy: [GOLD, WOOD],
  shirt: [SKY],
  sparkles: [GOLD, AMETHYST],
  hdd: [STEEL, LEAF],
  globe: [SKY],
  ticket: ['#f28fc8', CREAM],
  bug: ['#8acd5e', ROSE],
  translate: [SKY],
  upload: [SKY],
  dnd: [ROSE],
  sleep: [AMETHYST],
  vord: [SKY, '#eaf6ff'],
  fullscreen: [STEEL],
  fullscreenExit: [STEEL],
  windowed: [STEEL],
  undo: [STEEL],
  gauge: ['#5fd6bc', ROSE],
  wand: [AMETHYST, GOLD],
  party: [LEAF, EMBER],
  bag: [EMBER],
  snow: [FROST],
  gift: [ROSE, GOLD],
  crown: [GOLD, ROSE],
  hat: [AMETHYST],
  cape: [ROSE],
  wings: ['#e6f0ff'],
  pet: [EMBER, WOOD],
  aura: [GOLD, AMETHYST],
  dance: ['#f07ac0'],
  crop: [STEEL],
  zoomIn: [FROST],
  zoomOut: [FROST],
  receipt: [CREAM, STEEL],
  loader: [STEEL],
  // вкладки каталога
  chest: [WOOD, GOLD],
  texture: [LEAF, '#8a5a3c'],
  shader: [EMBER, AMETHYST],
  map: ['#e6cf9c', ROSE],
  plug: [STEEL, GOLD],
  // загрузчики — в их фирменных тонах
  forge: ['#7f8aa0', EMBER],
  neoforge: ['#f2793a', GOLD],
  fabric: ['#dbc9a3', '#8d6b48'],
  quilt: ['#9a7cf0', '#d9ccff'],
  // жанры
  sword: ['#cdd6e4', WOOD],
  pickaxe: ['#6fdbe0', WOOD],
  mug: [WOOD, '#eef4ff'],
  skull: [BONE, INK],
  island: [LEAF, '#8a5a3c'],
  pokeball: [ROSE, '#f2f2f2', '#8c3a44'],
};

/** Служебные значки — по умолчанию моно: стрелки, шевроны, крестик, галочка, плюс/минус. */
export const MONO_BY_DEFAULT: ReadonlySet<IconName> = new Set<IconName>([
  'x', 'check', 'back', 'next', 'down', 'up', 'plus', 'minus', 'more', 'arrow', 'external',
  'fullscreen', 'fullscreenExit', 'windowed', 'loader', 'crop', 'undo',
]);

const hex = (c: string) => [1, 3, 5].map((i) => parseInt(c.slice(i, i + 2), 16));
const toHex = (v: number[]) => '#' + v.map((x) => Math.round(Math.max(0, Math.min(255, x))).toString(16).padStart(2, '0')).join('');
/** Смешать цвет с белым (t > 0) или чёрным (t < 0). */
export function shade(c: string, t: number): string {
  const to = t > 0 ? 255 : 0;
  const k = Math.abs(t);
  return toHex(hex(c).map((x) => x + (to - x) * k));
}

/** Три полосы светотени для заливки: блик, основной, тень. */
export const bands = (c: string): [string, string, string] => [shade(c, 0.22), shade(c, -0.12), shade(c, -0.4)];
