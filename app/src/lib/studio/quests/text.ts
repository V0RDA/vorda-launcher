// Студия: quests — текст FTB Quests без кодов: строка книги ↔ куски со стилем.
// Как читает FTB (FTB Library TextComponentParser + FTB Quests TextUtils.parseRawText, сверено по исходникам
// 1.12–1.21): строка, которая начинается с `{"` или `["`, — JSON-текст ванили (цвет, HEX, шрифт, щелчок), иначе
// `&`-коды: `&0`–`&f`, `&k` `&l` `&m` `&n` `&o`, `&r`, с 1.16 ещё `&#RRGGBB`; `\x` — буквальный символ;
// `{…}` — подстановка (картинка, ключ перевода, ссылка). Цвет в FTB не сбрасывает жирность (Style.applyFormat),
// поэтому Студия при смене цвета всегда пишет `&r` и стиль целиком — так строка читается одинаково везде.
// Что Студия не понимает (подстановки, JSON с наведением или переводом), остаётся куском «как есть».

export const CODES = '0123456789abcdef';
export const COLOR_NAMES = ['black', 'dark_blue', 'dark_green', 'dark_aqua', 'dark_red', 'dark_purple', 'gold', 'gray', 'dark_gray', 'blue', 'green', 'aqua', 'red', 'light_purple', 'yellow', 'white'];
export const COLOR_RGB = [0x000000, 0x0000aa, 0x00aa00, 0x00aaaa, 0xaa0000, 0xaa00aa, 0xffaa00, 0xaaaaaa, 0x555555, 0x5555ff, 0x55ff55, 0x55ffff, 0xff5555, 0xff55ff, 0xffff55, 0xffffff];
export const COLOR_RU = ['Чёрный', 'Тёмно-синий', 'Тёмно-зелёный', 'Бирюзовый', 'Тёмно-красный', 'Фиолетовый', 'Золотой', 'Серый', 'Тёмно-серый', 'Синий', 'Зелёный', 'Голубой', 'Красный', 'Розовый', 'Жёлтый', 'Белый'];

export interface Style {
  /** `0`–`f` (ванильный) или `#RRGGBB` */
  color?: string;
  bold?: boolean;
  italic?: boolean;
  underline?: boolean;
  strike?: boolean;
  /** «шифр» (&k) */
  obf?: boolean;
  /** шрифт `ns:имя` (только JSON-строка) */
  font?: string;
  /** id квеста или главы (16 hex): щелчок открывает его (только JSON-строка) */
  link?: string;
}

export interface Span extends Style {
  text: string;
  /** кусок «как есть» (подстановка `{…}` или непонятный JSON): Студия его не меняет */
  raw?: string;
}

export interface TextCaps {
  hex: boolean;
  /** JSON-текст: шрифты и ссылки */
  json: boolean;
  fonts: boolean;
  links: boolean;
}

/** Что умеет FTB Quests сборки. format — формат книги Студии, minecraft — версия игры. */
export function capsOf(format: string, minecraft: string): TextCaps {
  const [, mi = 0, pa = 0] = (minecraft.match(/^1\.(\d+)(?:\.(\d+))?/) ?? []).map(Number);
  const v = minecraft.startsWith('1.') ? mi * 100 + pa : 9999; // 26.x и дальше — новее любой 1.x
  if (format === 'legacy112' || v < 1600) return { hex: false, json: false, fonts: false, links: false };
  if (format === 'folder116' || v < 1800) return { hex: true, json: false, fonts: false, links: false };
  // с 1.21.5 у событий щелчка другой формат (click_event, page числом) — ссылки на квест не обещаем
  return { hex: true, json: true, fonts: true, links: v < 2105 };
}

const sameStyle = (a: Style, b: Style) =>
  (a.color ?? '') === (b.color ?? '') && !!a.bold === !!b.bold && !!a.italic === !!b.italic && !!a.underline === !!b.underline && !!a.strike === !!b.strike && !!a.obf === !!b.obf && (a.font ?? '') === (b.font ?? '') && (a.link ?? '') === (b.link ?? '');

