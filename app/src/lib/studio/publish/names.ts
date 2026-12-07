// Студия: publish — русские названия настроек и клавиш «как в меню игры» и поиск по спискам.
// Словарь приходит из ядра (Overview.names: ru_ru ванили и модов, английское — если русского нет). Здесь — только
// какой lang-ключ у какой строки options.txt и как показать значение. Своё (FALLBACK) — для строк без перевода в игре.
import { actionLabel, keyLabel } from './logic';

export type Names = Record<string, string>;

/** Строка options.txt → lang-ключ названия в меню настроек. */
const OPTION_LANG: Record<string, string> = {
  renderDistance: 'options.renderDistance',
  simulationDistance: 'options.simulationDistance',
  graphicsMode: 'options.graphics',
  fancyGraphics: 'options.graphics',
  renderClouds: 'options.renderClouds',
  particles: 'options.particles',
  maxFps: 'options.framerateLimit',
  enableVsync: 'options.vsync',
  entityShadows: 'options.entityShadows',
  ao: 'options.ao',
  biomeBlendRadius: 'options.biomeBlendRadius',
  mipmapLevels: 'options.mipmapLevels',
  fov: 'options.fov',
  gamma: 'options.gamma',
  guiScale: 'options.guiScale',
  autoJump: 'options.autoJump',
  lang: 'options.language',
  narrator: 'options.narrator',
  chatOpacity: 'options.chat.opacity',
  chatScale: 'options.chat.scale',
  chatWidth: 'options.chat.width',
  toggleCrouch: 'key.sneak',
  toggleSprint: 'key.sprint',
  darkMojangStudiosBackground: 'options.darkMojangStudiosBackgroundColor',
  hideLightningFlashes: 'options.hideLightningFlashes',
  showSubtitles: 'options.showSubtitles',
  mouseSensitivity: 'options.sensitivity',
  invertYMouse: 'options.invertMouse',
  bobView: 'options.viewBobbing',
  attackIndicator: 'options.attackToggle',
  mainHand: 'options.mainHand',
  advancedItemTooltips: 'options.advancedTooltips',
};

/** Свои подписи: у строки нет перевода в игре или игра называет её иначе, чем в файле. */
const FALLBACK: Record<string, string> = {
  renderDistance: 'Прорисовка',
  simulationDistance: 'Симуляция',
  graphicsMode: 'Графика',
  fancyGraphics: 'Графика',
  renderClouds: 'Облака',
  particles: 'Частицы',
  maxFps: 'Частота кадров',
  enableVsync: 'Вертикальная синхронизация',
  entityShadows: 'Тени сущностей',
  ao: 'Мягкое освещение',
  biomeBlendRadius: 'Смешивание биомов',
  mipmapLevels: 'Уровни MIP-текстур',
  fov: 'Поле зрения',
  gamma: 'Яркость',
  guiScale: 'Интерфейс',
  autoJump: 'Автопрыжок',
  lang: 'Язык',
  narrator: 'Экранный диктор',
  chatOpacity: 'Прозрачность чата',
  chatScale: 'Размер чата',
  chatWidth: 'Ширина чата',
  darkMojangStudiosBackground: 'Чёрный фон загрузки',
  hideLightningFlashes: 'Скрывать вспышки молний',
  showSubtitles: 'Субтитры',
  mouseSensitivity: 'Чувствительность мыши',
  invertYMouse: 'Инверсия мыши',
  bobView: 'Покачивание камеры',
  attackIndicator: 'Индикатор атаки',
  mainHand: 'Ведущая рука',
  advancedItemTooltips: 'Подробные подсказки',
  pauseOnLostFocus: 'Пауза при сворачивании',
  'key.categories.movement': 'Движение',
  'key.categories.gameplay': 'Игровой процесс',
  'key.categories.inventory': 'Инвентарь',
  'key.categories.creative': 'Творческий режим',
  'key.categories.multiplayer': 'Сетевая игра',
  'key.categories.misc': 'Разное',
  'options.on': 'Вкл',
  'options.off': 'Выкл',
};

