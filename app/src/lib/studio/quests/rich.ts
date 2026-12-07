// Студия: quests — правка текста с оформлением (для RichText.svelte): строки из кусков, позиция — (строка, символ).
// Все правки чистые: вход не меняется. Куски «как есть» (подстановки) неделимы.
import { type Patch, type Span, type Style, type TextCaps, parseLine, patchRange, styleOf, tidy, writeLine } from './text';

export interface Pos {
  l: number;
  c: number;
}
export type Lines = Span[][];

export const lineLen = (sp: Span[]) => sp.reduce((a, s) => a + s.text.length, 0);
export const before = (a: Pos, b: Pos) => a.l < b.l || (a.l === b.l && a.c < b.c);
export const order = (a: Pos, b: Pos): [Pos, Pos] => (before(b, a) ? [b, a] : [a, b]);
export const samePos = (a: Pos, b: Pos) => a.l === b.l && a.c === b.c;

/** Куски [a, b) строки */
export function slice(sp: Span[], a: number, b: number): Span[] {
  const out: Span[] = [];
  let pos = 0;
  for (const s of sp) {
    const s0 = pos, s1 = pos + s.text.length;
    pos = s1;
    if (s1 <= a || s0 >= b) continue;
    if (s.raw) {
      // неделимый: достаётся тому отрезку, где начинается
      if (s0 >= a && s0 < b) out.push(s);
      continue;
    }
    out.push({ ...s, text: s.text.slice(Math.max(0, a - s0), Math.min(s.text.length, b - s0)) });
  }
  return out;
}

/** Стиль, которым пишется новый текст в точке: как у символа слева (в начале строки — как у первого) */
export function typingStyle(sp: Span[], c: number): Style {
  let pos = 0;
  let prev: Span | null = null;
  for (const s of sp) {
    if (c > pos && c <= pos + s.text.length) {
      const st = styleOf(s);
      delete st.link; // ссылка не тянется на набранное после неё
      return st;
    }
    pos += s.text.length;
    prev = s;
  }
  if (!sp.length || c === 0) {
    const st = sp[0] && !sp[0].raw ? styleOf(sp[0]) : {};
    delete st.link;
    return st;
  }
  const st = prev ? styleOf(prev) : {};
  delete st.link;
  return st;
}

/** Позиция внутри куска «как есть» → его конец (dir 1) или начало (dir -1) */
function rawEdge(sp: Span[], c: number, dir: 1 | -1): number {
  let pos = 0;
  for (const s of sp) {
    const s1 = pos + s.text.length;
    if (s.raw && c > pos && c < s1) return dir > 0 ? s1 : pos;
    pos = s1;
  }
  return c;
}

/** Удалить [a, b) (позиции в любом порядке) */
export function remove(lines: Lines, p: Pos, q: Pos): { lines: Lines; at: Pos } {
  const [a0, b0] = order(p, q);
  // края внутри подстановки сдвигаются наружу от удаления: задетая частично подстановка остаётся
  const a = { l: a0.l, c: rawEdge(lines[a0.l], a0.c, 1) };
  const b = { l: b0.l, c: rawEdge(lines[b0.l], b0.c, -1) };
  if (a.l === b.l && a.c >= b.c) return { lines, at: a0 };
  const head = slice(lines[a.l], 0, a.c);
  const tail = slice(lines[b.l], b.c, Infinity);
  const out = [...lines.slice(0, a.l), tidy([...head, ...tail]), ...lines.slice(b.l + 1)];
  return { lines: out, at: { l: a.l, c: lineLen(head) } };
}

/** Вставить текст (может быть с переводами строк) стилем st (по умолчанию — как слева) */
export function insert(lines: Lines, at: Pos, text: string, st?: Style): { lines: Lines; at: Pos } {
  const sp = lines[at.l];
  const style = st ?? typingStyle(sp, at.c);
  const head = slice(sp, 0, at.c);
  const tail = slice(sp, at.c, Infinity);
  const parts = text.split('\n');
  const mid: Lines = parts.map((t) => (t ? [{ ...style, text: t }] : []));
  mid[0] = [...head, ...mid[0]];
  const last = mid.length - 1;
  const endC = lineLen(mid[last]);
  mid[last] = [...mid[last], ...tail];
  return { lines: [...lines.slice(0, at.l), ...mid.map(tidy), ...lines.slice(at.l + 1)], at: { l: at.l + last, c: endC } };
}

/** Применить стиль к выделению, которое может идти через несколько строк */
export function patch(lines: Lines, p: Pos, q: Pos, pt: Patch): Lines {
  const [a, b] = order(p, q);
  return lines.map((sp, l) => {
    if (l < a.l || l > b.l) return sp;
    const from = l === a.l ? a.c : 0;
    const to = l === b.l ? b.c : lineLen(sp);
    return patchRange(sp, from, to, pt);
  });
}

/** Все не «как есть» символы выделения имеют флаг */
export function hasFlag(lines: Lines, p: Pos, q: Pos, key: keyof Style): boolean {
  const [a, b] = order(p, q);
  let any = false;
  for (let l = a.l; l <= b.l; l++) {
    const from = l === a.l ? a.c : 0;
    const to = l === b.l ? b.c : lineLen(lines[l]);
    for (const s of slice(lines[l], from, to)) {
      if (s.raw) continue;
      any = true;
      if (!s[key]) return false;
    }
  }
  return any;
}

const WORD = /[\p{L}\p{N}_]/u;
/** Граница слова слева/справа (для Ctrl+Backspace / Ctrl+Delete) */
export function wordEdge(sp: Span[], c: number, dir: -1 | 1): number {
  const t = sp.map((s) => s.text).join('');
  let i = c;
  if (dir < 0) {
    while (i > 0 && !WORD.test(t[i - 1])) i--;
    while (i > 0 && WORD.test(t[i - 1])) i--;
  } else {
    while (i < t.length && !WORD.test(t[i])) i++;
    while (i < t.length && WORD.test(t[i])) i++;
  }
  return i;
}

/** Строки книги → модель; запись обратно сохраняет нетронутые строки байт в байт */
export const read = (src: string[]): Lines => (src.length ? src : ['']).map(parseLine);

export function write(lines: Lines, src: string[], caps: TextCaps): string[] {
  const keep = new Map<string, string>();
  for (const s of src) keep.set(JSON.stringify(parseLine(s)), s);
  return lines.map((sp) => keep.get(JSON.stringify(tidy(sp))) ?? writeLine(sp, caps));
}

/** Выделенный текст без оформления (для копирования) */
export function textOf(lines: Lines, p: Pos, q: Pos): string {
  const [a, b] = order(p, q);
  const out: string[] = [];
  for (let l = a.l; l <= b.l; l++) out.push(slice(lines[l], l === a.l ? a.c : 0, l === b.l ? b.c : Infinity).map((s) => s.text).join(''));
  return out.join('\n');
}