export const styleOf = (s: Span): Style => {
  const o: Style = {};
  if (s.color) o.color = s.color;
  if (s.bold) o.bold = true;
  if (s.italic) o.italic = true;
  if (s.underline) o.underline = true;
  if (s.strike) o.strike = true;
  if (s.obf) o.obf = true;
  if (s.font) o.font = s.font;
  if (s.link) o.link = s.link;
  return o;
};

/** Склеить соседние куски одного стиля, выкинуть пустые */
export function tidy(spans: Span[]): Span[] {
  const out: Span[] = [];
  for (const s of spans) {
    if (!s.text && !s.raw) continue;
    const last = out[out.length - 1];
    if (last && !last.raw && !s.raw && sameStyle(last, s)) last.text += s.text;
    else out.push({ ...s });
  }
  return out;
}

// ----------------------------------------------------------------------------------------------- чтение

const JSON_LINE = /^[{[]\s*"/;
const FMT: Record<string, keyof Style> = { k: 'obf', l: 'bold', m: 'strike', n: 'underline', o: 'italic' };

/** Строка FTB → куски. Не бросает: непонятное становится куском «как есть». */
export function parseLine(s: string): Span[] {
  if (JSON_LINE.test(s.trim())) {
    const j = parseJson(s.trim());
    return j ?? [{ text: s, raw: s }];
  }
  return parseCodes(s);
}

function parseCodes(s: string): Span[] {
  const out: Span[] = [];
  let st: Style = {};
  let buf = '';
  const flush = () => {
    if (buf) out.push({ ...st, text: buf });
    buf = '';
  };
  for (let i = 0; i < s.length; i++) {
    const c = s[i];
    if (c === '\\' && i + 1 < s.length) {
      buf += s[++i];
      continue;
    }
    if ((c === '&' || c === '§') && i + 1 < s.length) {
      const k = s[i + 1].toLowerCase();
      if (k === '#' && /^#[0-9a-f]{6}$/i.test(s.slice(i + 1, i + 8))) {
        flush();
        st = { ...st, color: s.slice(i + 1, i + 8).toUpperCase() };
        i += 7;
        continue;
      }
      if (CODES.includes(k)) {
        flush();
        st = { ...st, color: k };
        i++;
        continue;
      }
      if (k in FMT) {
        flush();
        st = { ...st, [FMT[k]]: true };
        i++;
        continue;
      }
      if (k === 'r') {
        flush();
        st = {};
        i++;
        continue;
      }
    }
    if (c === '{') {
      const end = s.indexOf('}', i);
      if (end > i) {
        flush();
        const raw = s.slice(i, end + 1);
        out.push({ ...st, text: raw, raw });
        i = end;
        continue;
      }
    }
    buf += c;
  }
  flush();
  return tidy(out);
}

const KNOWN_KEYS = new Set(['text', 'color', 'bold', 'italic', 'underlined', 'strikethrough', 'obfuscated', 'font', 'extra', 'clickEvent']);

function parseJson(s: string): Span[] | null {
  let j: unknown;
  try {
    j = JSON.parse(s);
  } catch {
    return null;
  }
  const out: Span[] = [];
  const walk = (n: unknown, st: Style): boolean => {
    if (typeof n === 'string') {
      if (n) out.push({ ...st, text: n });
      return true;
    }
    if (Array.isArray(n)) {
      if (!n.length) return true;
      // массив: первый элемент — родитель остальных
      const first = n[0];
      const base = typeof first === 'object' && first && !Array.isArray(first) ? styleFromJson(first as Record<string, unknown>, st) : st;
      if (!base || !walk(first, st)) return false;
      return n.slice(1).every((x) => walk(x, base));
    }
    if (typeof n !== 'object' || !n) return false;
    const o = n as Record<string, unknown>;
    if (Object.keys(o).some((k) => !KNOWN_KEYS.has(k))) return false;
    const my = styleFromJson(o, st);
    if (!my) return false;
    if (typeof o.text === 'string' && o.text) out.push({ ...my, text: o.text });
    if (o.extra !== undefined && !(Array.isArray(o.extra) && o.extra.every((x) => walk(x, my)))) return false;
    return true;
  };
  return walk(j, {}) ? tidy(out) : null;
}

function styleFromJson(o: Record<string, unknown>, parent: Style): Style | null {
  const st: Style = { ...parent };
  if (typeof o.color === 'string') {
    const i = COLOR_NAMES.indexOf(o.color);
    if (i >= 0) st.color = CODES[i];
    else if (/^#[0-9a-f]{6}$/i.test(o.color)) st.color = o.color.toUpperCase();
    else return null;
  }
  const flag = (k: string, f: keyof Style) => {
    if (typeof o[k] === 'boolean') (st as unknown as Record<string, unknown>)[f] = o[k] || undefined;
  };
  flag('bold', 'bold');
  flag('italic', 'italic');
  flag('underlined', 'underline');
  flag('strikethrough', 'strike');
  flag('obfuscated', 'obf');
  if (typeof o.font === 'string') st.font = o.font === 'minecraft:default' ? undefined : o.font;
  if (o.clickEvent !== undefined) {
    const c = o.clickEvent as Record<string, unknown> | null;
    if (!c || c.action !== 'change_page' || typeof c.value !== 'string' || !/^[0-9a-f]{1,16}$/i.test(c.value)) return null;
    st.link = c.value.toUpperCase().padStart(16, '0');
  }
  return st;
}

// ----------------------------------------------------------------------------------------------- запись

/** Куски → строка FTB. Шрифт или ссылка — JSON-строка (если версия умеет), иначе `&`-коды. */
export function writeLine(spans: Span[], caps: TextCaps): string {
  const sp = tidy(spans).map((s) => clampStyle(s, caps));
  const needJson = caps.json && sp.some((s) => s.font || s.link) && !sp.some((s) => s.raw);
  return needJson ? writeJson(sp) : writeCodes(sp);
}

/** Убрать то, чего версия не умеет (HEX → ближайший ванильный цвет) */
function clampStyle(s: Span, caps: TextCaps): Span {
  const o = { ...s };
  if (o.color?.startsWith('#') && !caps.hex) o.color = nearestCode(o.color);
  if (!caps.fonts) delete o.font;
  if (!caps.links) delete o.link;
  return o;
}

export function nearestCode(hex: string): string {
  const v = parseInt(hex.slice(1), 16);
  let best = 15, bd = Infinity;
  COLOR_RGB.forEach((c, i) => {
    const d = ((c >> 16) - (v >> 16)) ** 2 + (((c >> 8) & 255) - ((v >> 8) & 255)) ** 2 + ((c & 255) - (v & 255)) ** 2;
    if (d < bd) (bd = d), (best = i);
  });
  return CODES[best];
}

const codeOf = (st: Style) => {
  let s = '';
  if (st.color) s += st.color.startsWith('#') ? `&${st.color}` : `&${st.color}`;
  if (st.obf) s += '&k';
  if (st.bold) s += '&l';
  if (st.strike) s += '&m';
  if (st.underline) s += '&n';
  if (st.italic) s += '&o';
  return s;
};

const escapeCodes = (t: string) => t.replace(/[\\&§{]/g, (c) => `\\${c}`);

function writeCodes(sp: Span[]): string {
  let out = '';
  let cur: Style = {};
  for (const s of sp) {
    const want = styleOf(s);
    delete want.font;
    delete want.link;
    if (!sameStyle(cur, want)) {
      const adds = (['obf', 'bold', 'strike', 'underline', 'italic'] as const).filter((k) => want[k] && !cur[k]);
      const removes = (['obf', 'bold', 'strike', 'underline', 'italic'] as const).some((k) => cur[k] && !want[k]);
      const colorChange = (cur.color ?? '') !== (want.color ?? '');
      if (removes || colorChange) {
        // &r и стиль целиком: в FTB цвет не сбрасывает жирность, в ванили — сбрасывает; так одинаково везде
        out += (Object.keys(cur).length ? '&r' : '') + codeOf(want);
      } else {
        out += adds.map((k) => ({ obf: '&k', bold: '&l', strike: '&m', underline: '&n', italic: '&o' })[k]).join('');
      }
      cur = want;
    }
    out += s.raw ?? escapeCodes(s.text);
  }
  return out;
}

function writeJson(sp: Span[]): string {
  const parts = sp.map((s) => {
    const o: Record<string, unknown> = { text: s.text };
    if (s.color) o.color = s.color.startsWith('#') ? s.color : COLOR_NAMES[CODES.indexOf(s.color)];
    if (s.bold) o.bold = true;
    if (s.italic) o.italic = true;
    if (s.underline) o.underlined = true;
    if (s.strike) o.strikethrough = true;
    if (s.obf) o.obfuscated = true;
    if (s.font) o.font = s.font;
    if (s.link) o.clickEvent = { action: 'change_page', value: s.link };
    return o;
  });
  return JSON.stringify(['', ...parts]);
}

/** Текст без оформления (для поиска, подписи) */
export const plainOf = (s: string) => parseLine(s).map((x) => x.text).join('');

// ----------------------------------------------------------------------------------------------- правка

/** Разрезать куски по позиции (в символах текста) */
function cut(spans: Span[], at: number): Span[] {
  const out: Span[] = [];
  let pos = 0;
  for (const s of spans) {
    const len = s.text.length;
    if (!s.raw && at > pos && at < pos + len) {
      out.push({ ...s, text: s.text.slice(0, at - pos) }, { ...s, text: s.text.slice(at - pos) });
    } else out.push(s);
    pos += len;
  }
  return out;
}

export type Patch = Partial<Record<keyof Style, string | boolean | undefined>> | 'reset';

/** Применить стиль к [a, b). Куски «как есть» не трогаются (кроме сброса цвета для них — тоже нет). */
export function patchRange(spans: Span[], a: number, b: number, patch: Patch): Span[] {
  if (a >= b) return spans;
  const sp = cut(cut(spans, a), b);
  let pos = 0;
  const out = sp.map((s) => {
    const inside = pos >= a && pos + s.text.length <= b;
    pos += s.text.length;
    if (!inside || s.raw) return s;
    if (patch === 'reset') return { text: s.text };
    const o: Span = { ...s };
    for (const [k, v] of Object.entries(patch)) {
      if (v === undefined || v === false || v === '') delete (o as unknown as Record<string, unknown>)[k];
      else (o as unknown as Record<string, unknown>)[k] = v;
    }
    return o;
  });
  return tidy(out);
}

/** Все символы [a, b) имеют флаг (для кнопок-переключателей) */
export function hasAll(spans: Span[], a: number, b: number, key: keyof Style): boolean {
  let pos = 0;
  let any = false;
  for (const s of spans) {
    const s0 = pos, s1 = pos + s.text.length;
    pos = s1;
    if (s1 <= a || s0 >= b || s.raw) continue;
    any = true;
    if (!s[key]) return false;
  }
  return any;
}

/** Стиль в точке (для панели: какой цвет / шрифт сейчас) */
export function styleAt(spans: Span[], at: number): Style {
  let pos = 0;
  for (const s of spans) {
    if (at >= pos && at < pos + s.text.length) return styleOf(s);
    pos += s.text.length;
  }
  const last = spans[spans.length - 1];
  return last ? styleOf(last) : {};
}

// ----------------------------------------------------------------------------------------------- пресеты

export interface StylePreset {
  id: string;
  name: string;
  style: Style;
  /** свой (сохранён автором) */
  own?: boolean;
}

/** Готовые стили для выделенного текста */
export const STYLE_PRESETS: StylePreset[] = [
  { id: 'title', name: 'Заголовок', style: { color: '6', bold: true } },
  { id: 'important', name: 'Важное', style: { color: 'e', bold: true } },
  { id: 'tip', name: 'Совет', style: { color: 'b', italic: true } },
  { id: 'lore', name: 'Лор / цитата', style: { color: '7', italic: true } },
  { id: 'reward', name: 'Награда', style: { color: 'a' } },
  // тёмно-красный (&4) на тёмном окне квеста почти не читается — красный
  { id: 'danger', name: 'Опасность', style: { color: 'c', bold: true, underline: true } },
];

/** Цветовая тема книги: стиль названий квестов, подзаголовков, названий глав и акцент в описаниях */
export interface BookTextTheme {
  id: string;
  name: string;
  /** к какому набору оформления подходит (decor.ts) */
  decor?: string;
  title: Style;
  subtitle: Style;
  chapter: Style;
  accent: Style;
  own?: boolean;
}

export const BOOK_TEXT_THEMES: BookTextTheme[] = [
  { id: 'night', name: 'Звёздная ночь', decor: 'night', title: { color: '#FFE08A' }, subtitle: { color: '#9DB4FF', italic: true }, chapter: { color: '#C9D6FF' }, accent: { color: '#7FD8FF', bold: true } },
  { id: 'grimoire', name: 'Гримуар', decor: 'grimoire', title: { color: '#E8C27A', bold: true }, subtitle: { color: '#B79B6B', italic: true }, chapter: { color: '#F0D9A8' }, accent: { color: '#D46A4C', bold: true } },
  { id: 'dungeon', name: 'Подземелье', decor: 'dungeon', title: { color: '#D8D8D8', bold: true }, subtitle: { color: '#8F8F8F', italic: true }, chapter: { color: '#E6E6E6' }, accent: { color: '#FF6A4D', bold: true } },
  { id: 'garden', name: 'Сад', decor: 'garden', title: { color: '#B8F28A' }, subtitle: { color: '#8CC9A0', italic: true }, chapter: { color: '#D9F7C4' }, accent: { color: '#FFD45C', bold: true } },
  { id: 'end', name: 'Край', decor: 'end', title: { color: '#E7B8FF' }, subtitle: { color: '#A98BD6', italic: true }, chapter: { color: '#F2DEFF' }, accent: { color: '#6EF2D2', bold: true } },
  { id: 'vanilla', name: 'Ванильная', title: { color: 'e' }, subtitle: { color: '7', italic: true }, chapter: { color: 'f' }, accent: { color: '6', bold: true } },
];

/** Весь текст строки одним стилем (тема книги для названия): прежнее оформление снимается, «как есть» остаётся */
export function restyleWhole(line: string, st: Style, caps: TextCaps): string {
  const spans = parseLine(line);
  if (spans.some((s) => s.raw)) return line; // ключ перевода или подстановка — не трогаем
  const text = spans.map((s) => s.text).join('');
  return text ? writeLine([{ ...st, text }], caps) : line;
}

// ----------------------------------------------------------------------------------------------- читаемость

const lin = (c: number) => {
  const v = c / 255;
  return v <= 0.03928 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4;
};
export const luminance = (rgb: number) => 0.2126 * lin((rgb >> 16) & 255) + 0.7152 * lin((rgb >> 8) & 255) + 0.0722 * lin(rgb & 255);
/** Контраст по WCAG (1…21) */
export function contrast(a: number, b: number): number {
  const x = luminance(a), y = luminance(b);
  return (Math.max(x, y) + 0.05) / (Math.min(x, y) + 0.05);
}
export const rgbOf = (color: string | undefined, fallback = 0xffffff) =>
  !color ? fallback : color.startsWith('#') ? parseInt(color.slice(1), 16) : COLOR_RGB[CODES.indexOf(color)] ?? fallback;
