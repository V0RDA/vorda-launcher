// Студия: translate — чистая логика панели: доли перевода, подписи, цена и лимит, проверка кодов в редакторе.
// Коды — тот же набор, что в ядре (studio_translate/fmt.rs) и на сайте (lib/studio-translate.mjs `tokensOf`).
import type { Counts, LineKind, Origin, Quota, RowFilter, RunStatus, SourceRow, Summary } from './types';

export const ORIGIN: Record<Origin, { label: string; tone: string }> = {
  mod: { label: 'в моде', tone: 'ok' },
  pack: { label: 'пак автора', tone: 'ok' },
  game: { label: 'игра', tone: 'ok' },
  same: { label: 'без перевода', tone: 'muted' },
  cache: { label: 'VORDA', tone: 'sky' },
  ai: { label: 'VORDA AI', tone: 'vio' },
  manual: { label: 'правка', tone: 'ac' },
  none: { label: 'английский', tone: 'muted' },
};

export const FILTERS: { id: RowFilter; label: string }[] = [
  { id: 'all', label: 'Все' },
  { id: 'none', label: 'Не переведено' },
  { id: 'ai', label: 'VORDA AI' },
  { id: 'manual', label: 'Вручную' },
  { id: 'unreviewed', label: 'Не проверено' },
  { id: 'problems', label: 'Ошибки кодов' },
];

/** Группы источников в сводке и в редакторе (сворачиваются): моды со скриптами KubeJS, квесты, книги. */
export const GROUPS: { kind: LineKind; label: string }[] = [
  { kind: 'lang', label: 'Моды' },
  { kind: 'quest', label: 'Квесты' },
  { kind: 'book', label: 'Книги' },
];

export interface SourceGroup {
  kind: LineKind;
  label: string;
  sources: SourceRow[];
  total: number;
  none: number;
}

/** Источники по группам в порядке GROUPS; порядок внутри группы — как пришёл из ядра; пустые группы не показываем. */
export function groupSources(sources: SourceRow[]): SourceGroup[] {
  return GROUPS.map((g) => {
    const list = sources.filter((s) => s.kind === g.kind);
    return { ...g, sources: list, total: list.reduce((a, s) => a + s.counts.total, 0), none: list.reduce((a, s) => a + s.counts.none, 0) };
  }).filter((g) => g.sources.length > 0);
}

/** Доли полосы: в моде (+ пак + игра + без букв), VORDA, VORDA AI, вручную — в процентах от всех строк. */
export function segments(c: Counts): { cls: string; pct: number; n: number; label: string }[] {
  const t = c.total || 1;
  const own = c.mod + c.pack + c.game + c.same;
  return [
    { cls: 'b-mod', n: own, label: 'в самих модах и игре' },
    { cls: 'b-cache', n: c.cache, label: 'готово у VORDA' },
    { cls: 'b-ai', n: c.ai, label: 'VORDA AI' },
    { cls: 'b-man', n: c.manual, label: 'вручную' },
  ].map((s) => ({ ...s, pct: (s.n / t) * 100 }));
}

export const russian = (c: Counts) => c.total - c.none;
export const percent = (c: Counts) => (c.total ? Math.floor((russian(c) / c.total) * 100) : 100);

const nf = new Intl.NumberFormat('ru-RU');
export const num = (n: number) => nf.format(n);

export function plural(n: number, one: string, few: string, many: string): string {
  const a = Math.abs(n) % 100;
  const b = a % 10;
  if (a > 10 && a < 20) return many;
  if (b === 1) return one;
  if (b >= 2 && b <= 4) return few;
  return many;
}
export const lines = (n: number) => `${num(n)} ${plural(n, 'строка', 'строки', 'строк')}`;

export function minutesText(m: number): string {
  if (m <= 1) return 'около минуты';
  if (m < 60) return `≈ ${m} ${plural(m, 'минута', 'минуты', 'минут')}`;
  const h = Math.round(m / 6) / 10;
  return `≈ ${String(h).replace('.', ',')} ч`;
}

/** Кнопку «Перевести сборку» в карточке показываем, когда на английском заметная часть (больше 5 %) и не меньше 50 строк. */
export function offerTranslate(s: Summary | null): boolean {
  return !!s && s.english >= 50 && s.percentEnglish > 5;
}

/** Хватит ли лимита: сколько новых строк уйдёт VORDA AI сегодня и что останется на завтра. */
export function quotaPlan(newLines: number, q: Quota | null): { today: number; later: number; text: string } {
  // daily 0 — лимит неизвестен (сайт без маршрута или нет связи, QUOTA_FALLBACK), а не «0 в сутки»
  if (!q || !(q.daily > 0)) return { today: newLines, later: 0, text: '' };
  const today = Math.min(newLines, Math.max(0, q.remaining));
  const later = newLines - today;
  const text = later > 0 ? `Сегодня — ${lines(today)}, остальное (${num(later)}) — завтра: лимит ${num(q.daily)} в сутки.` : `В пределах лимита: ${num(q.daily)} новых строк в сутки.`;
  return { today, later, text };
}

/** Остановлено самим игроком (ядро: «Остановлено. Уже переведённое сохранено.») — не ошибка. */
export const stoppedByUser = (text: string | null | undefined) => !!text && text.startsWith('Остановлено.');

/** Текст остановки для игрока: общий 404 сайта («Раздел не найден») значит, что на сайте ещё нет перевода Студии. */
export function stopText(text: string): string {
  if (/Раздел не найден/i.test(text)) return 'Перевод через VORDA AI ещё не включён на сайте — скоро заработает. Уже переведённое сохранено.';
  return text;
}

