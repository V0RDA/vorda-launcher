// Единый набор иконок VORDA, «полупиксель» (22.11, L2 + L2b — цвет).
// Сетка 24×24, линия 2 px, только целые координаты; углы — под 90° и 45° (как у пиксельных
// предметов Minecraft), скругления заменены срезами, круги — восьмиугольниками,
// точки — квадратными пикселями.
// Части помечены классами — так одна разметка рисуется в двух режимах (Icon.svelte, tone):
//   моно  — всё currentColor, заливки на 30 %, блики скрыты (кнопки с акцентом, служебные значки);
//   цвет  — палитра иконки из palette.ts: контур, заливки с пиксельной светотенью
//           (блик сверху-слева, тень снизу-справа), второй цвет деталей, белые блики.
// Значение — внутренняя разметка <svg>, её вставляет Icon.svelte (статичный словарь — тест R2).
// Свой рисунок на сетке; композиции и метафоры — общепринятые (как в Pixelarticons/Lucide).

/** Контур 2 px — основной цвет. */
const P = (d: string) => `<path d="${d}"/>`;
/** Контур 2 px — второй цвет (рукоять, стрелка, лучи). */
const K = (d: string) => `<path class="k" d="${d}"/>`;
/** Заливка формы основным цветом (в моно — 30 %). */
const T = (d: string) => `<path class="t" d="${d}" fill="currentColor" stroke="none" opacity=".3"/>`;
/** Заливка формы вторым цветом (в моно — 30 %). */
const A = (d: string) => `<path class="a" d="${d}" fill="currentColor" stroke="none" opacity=".3"/>`;
/** Сплошная деталь вторым цветом. */
const S = (d: string) => `<path class="d" d="${d}" fill="currentColor" stroke="none"/>`;
/** Сплошная деталь основным цветом. */
const M = (d: string) => `<path class="m" d="${d}" fill="currentColor" stroke="none"/>`;
/** Белый блик — только в цвете. */
const H = (d: string) => `<path class="h" d="${d}" fill="#fff" stroke="none" opacity="0"/>`;

/** Прямоугольник от левого верхнего угла. */
const sq = (x: number, y: number, w = 2, h = w) => `M${x} ${y}h${w}v${h}h${-w}z`;
/** Прямоугольник со срезанными углами (k — размер среза). */
const box = (x: number, y: number, w: number, h: number, k = 2) =>
  k ? `M${x + k} ${y}h${w - 2 * k}l${k} ${k}v${h - 2 * k}l${-k} ${k}h${2 * k - w}l${-k} ${-k}v${2 * k - h}z` : sq(x, y, w, h);
/** «Пиксельный круг» — восьмиугольник. */
const oct = (cx: number, cy: number, r: number, k = Math.round(r * 0.42)) => box(cx - r, cy - r, 2 * r, 2 * r, k);

// Общие формы
const CUBE = 'M12 3l8 4v10l-8 4-8-4V7z';
const CUBE_EDGES = 'M4 7l8 4 8-4M12 11v10';
const CUBE_TOP = 'M12 3l8 4-8 4-8-4z';
const GLOBE = oct(12, 12, 9) + 'M3 12h18' + box(8, 3, 8, 18, 3);
const BELL = 'M5 18h14M7 18v-6l3-3h4l3 3v6M10 21h4M12 6v3';
const BELL_FILL = 'M7 18v-6l3-3h4l3 3v6z';
const LENS = oct(10, 10, 6);
const ANVIL = 'M3 6h14l3 3h-3v1l-3 3v3h2l1 1v2H7v-2l1-1h2v-3l-3-3V9H5L3 7z';
const SPEAKER = 'M3 9h4l5-5v16l-5-5H3z';
/** Микрофон (голосовой чат, lib/voice). */
const MIC = box(9, 2, 6, 11, 2);
const PLAYER_HEAD = box(8, 3, 8, 8, 1);