const SOUND: Record<string, string> = {
  master: 'Общая громкость',
  music: 'Музыка',
  record: 'Музыкальные блоки',
  weather: 'Погода',
  block: 'Блоки',
  hostile: 'Враждебные существа',
  neutral: 'Дружелюбные существа',
  player: 'Игроки',
  ambient: 'Окружение',
  voice: 'Голос/речь',
};

const t = (names: Names, key: string, fallback?: string) => names[key] ?? FALLBACK[key] ?? fallback ?? key;

/** «Язык...» → «Язык»: в меню игры у кнопок многоточие, в списке оно лишнее. */
const clean = (s: string) =>
  s
    .replace(/\.{3}$|…$/, '')
    .replace(/:\s*%s$/, '')
    .trim();

export function optionLabel(key: string, names: Names): string {
  const sound = /^soundCategory_(.+)$/.exec(key);
  if (sound) return t(names, `soundCategory.${sound[1]}`, SOUND[sound[1]] ?? sound[1]);
  if (key === 'toggleCrouch') return `${t(names, 'key.sneak', 'Красться')}: переключение`;
  if (key === 'toggleSprint') return `${t(names, 'key.sprint', 'Бег')}: переключение`;
  const lang = OPTION_LANG[key];
  const label = lang && names[lang] ? names[lang] : FALLBACK[key];
  return clean(label ?? key);
}

const LANGS: Record<string, string> = { ru_ru: 'Русский', en_us: 'English', uk_ua: 'Українська', be_by: 'Беларуская', kk_kz: 'Қазақша', de_de: 'Deutsch' };
const num = (v: string) => Number(v);
const pct = (v: string) => `${Math.round(num(v) * 100)} %`;