export function runText(s: RunStatus): string {
  if (s.error) return s.error;
  if (s.stopped) return stopText(s.stopped);
  if (s.running && s.phase === 'lookup') return 'Беру готовый перевод у VORDA…';
  if (s.running) return `VORDA AI переводит: ${num(s.done)} из ${num(s.total)}`;
  if (s.phase === 'done') return s.total ? `Готово: ${num(s.cache)} — готовое у VORDA, ${num(s.ai)} — VORDA AI${s.failed ? `, ${num(s.failed)} не прошли проверку` : ''}.` : 'Переводить нечего — всё уже на русском.';
  return '';
}

// ---------------------------------------------------------------------------------------------
// Коды форматирования (как в ядре)
// ---------------------------------------------------------------------------------------------

const STYLE = /[0-9a-fk-orA-FK-OR]/;
const digit = (c: string | undefined) => c !== undefined && c >= '0' && c <= '9';

/** %[n$][флаги][ширина][.точность]буква или %% (s — символы строки, i — позиция %). */
function printfLen(s: string[], i: number): number {
  if (s[i + 1] === '%') return 2;
  let j = i + 1;
  let k = j;
  while (digit(s[k])) k++;
  if (k > j && s[k] === '$') j = k + 1;
  while (s[j] !== undefined && '-#+ 0,('.includes(s[j])) j++;
  while (digit(s[j])) j++;
  if (s[j] === '.') {
    let p = j + 1;
    while (digit(s[p])) p++;
    if (p > j + 1) j = p;
  }
  return /^[a-zA-Z]$/.test(s[j] ?? '') ? j - i + 1 : 0;
}

/** {0}, {1,number}, {@pagebreak}, {image:…} — до 60 символов внутри, без вложенных скобок. */
function braceLen(s: string[], i: number): number {
  let end = -1;
  for (let k = i + 1; k < Math.min(s.length, i + 62); k++) {
    if (s[k] === '}') {
      end = k;
      break;
    }
  }
  if (end < 0) return 0;
  const inner = s.slice(i + 1, end).join('');
  if (!inner || inner.includes('{')) return 0;
  if (/^\d+(,[^]*)?$/.test(inner) || /^@[A-Za-z0-9_]+$/.test(inner) || inner.startsWith('image:')) return end - i + 1;
  return 0;
}

/** <b>, </b>, <br/> — латиница в начале, до 40 символов. */
function tagLen(s: string[], i: number): number {
  const start = s[i + 1] === '/' ? 2 : 1;
  if (!/^[A-Za-z]$/.test(s[i + start] ?? '')) return 0;
  for (let k = i + start; k < Math.min(s.length, i + 41); k++) {
    if (s[k] === '>') return k - i + 1;
    if (s[k] === '<' || s[k] === '\n') return 0;
  }
  return 0;
}

/** $(…) Patchouli, до 40 символов внутри. */
function macroLen(s: string[], i: number): number {
  for (let k = i + 2; k < Math.min(s.length, i + 43); k++) {
    if (s[k] === ')') return k - i + 1;
    if (s[k] === '(' || s[k] === '\n') return 0;
  }
  return 0;
}

/** Все коды строки по порядку: %s, {0}, §a, \n, перенос, <b>, $(item), {@pagebreak}; &a — только в квестах. */
export function tokens(text: string, kind: LineKind = 'lang'): string[] {
  const s = [...text];
  const out: string[] = [];
  let i = 0;
  while (i < s.length) {
    const c = s[i];
    let take = 0;
    if (c === '%') take = printfLen(s, i);
    else if (c === '{') take = braceLen(s, i);
    else if (c === '§' && STYLE.test(s[i + 1] ?? '')) take = 2;
    else if (c === '&' && kind === 'quest' && /^[0-9a-fk-or]$/.test(s[i + 1] ?? '')) take = 2;
    else if (c === '\\' && s[i + 1] === 'n') take = 2;
    else if (c === '\n') take = 1;
    else if (c === '<') take = tagLen(s, i);
    else if (c === '$' && s[i + 1] === '(') take = macroLen(s, i);
    if (take > 0) {
      out.push(s.slice(i, i + take).join(''));
      i += take;
    } else i++;
  }
  return out;
}

/** Что потерялось или лишнее: «нет {0}», «лишний %s» — или null. */
export function codesProblem(en: string, ru: string, kind: LineKind = 'lang'): string | null {
  const missing = tokens(en, kind);
  const extra: string[] = [];
  for (const t of tokens(ru, kind)) {
    const i = missing.indexOf(t);
    if (i >= 0) missing.splice(i, 1);
    else extra.push(t);
  }
  const show = (t: string) => t.replace(/\n/g, '↵');
  if (missing.length) return `нет ${show(missing[0])}`;
  if (extra.length) return `лишний ${show(extra[0])}`;
  return null;
}

/** Части строки для показа: коды подсвечены. */
export function pieces(text: string, kind: LineKind = 'lang'): { t: string; code: boolean }[] {
  const out: { t: string; code: boolean }[] = [];
  let rest = text;
  for (const tok of tokens(text, kind)) {
    const at = rest.indexOf(tok);
    if (at < 0) continue;
    if (at > 0) out.push({ t: rest.slice(0, at), code: false });
    out.push({ t: tok === '\n' ? '↵' : tok, code: true });
    rest = rest.slice(at + tok.length);
  }
  if (rest) out.push({ t: rest, code: false });
  return out;
}