export const ICONS = {
  home: T('M5 10l7-7 7 7v11H5z') + A('M10 15h4v6h-4z') + P('M3 12l9-9 9 9M5 10v11h14V10M10 21v-6h4v6') + H(sq(7, 11)),
  packs: T(box(14, 3, 7, 7, 1)) + P(box(3, 3, 7, 7, 1) + box(14, 3, 7, 7, 1) + box(3, 14, 7, 7, 1) + box(14, 14, 7, 7, 1)),
  library: T(sq(10, 7, 4, 12)) + P(sq(4, 4, 4, 15) + sq(10, 7, 4, 12) + sq(16, 5, 4, 14) + 'M4 8h4M16 9h4M2 21h20'),
  worlds: T(oct(12, 12, 9)) + S('M6 7h4v2h2v3H9v2H6zM14 14h4v2h-2v2h-3v-2h1z') + P(GLOBE) + H(sq(6, 5)),
  friends: T(box(4, 5, 7, 7, 1)) + A(box(14, 4, 6, 6, 1)) + P(box(4, 5, 7, 7, 1) + 'M2 21v-2l2-2h7l2 2v2' + box(14, 4, 6, 6, 1) + 'M16 14h3l3 3v3') + H(sq(5, 6)),
  search: T(LENS) + P(LENS + 'M15 15l5 5'),
  quest: T(oct(11, 13, 3)) + P(oct(11, 13, 7) + oct(11, 13, 3)) + K('M11 13l9-9M16 4h4v4'),
  bell: T(BELL_FILL) + P(BELL),
  bellOff: P(BELL + 'M3 3l18 18'),
  coin: T(oct(12, 12, 9)) + P(oct(12, 12, 9)) + K('M10 7v10M10 7h4l2 2v1l-2 2H8M8 15h5') + H(sq(6, 6)),
  // VORDA AI — куб VORDA (как логотип), верхняя грань светится
  ai: T(CUBE_TOP) + P(CUBE + CUBE_EDGES) + S(sq(15, 13, 2, 3)),
  user: T(PLAYER_HEAD) + P(PLAYER_HEAD + 'M4 21v-3l3-3h10l3 3v3'),
  settings: T(oct(12, 12, 6)) + A(sq(10, 10, 4, 4)) + P(oct(12, 12, 6) + sq(10, 10, 4, 4) + 'M12 2v3M12 19v3M2 12h3M19 12h3M5 5l2 2M17 17l2 2M5 19l2-2M17 7l2-2'),
  play: T('M7 4v16l8-8z') + P('M7 4v16l8-8z'),
  pause: T(sq(6, 5, 4, 14) + sq(14, 5, 4, 14)) + P(sq(6, 5, 4, 14) + sq(14, 5, 4, 14)),
  stop: T(sq(6, 6, 12, 12)) + P(sq(6, 6, 12, 12)),
  download: P('M12 3v12M7 10l5 5 5-5M4 20h16'),
  check: P('M4 12l5 5L20 6'),
  x: P('M6 6l12 12M18 6 6 18'),
  back: P('M15 5l-7 7 7 7'),
  next: P('M9 5l7 7-7 7'),
  down: P('M5 9l7 7 7-7'),
  up: P('M5 15l7-7 7 7'),
  plus: P('M12 5v14M5 12h14'),
  minus: P('M5 12h14'),
  more: S(sq(3.5, 10.5, 3) + sq(10.5, 10.5, 3) + sq(17.5, 10.5, 3)),
  folder: T('M3 10h18v10H3z') + P('M3 5h6l2 2h10v13H3zM3 10h18'),
  trash: T('M6 6h12l-1 15H7z') + P('M4 6h16M9 6V3h6v3M6 6l1 15h10l1-15M10 10v7M14 10v7'),
  wrench: T('M17 4h-4l-3 3v4l-6 6v3h3l6-6h4l3-3V7l-3 3-3-3z') + P('M17 4h-4l-3 3v4l-6 6v3h3l6-6h4l3-3V7l-3 3-3-3z'),
  refresh: P('M5 12V9l4-4h6l4 4M19 4v5h-5M19 12v3l-4 4H9l-4-4M5 20v-5h5'),
  share: T(sq(16, 3, 4, 4) + sq(4, 10, 4, 4) + sq(16, 17, 4, 4)) + P(sq(16, 3, 4, 4) + sq(4, 10, 4, 4) + sq(16, 17, 4, 4) + 'M8 11l8-5M8 13l8 5'),
  copy: T(sq(9, 9, 11, 11)) + P(sq(9, 9, 11, 11) + 'M5 15H4V4h11v1'),
  clock: T(oct(12, 12, 9)) + P(oct(12, 12, 9)) + K('M12 7v5l3 3') + H(sq(6, 6)),
  cpu: P(sq(6, 6, 12, 12) + 'M9 2v4M15 2v4M9 18v4M15 18v4M2 9h4M2 15h4M18 9h4M18 15h4') + S(sq(10, 10, 4, 4)),
  memory: P('M3 7h18v9H3zM6 16v3M10 16v3M14 16v3M18 16v3') + S(sq(6, 10, 3, 3) + sq(11, 10, 3, 3) + sq(16, 10, 2, 3)),
  shield: T('M12 3l8 3v6l-2 5-6 4-6-4-2-5V6z') + P('M12 3l8 3v6l-2 5-6 4-6-4-2-5V6z'),
  filter: T('M3 4h18l-6 6v9l-6 2V10z') + P('M3 4h18l-6 6v9l-6 2V10z'),
  list: P('M9 6h12M9 12h12M9 18h12') + S(sq(2.5, 4.5, 3) + sq(2.5, 10.5, 3) + sq(2.5, 16.5, 3)),
  grid: P(sq(3, 3, 7) + sq(14, 3, 7) + sq(3, 14, 7) + sq(14, 14, 7)),
  sun: T(oct(12, 12, 4)) + P(oct(12, 12, 4)) + K('M12 2v3M12 19v3M2 12h3M19 12h3M5 5l2 2M17 17l2 2M5 19l2-2M17 7l2-2') + H(sq(10, 10)),
  moon: T('M15 3H9L4 8v8l5 5h6l4-4h-5l-4-4V8z') + P('M15 3H9L4 8v8l5 5h6l4-4h-5l-4-4V8z') + H(sq(6, 8)),
  volume: T(SPEAKER) + P(SPEAKER) + K('M15 9l1 1v4l-1 1M18 6l2 2v8l-2 2'),
  mute: T(SPEAKER) + P(SPEAKER) + K('M15 9l6 6M21 9l-6 6'),
  mic: T(MIC) + P(MIC) + K('M5 10v2l3 4h8l3-4v-2M12 16v4M8 21h8'),
  micOff: T(MIC) + P(MIC) + K('M5 10v2l3 4h8l3-4v-2M12 16v4M8 21h8M3 3l18 18'),
  music: P('M9 17V4h11v11M9 8h11') + S(sq(4, 15, 5, 5) + sq(15, 13, 5, 5)),
  bolt: T('M14 2L6 13h6l-2 9 8-11h-6z') + P('M14 2L6 13h6l-2 9 8-11h-6z'),
  message: T('M4 4h16l1 1v10l-1 1h-8l-4 4v-4H4l-1-1V5z') + P('M4 4h16l1 1v10l-1 1h-8l-4 4v-4H4l-1-1V5z'),
  phone: T('M4 3h5l2 5-3 2 2 3 1 1 3 2 2-3 5 2v5l-1 1h-3l-5-2-4-3-3-4-2-5V4z') + P('M4 3h5l2 5-3 2 2 3 1 1 3 2 2-3 5 2v5l-1 1h-3l-5-2-4-3-3-4-2-5V4z'),
  flag: T('M5 4h14l-4 4 4 4H5z') + K('M5 22V3') + P('M5 4h14l-4 4 4 4H5'),
  userPlus: T(box(5, 3, 8, 8, 1)) + P(box(5, 3, 8, 8, 1) + 'M2 21v-3l3-3h8l3 3v3') + K('M19 7v4M17 9h4'),
  link: P('M10 8H5l-2 2v4l2 2h5M14 8h5l2 2v4l-2 2h-5M8 12h8'),
  server: T(box(3, 4, 18, 6, 1)) + P(box(3, 4, 18, 6, 1) + box(3, 14, 18, 6, 1) + 'M12 7h5M12 17h5') + S(sq(6, 6) + sq(6, 16)),
  cloud: T('M6 19h12l3-3v-3l-3-3h-1V9l-3-3h-4L7 9v1H6l-3 3v3z') + P('M6 19h12l3-3v-3l-3-3h-1V9l-3-3h-4L7 9v1H6l-3 3v3z'),
  monitor: T(box(3, 4, 18, 12, 1)) + P(box(3, 4, 18, 12, 1) + 'M8 20h8M12 16v4'),
  lock: T(sq(5, 11, 14, 10)) + K('M8 11V7l2-2h4l2 2v4') + P(sq(5, 11, 14, 10)) + S(sq(11, 14, 2, 3)) + H(sq(7, 13)),
  mail: T(sq(3, 5, 18, 14)) + P(sq(3, 5, 18, 14)) + K('M4 6l8 7 8-7'),
  key: T(box(3, 11, 8, 8, 2)) + P(box(3, 11, 8, 8, 2) + 'M10 12l9-9M15 7l3 3M17 5l2 2') + H(sq(5, 13)),
  logout: P('M14 4H4v16h10M10 12h11M17 8l4 4-4 4'),
  swap: P('M4 8h15M15 4l4 4-4 4M20 16H5M9 12l-4 4 4 4'),
  history: P('M3 13v4l4 4h10l4-4V7l-4-4H7L3 7M3 3v4h4M12 8v4l3 3'),
  camera: T('M3 8h4l2-2h6l2 2h4v12H3z') + A(oct(12, 14, 4)) + P('M3 8h4l2-2h6l2 2h4v12H3z' + oct(12, 14, 4)) + H(sq(10, 12)),
  layers: T('M12 4l8 4-8 4-8-4z') + P('M12 4l8 4-8 4-8-4zM4 12l8 4 8-4M4 16l8 4 8-4'),
  sliders: P('M4 6h16M4 12h16M4 18h16') + S(sq(12, 4, 4, 4) + sq(6, 10, 4, 4) + sq(14, 16, 4, 4)),
  info: T(oct(12, 12, 9)) + P(oct(12, 12, 9) + 'M12 11v6') + S(sq(11, 7)),
  alert: T('M12 3l9 17H3z') + P('M12 3l9 17H3z') + K('M12 9v5') + S(sq(11, 16)),
  star: T('M12 2l3 6 7 1-5 5 1 7-6-3-6 3 1-7-5-5 7-1z') + P('M12 2l3 6 7 1-5 5 1 7-6-3-6 3 1-7-5-5 7-1z') + H(sq(10, 9)),
  heart: T('M12 20l-8-8V7l3-3h3l2 2 2-2h3l3 3v5z') + P('M12 20l-8-8V7l3-3h3l2 2 2-2h3l3 3v5z') + H(sq(7, 7)),
  gamepad: T('M7 7h10l3 3v6l-2 2h-2l-3-3h-4l-3 3H6l-2-2v-6z') + P('M7 7h10l3 3v6l-2 2h-2l-3-3h-4l-3 3H6l-2-2v-6z') + K('M9 10v4M7 12h4') + S(sq(14, 10) + sq(16, 12)),
  puzzle: T('M5 8h4V6l1-1h2l1 1v2h4v4h2l1 1v2l-1 1h-2v4h-4v-2l-1-1h-2l-1 1v2H5v-4h2l1-1v-2l-1-1H5z') + P('M5 8h4V6l1-1h2l1 1v2h4v4h2l1 1v2l-1 1h-2v4h-4v-2l-1-1h-2l-1 1v2H5v-4h2l1-1v-2l-1-1H5z') + H(sq(7, 10)),
  image: T('M3 18l6-6 5 5 3-3 4 4v2H3z') + P(sq(3, 4, 18, 16) + 'M3 18l6-6 5 5 3-3 4 4') + S(sq(14, 7, 3, 3)),
  external: P('M14 3h7v7M21 3l-9 9M18 14v7H3V6h7'),
  arrow: P('M3 12h17M14 6l6 6-6 6'),
  send: T('M3 11l18-8-6 18-3-7z') + P('M3 11l18-8-6 18-3-7zM12 14l9-11'),
  terminal: T(box(3, 4, 18, 16, 1)) + P(box(3, 4, 18, 16, 1)) + K('M7 9l3 3-3 3M12 16h5'),
  palette: T('M8 3h7l5 5v4l-2 2h-4l-1 1v4l-2 2H8l-4-4V7z') + P('M8 3h7l5 5v4l-2 2h-4l-1 1v4l-2 2H8l-4-4V7z') + S(sq(7, 12) + sq(7, 8) + sq(11, 6) + sq(15, 8)),
  eye: T('M2 12l5-5h10l5 5-5 5H7z') + P('M2 12l5-5h10l5 5-5 5H7z') + S(sq(10, 10, 4, 4)) + H(sq(10, 10, 1, 1)),
  keyboard: P(sq(2, 6, 20, 12) + 'M8 14h8') + S(sq(5, 9) + sq(9, 9) + sq(13, 9) + sq(17, 9)),
  cube: P(CUBE + CUBE_EDGES),
  fire: T('M12 2L7 8v2l-2 2v4l3 4 4 1 4-1 3-4v-5l-3-3-1 2-1-1V5z') + P('M12 2L7 8v2l-2 2v4l3 4 4 1 4-1 3-4v-5l-3-3-1 2-1-1V5z') + S('M12 13l2 2v3l-2 1-2-1v-3z'),
  trophy: T('M7 3h10v6l-3 3h-4L7 9z') + P('M7 3h10v6l-3 3h-4L7 9zM7 5H4v2l2 2h1M17 5h3v2l-2 2h-1M12 12v5') + A('M8 17h8v4H8z') + K('M8 17h8v4H8z') + H(sq(9, 5)),
  shirt: T('M8 3L3 6l2 5 2-1v11h10V10l2 1 2-5-5-3-2 2h-2z') + P('M8 3L3 6l2 5 2-1v11h10V10l2 1 2-5-5-3-2 2h-2z'),
  sparkles: T('M10 3l2 5 5 2-5 2-2 5-2-5-5-2 5-2z') + P('M10 3l2 5 5 2-5 2-2 5-2-5-5-2 5-2z') + S('M18 14l1 2 2 1-2 1-1 2-1-2-2-1 2-1z'),
  hdd: T('M3 13h18v7H3z') + P('M3 13l3-8h12l3 8v7H3zM3 13h18') + S(sq(16, 15.5)),
  globe: P(GLOBE),
  ticket: T('M3 6h18v4h-1l-1 1v2l1 1h1v4H3v-4h1l1-1v-2l-1-1H3z') + P('M3 6h18v4h-1l-1 1v2l1 1h1v4H3v-4h1l1-1v-2l-1-1H3z') + S(sq(13, 7) + sq(13, 11) + sq(13, 15)),
  bug: T(box(7, 8, 10, 12, 2)) + P(box(7, 8, 10, 12, 2) + 'M9 8V6l1-1h4l1 1v2M9 5L7 3M15 5l2-2M3 11h4M17 11h4M3 17h4M17 17h4M12 11v8'),
  translate: P('M3 5h9M7 3v2M10 5l-1 3-2 3-3 2M6 8l2 3 3 2M13 20l4-8 4 8M14 17h6'),
  upload: P('M12 21V9M7 14l5-5 5 5M4 4h16'),
  dnd: T(oct(12, 12, 9)) + P(oct(12, 12, 9) + 'M7 12h10'),
  sleep: P('M4 5h6l-6 6h6M14 12h6l-6 6h6'),
  // ворд — огранённая плитка с V (как значок VORDA)
  vord: T(box(3, 3, 18, 18, 3)) + P(box(3, 3, 18, 18, 3)) + K('M8 8l4 8 4-8') + H(sq(6, 6)),
  fullscreen: P('M4 9V4h5M15 4h5v5M20 15v5h-5M9 20H4v-5'),
  fullscreenExit: P('M9 4v5H4M20 9h-5V4M15 20v-5h5M4 15h5v5'),
  windowed: T(sq(3, 5, 18, 4)) + P('M3 5h18v14H3zM3 9h18'),
  undo: P('M9 14L4 9l5-5M4 9h11l4 4v2l-4 4h-4'),
  gauge: T('M3 19v-5l5-5h8l5 5v5z') + P('M3 19v-5l5-5h8l5 5v5') + K('M12 16l4-4') + S(sq(10.5, 14.5, 3)),
  wand: P('M4 20l11-11M6 4v4M4 6h4') + S('M13 8l3-3 3 3-3 3z' + sq(19, 13) + sq(10, 2)),
  party: T(box(3, 4, 7, 7, 1)) + A(box(14, 4, 7, 7, 1)) + P(box(3, 4, 7, 7, 1) + box(14, 4, 7, 7, 1) + 'M2 21v-2l2-2h5l3 3 3-3h5l2 2v2'),
  // Мастерская и профиль
  bag: T('M5 8h14l-1 13H6z') + P('M5 8h14l-1 13H6zM9 8V5l1-1h4l1 1v3'),
  snow: P('M12 3v18M4 8l16 8M4 16l16-8M10 4l2 2 2-2M10 20l2-2 2 2'),
  gift: T('M4 11h16v10H4z') + A('M3 7h18v4H3z') + P('M4 11h16v10H4zM3 7h18v4H3z') + K('M12 7v14M12 7L9 4H7v2l1 1M12 7l3-3h2v2l-1 1'),
  crown: T('M3 7v11h18V7l-5 4-4-6-4 6z') + P('M3 7v11h18V7l-5 4-4-6-4 6zM5 21h14') + S(sq(11, 13)),
  hat: T('M6 18V9l3-3h6l3 3v9z') + P('M3 18h18M6 18V9l3-3h6l3 3v9M6 14h12'),
  cape: T('M8 4h8l2 2-1 14-5-2-5 2-1-14z') + P('M8 4h8l2 2-1 14-5-2-5 2-1-14zM8 4l2 3h4l2-3'),
  wings: P('M12 7v11M12 9L8 5H3l2 3-1 3h3l-1 3h3l3-3M12 9l4-4h5l-2 3 1 3h-3l1 3h-3l-3-3'),
  pet: T('M10 13h4l3 3v3l-1 1H8l-1-1v-3z') + P('M10 13h4l3 3v3l-1 1H8l-1-1v-3z') + S(sq(7, 5, 3) + sq(14, 5, 3) + sq(4, 10, 3) + sq(17, 10, 3)),
  aura: T(oct(12, 12, 4)) + P(oct(12, 12, 4)) + S(sq(11, 2) + sq(11, 20) + sq(2, 11) + sq(20, 11) + sq(5, 5) + sq(17, 17) + sq(5, 17) + sq(17, 5)),
  dance: P('M13 7l-1 6 3 3 1 5M12 13l-4 3-3 1M12 8l5 2 2-3M12 8L8 9 6 6') + S(sq(12, 2, 3)),
  crop: P('M6 2v14h14M2 6h14v14'),
  zoomIn: P(LENS + 'M15 15l5 5M10 7v6M7 10h6'),
  zoomOut: P(LENS + 'M15 15l5 5M7 10h6'),
  receipt: T('M5 3h14v18l-2-2-2 2-2-2-2 2-2-2-2 2-2-2z') + P('M5 3h14v18l-2-2-2 2-2-2-2 2-2-2-2 2-2-2zM9 8h6M9 12h6'),
  loader: P('M12 3h5l4 4v10l-4 4H7l-4-4v-5'),

  // ===== Новые (22.11) =====
  // Вкладки каталога (L6)
  /** «Сборки VORDA» — сундук с замком-V */
  chest: T(box(3, 4, 18, 16, 1)) + P(box(3, 4, 18, 16, 1) + 'M3 11h18') + S('M10 9h4v4l-2 2-2-2z') + H(sq(5, 6, 4, 1)),
  /** «Ресурспаки» — блок с пиксельной текстурой */
  texture: P(sq(3, 3, 18, 18)) + T(sq(4, 4, 8, 8) + sq(12, 12, 8, 8)) + S(sq(7, 7) + sq(15, 6) + sq(6, 15) + sq(15, 15) + sq(11, 11)),
  /** «Шейдеры» — закат: солнце над горизонтом и лучи */
  shader: T('M7 18v-2l3-3h4l3 3v2z') + P('M7 18v-2l3-3h4l3 3v2') + K('M2 18h20M12 3v4M4 8l2 2M20 8l-2 2M5 21h4M15 21h4') + H(sq(9, 15)),
  /** «Дополнения к миру» — сложенная карта */
  map: T('M3 7l6-3 6 3 6-3v14l-6 3-6-3-6 3z') + K('M6 16h3v-3h4v-2h3') + S(sq(16, 8, 3)) + P('M3 7l6-3 6 3 6-3v14l-6 3-6-3-6 3zM9 4v14M15 7v14'),
  /** «Сервер и друзья» — вилка: подключи друзей к своему серверу */
  plug: K('M9 3v4M15 3v4') + T('M6 7h12v5l-3 3H9l-3-3z') + P('M6 7h12v5l-3 3H9l-3-3zM12 15v6') + H(sq(8, 9)),
  // Загрузчики (L4) — свои рисунки, не логотипы
  /** Forge — наковальня */
  forge: T(ANVIL) + K('M6 8h11') + P(ANVIL),
  /** NeoForge — наковальня с искрой */
  neoforge: T(ANVIL) + P(ANVIL) + S(sq(19, 2) + sq(21, 4) + sq(17, 3)),
  /** Fabric — катушка ниток */
  fabric: T('M7 6h10v12H7z') + K(sq(5, 3, 14, 3) + sq(5, 18, 14, 3)) + P('M7 6v12M17 6v12M8 11l8-3M8 15l8-3'),
  /** Quilt — лоскутное одеяло ромбом */
  quilt: T('M12 2l5 5-5 5-5-5zM12 12l5 5-5 5-5-5z') + A('M2 12l5-5 5 5-5 5zM12 12l5-5 5 5-5 5z') + P('M12 2l10 10-10 10L2 12zM7 7l10 10M17 7 7 17'),
  // Жанры каталога (L3)
  /** RPG — меч */
  sword: T('M21 3v4l-9 9-4-4 9-9z') + P('M21 3v4l-9 9-4-4 9-9z') + K('M6 10l8 8M9 15l-5 5') + S(sq(2, 20)) + H('M18 5h1v1h-1z'),
  /** Выживание — кирка */
  pickaxe: K('M14 10L4 20') + T('M3 7l4-4h6l4 2 2 2 2 4v6l-3-3v-3l-2-3-3-2H6z') + P('M3 7l4-4h6l4 2 2 2 2 4v6l-3-3v-3l-2-3-3-2H6z') + H(sq(8, 4, 2, 1)),
  /** Уют — кружка с паром */
  mug: T('M5 9h11v7l-3 3H8l-3-3z') + P('M5 9h11v7l-3 3H8l-3-3zM16 11h3v4h-3') + K('M8 3v2l1 1v1M12 3v2l1 1v1') + H(sq(7, 11)),
  /** Хоррор — череп */
  skull: T('M7 3h10l3 3v8l-2 2v4H6v-4l-2-2V6z') + P('M7 3h10l3 3v8l-2 2v4H6v-4l-2-2V6zM10 17v3M14 17v3') + S(sq(7, 8, 3) + sq(14, 8, 3) + sq(11, 13)),
  /** Скайблок — летающий остров с деревом */
  island: A('M3 14h18l-3 3h-3l-3 3-3-3H6z') + T('M3 11h18v3H3z') + K('M12 11V8') + P('M3 11h18v3l-3 3h-3l-3 3-3-3H6l-3-3zM3 14h18') + M(sq(9, 2, 6, 5)) + H(sq(10, 3)),
  /** Покемоны — покебол */
  pokeball: T('M3 12V7l4-4h10l4 4v5z') + A('M3 12h18v5l-4 4H7l-4-4z') + P(oct(12, 12, 9) + 'M3 12h6M15 12h6') + A(box(9, 9, 6, 6, 1)) + P(box(9, 9, 6, 6, 1)) + H(sq(6, 6)),
} as const;

export type IconName = keyof typeof ICONS;