/** Значение строки options.txt — как его покажет меню игры. */
export function optionValue(key: string, value: string, names: Names): string {
  const v = value.trim();
  const on = t(names, 'options.on', 'Вкл');
  const off = t(names, 'options.off', 'Выкл');
  if (v === 'true') return on;
  if (v === 'false') return off;
  if (key.startsWith('soundCategory_') || key === 'gamma' || key === 'chatOpacity' || key === 'chatScale' || key === 'chatWidth' || key === 'mouseSensitivity')
    return Number.isNaN(num(v)) ? v : pct(v);
  switch (key) {
    case 'renderDistance':
    case 'simulationDistance':
      return clean((names['options.chunks'] ?? '%s чанков').replace('%s', v));
    case 'graphicsMode':
      return t(names, ['options.graphics.fast', 'options.graphics.fancy', 'options.graphics.fabulous'][num(v)] ?? '', v);
    case 'particles':
      return t(names, ['options.particles.all', 'options.particles.decreased', 'options.particles.minimal'][num(v)] ?? '', v);
    case 'renderClouds':
      return v === '"fast"' || v === 'fast'
        ? t(names, 'options.clouds.fast', 'Быстрые')
        : v === '"true"'
          ? t(names, 'options.clouds.fancy', 'Детальные')
          : v === '"false"'
            ? off
            : v;
    case 'fov':
      return Number.isNaN(num(v)) ? v : String(Math.round(70 + num(v) * 40));
    case 'guiScale':
      return v === '0' ? t(names, 'options.guiScale.auto', 'Авто') : v;
    case 'maxFps':
      return num(v) >= 260 ? t(names, 'options.framerateLimit.max', 'Без ограничений') : `${v} кадр/с`;
    case 'lang':
      return LANGS[v.toLowerCase()] ?? v;
    case 'mainHand':
      return v.replace(/"/g, '') === 'left' ? t(names, 'options.mainHand.left', 'Левая') : t(names, 'options.mainHand.right', 'Правая');
    case 'narrator':
      return v === '0' ? off : v;
  }
  return v;
}

/** Действие клавиши: «key.jump» → «Прыжок» (из игры), мод — из его ru_ru/en_us. */
export function keyAction(id: string, names: Names): string {
  const k = id.replace(/^key_/, '');
  return names[k] ?? actionLabel(k);
}

/** Кнопка: «key.keyboard.space» → «Пробел», «key.mouse.left» → «ЛКМ». */
export function keyButton(value: string, names: Names): string {
  const v = value.trim();
  if (names[v]) return names[v];
  return keyLabel(v);
}

const VANILLA_GROUP: Record<string, string> = {
  forward: 'movement',
  left: 'movement',
  back: 'movement',
  right: 'movement',
  jump: 'movement',
  sneak: 'movement',
  sprint: 'movement',
  attack: 'gameplay',
  use: 'gameplay',
  pickItem: 'gameplay',
  drop: 'inventory',
  inventory: 'inventory',
  swapOffhand: 'inventory',
  saveToolbarActivator: 'creative',
  loadToolbarActivator: 'creative',
  chat: 'multiplayer',
  playerlist: 'multiplayer',
  command: 'multiplayer',
  socialInteractions: 'multiplayer',
  screenshot: 'misc',
  togglePerspective: 'misc',
  smoothCamera: 'misc',
  fullscreen: 'misc',
  spectatorOutlines: 'misc',
  advancements: 'misc',
};

/** Группа клавиши: раздел меню «Управление» для ванили, название мода — для клавиш модов. */
export function keyGroup(id: string, names: Names, keyMods: Names): string {
  const k = id.replace(/^key_/, '');
  if (keyMods[k]) return keyMods[k];
  const a = k.replace(/^key\./, '');
  const cat = /^hotbar\.\d$/.test(a) ? 'inventory' : VANILLA_GROUP[a];
  if (cat) return t(names, `key.categories.${cat}`);
  return a.split('.')[0] ?? '';
}

// ---------------------------------------------------------------------------------------------
// Поиск: русское и английское название, id, мод; опечатки; текст, набранный в другой раскладке
// ---------------------------------------------------------------------------------------------

const EN = "qwertyuiop[]asdfghjkl;'zxcvbnm,.`";
const RU = 'йцукенгшщзхъфывапролджэячсмитьбюё';

function layout(s: string, from: string, to: string): string {
  return [...s]
    .map((c) => {
      const i = from.indexOf(c);
      return i >= 0 ? to[i] : c;
    })
    .join('');
}

const norm = (s: string) =>
  s
    .toLowerCase()
    .replace(/ё/g, 'е')
    .replace(/[_\-.:/]+/g, ' ')
    .trim();

/** Расстояние Дамерау–Левенштейна с ранним выходом (больше `max` — не важно, насколько). */
function distance(a: string, b: string, max: number): number {
  if (Math.abs(a.length - b.length) > max) return max + 1;
  const d: number[][] = Array.from({ length: a.length + 1 }, (_, i) => [i, ...Array(b.length).fill(0)]);
  for (let j = 1; j <= b.length; j++) d[0][j] = j;
  for (let i = 1; i <= a.length; i++) {
    let best = Infinity;
    for (let j = 1; j <= b.length; j++) {
      const cost = a[i - 1] === b[j - 1] ? 0 : 1;
      d[i][j] = Math.min(d[i - 1][j] + 1, d[i][j - 1] + 1, d[i - 1][j - 1] + cost);
      if (i > 1 && j > 1 && a[i - 1] === b[j - 2] && a[i - 2] === b[j - 1]) d[i][j] = Math.min(d[i][j], d[i - 2][j - 2] + 1);
      best = Math.min(best, d[i][j]);
    }
    if (best > max) return max + 1;
  }
  return d[a.length][b.length];
}

/** Оценка совпадения слова запроса с текстом: 3 — начало слова, 2 — внутри, 1 — с опечаткой, 0 — нет.
 *  Опечатка — только при той же первой букве: иначе «закрытая» находит «открытая». */
function tokenScore(token: string, text: string): number {
  const words = text.split(/\s+/);
  if (words.some((w) => w.startsWith(token))) return 3;
  if (text.includes(token)) return 2;
  const max = token.length >= 7 ? 2 : token.length >= 4 ? 1 : 0;
  const near = (w: string) => w[0] === token[0] && (distance(token, w.slice(0, token.length + max), max) <= max || distance(token, w, max) <= max);
  if (max && words.some(near)) return 1;
  return 0;
}

function scoreWith(query: string, hay: string): number {
  const tokens = norm(query).split(/\s+/).filter(Boolean);
  if (!tokens.length) return 1;
  let sum = 0;
  for (const tok of tokens) {
    const s = tokenScore(tok, hay);
    if (!s) return 0;
    sum += s;
  }
  return sum;
}

/** Совпадение записи с запросом (0 — не подходит). Учитывает раскладку: «ghsjr» найдёт «прыжок». */
export function matchScore(query: string, fields: (string | null | undefined)[]): number {
  const hay = norm(fields.filter(Boolean).join(' '));
  const q = query.trim().toLowerCase();
  return Math.max(scoreWith(q, hay), scoreWith(layout(q, EN, RU), hay), scoreWith(layout(q, RU, EN), hay));
}

/** Фильтр + сортировка по совпадению; `pinned` (например, уже выбранное) — наверх при пустом запросе. */
export function searchList<T>(items: T[], query: string, fields: (x: T) => (string | null | undefined)[], pinned?: (x: T) => boolean): T[] {
  if (!query.trim()) return pinned ? [...items.filter(pinned), ...items.filter((x) => !pinned(x))] : items;
  return items
    .map((x, i) => ({ x, i, s: matchScore(query, fields(x)) }))
    .filter((r) => r.s > 0)
    .sort((a, b) => b.s - a.s || a.i - b.i)
    .map((r) => r.x);
}

/** options.txt новичка → строки «как увидит игрок» (вкладка «Глазами игрока»): названия и значения из меню игры. */
export function optionsSummary(txt: string, names: Names = {}): [string, string][] {
  const v = new Map<string, string>();
  for (const line of txt.split(/\r?\n/)) {
    const i = line.indexOf(':');
    if (i > 0) v.set(line.slice(0, i), line.slice(i + 1));
  }
  const out: [string, string][] = [];
  const row = (k: string) => {
    const x = v.get(k);
    if (x !== undefined) out.push([optionLabel(k, names), optionValue(k, x, names)]);
  };
  [
    'renderDistance',
    'simulationDistance',
    v.has('graphicsMode') ? 'graphicsMode' : 'fancyGraphics',
    'guiScale',
    'maxFps',
    'autoJump',
    'soundCategory_music',
  ].forEach(row);
  out.push([optionLabel('lang', names), v.get('lang') ? optionValue('lang', v.get('lang')!, names) : 'как в игре — English']);
  const keys = [...v.keys()].filter((k) => k.startsWith('key_')).length;
  if (keys) out.push([t(names, 'controls.title', 'Управление').replace(/\.{3}$/, ''), `${keys} — как у автора`]);
  try {
    const packs = (JSON.parse(v.get('resourcePacks') ?? '[]') as string[]).filter((p) => p.startsWith('file/')).map((p) => p.slice(5).replace(/\.zip$/i, ''));
    if (packs.length)
      out.push([
        t(names, 'options.resourcepack', 'Наборы ресурсов').replace(/\.{3}$/, ''),
        packs.map((p) => (p === 'vorda_studio_menu' ? 'сборки (меню и картинки)' : p)).join(', '),
      ]);
  } catch {
    /* список ресурспаков не JSON — не показываем */
  }
  return out;
}
