// Студия вдвоём: чистая логика — разбор сообщений друга (чужие данные — проверяем всё), цвета участников,
// подписи «кто что делает», журнал по модулям, показ значений в конфликте.
import type { ConflictView, Here, Member, ModuleId, Msg, Op } from './types';
import { MODULES } from './types';

export const MODULE_TITLE: Record<ModuleId, string> = {
  quests: 'Квесты',
  world: 'Мир и спавн',
  recipes: 'Рецепты',
  translate: 'Перевод',
  publish: 'Проверка и выпуск',
};

/** Предел одного сообщения: снимок документов при входе может быть большим (перевод), остальное — маленькое. */
export const MSG_LIMIT = 48 * 1024 * 1024;
const NICK = /^[A-Za-z0-9_\-.а-яА-ЯёЁ ]{1,24}$/;
const AVATARS = ['traveler', 'knight', 'mage', 'fox', 'creeper', 'ender'];

const isObj = (x: unknown): x is Record<string, unknown> => typeof x === 'object' && x !== null && !Array.isArray(x);
const str = (x: unknown, max: number): x is string => typeof x === 'string' && x.length <= max;
const isModule = (x: unknown): x is ModuleId => typeof x === 'string' && (MODULES as string[]).includes(x);

export function validOp(x: unknown): x is Op {
  if (!isObj(x)) return false;
  return (
    str(x.id, 40) &&
    /^[A-Za-z0-9_-]+$/.test(x.id) &&
    str(x.by, 24) &&
    typeof x.seq === 'number' &&
    typeof x.at === 'number' &&
    isModule(x.m) &&
    (x.k === 'set' || x.k === 'add' || x.k === 'del') &&
    str(x.path, 300) &&
    str(x.label ?? '', 400) &&
    (x.undoes === undefined || x.undoes === null || typeof x.undoes === 'number')
  );
}

function validHere(x: unknown): x is Here {
  if (!isObj(x)) return false;
  if (x.m !== undefined && !isModule(x.m)) return false;
  if (x.scope !== undefined && !str(x.scope, 80)) return false;
  if (x.sel !== undefined && !str(x.sel, 80)) return false;
  if (x.doing !== undefined && !str(x.doing, 120)) return false;
  if (x.cur !== undefined && !(Array.isArray(x.cur) && x.cur.length === 2 && x.cur.every((n) => typeof n === 'number' && Number.isFinite(n) && Math.abs(n) < 1e6))) return false;
  return true;
}

function validMember(x: unknown): x is Member {
  return isObj(x) && str(x.nick, 24) && NICK.test(x.nick) && AVATARS.includes(x.avatar as string) && typeof x.host === 'boolean';
}

function validConflict(x: unknown): x is ConflictView {
  return isObj(x) && validOp(x.op) && (x.nowBy === null || x.nowBy === undefined || str(x.nowBy, 24)) && str(x.label ?? '', 400);
}

/** Разбор сообщения из канала. Всё, что не по договору, — отбрасываем молча. */
export function parseMsg(raw: unknown): Msg | null {
  if (typeof raw !== 'string' || raw.length > MSG_LIMIT) return null;
  let x: unknown;
  try {
    x = JSON.parse(raw);
  } catch {
    return null;
  }
  if (!isObj(x) || typeof x.t !== 'string') return null;
  switch (x.t) {
    case 'hello':
      return x.v === 1 && str(x.nick, 24) && NICK.test(x.nick) && AVATARS.includes(x.avatar as string) && str(x.slug, 120) && str(x.pack, 128) ? (x as Msg) : null;
    case 'welcome':
      return str(x.host, 24) && Array.isArray(x.members) && x.members.every(validMember) && isObj(x.docs) && Object.keys(x.docs).every(isModule) && Array.isArray(x.journal) && x.journal.every(validOp) ? (x as Msg) : null;
    case 'ops':
      return Array.isArray(x.batch) && x.batch.length > 0 && x.batch.length <= 5000 && x.batch.every(validOp) && new Set(x.batch.map((o) => (o as Op).m)).size === 1 ? (x as Msg) : null;
    case 'applied':
      return Array.isArray(x.ops) && x.ops.length <= 5000 && x.ops.every((o) => validOp(o) && (o as Op).seq > 0) ? (x as Msg) : null;
    case 'conflict':
      return Array.isArray(x.conflicts) && x.conflicts.length <= 5000 && x.conflicts.every(validConflict) ? (x as Msg) : null;
    case 'rejected':
      return str(x.why, 300) ? (x as Msg) : null;
    case 'here':
      return str(x.nick, 24) && validHere(x.here) ? (x as Msg) : null;
    case 'members':
      return Array.isArray(x.members) && x.members.length <= 4 && x.members.every(validMember) ? (x as Msg) : null;
    case 'file':
      return isModule(x.m) && str(x.name, 96) && /^[A-Za-z0-9_\-.]+$/.test(x.name) && !x.name.includes('..') && str(x.data, 90 * 1024 * 1024) ? (x as Msg) : null;
    case 'bye':
      return str(x.nick, 24) && (x.why === undefined || ['left', 'kicked', 'closed', 'pack'].includes(x.why as string)) ? (x as Msg) : null;
    default:
      return null;
  }
}

/** Свой цвет у каждого участника — один и тот же у всех (по нику). Палитра под тёмную тему лаунчера. */
const COLORS = ['#f0a35e', '#6cc4a1', '#7aa7f0', '#e98bb8', '#c6b25a', '#a58cf0'];
export function colorOf(nick: string): string {
  let h = 0;
  for (const ch of nick.toLowerCase()) h = (h * 31 + ch.codePointAt(0)!) >>> 0;
  return COLORS[h % COLORS.length];
}

/** «Миша правит главу «Приезд»», «Миша в Рецептах», «Миша смотрит». */
export function doingWhat(m: Member): string {
  if (m.doing) return m.doing;
  if (m.m) return `в разделе «${MODULE_TITLE[m.m]}»`;
  return 'в Студии';
}
export function doingText(m: Member, me: string): string {
  return `${m.nick === me ? 'Ты' : m.nick} ${doingWhat(m)}`;
}

/** Ушёл ли участник «в тень»: нет сигналов дольше 20 с (вкладку свернули, сеть пропала). */
export const AWAY_MS = 20_000;
export function away(m: Member, now: number): boolean {
  return now - m.seen > AWAY_MS;
}

/** Показ значения в конфликте и журнале — коротко и по-человечески. */
export function valueText(v: unknown): string {
  if (v === null || v === undefined) return 'нет (удалено)';
  if (typeof v === 'boolean') return v ? 'вкл' : 'выкл';
  if (typeof v === 'number') return String(v);
  if (typeof v === 'string') return v.length > 60 ? `«${v.slice(0, 60)}…»` : `«${v}»`;
  if (Array.isArray(v)) return v.every((x) => typeof x === 'number') && v.length <= 4 ? v.join(', ') : `${v.length} шт.`;
  if (isObj(v)) {
    const name = ['title', 'name', 'ru', 'item', 'id'].map((k) => v[k]).find((x) => typeof x === 'string' && x);
    return name ? `«${String(name).slice(0, 60)}»` : 'объект';
  }
  return String(v);
}

export function timeText(at: number, now = Date.now()): string {
  const d = new Date(at);
  const hm = d.toLocaleTimeString('ru-RU', { hour: '2-digit', minute: '2-digit' });
  const today = new Date(now).toDateString() === d.toDateString();
  return today ? hm : `${d.toLocaleDateString('ru-RU', { day: 'numeric', month: 'short' })}, ${hm}`;
}

export interface JournalRow {
  op: Op;
  undone: boolean;
  /** можно отменить: не отмена и ещё не отменена */
  canUndo: boolean;
}

/** Журнал для показа: свежие сверху, с отметкой «отменено», фильтр по модулю и автору. */
export function journalRows(ops: Op[], filter: { m?: ModuleId | null; by?: string | null } = {}): JournalRow[] {
  const undone = new Set(ops.filter((o) => o.undoes).map((o) => o.undoes!));
  return ops
    .filter((o) => (!filter.m || o.m === filter.m) && (!filter.by || o.by === filter.by))
    .slice()
    .sort((a, b) => b.seq - a.seq)
    .map((op) => ({ op, undone: undone.has(op.seq), canUndo: !op.undoes && !undone.has(op.seq) }));
}

/** Объединить журнал с новыми правками (без повторов по номеру). */
export function mergeJournal(have: Op[], fresh: Op[], limit = 5000): Op[] {
  const seen = new Set(have.map((o) => o.seq));
  const out = have.concat(fresh.filter((o) => o.seq > 0 && !seen.has(o.seq))).sort((a, b) => a.seq - b.seq);
  return out.length > limit ? out.slice(out.length - limit) : out;
}

/** Объект из подписи правки: всё до первого «: » вне кавычек «» — в названии квеста бывает своё двоеточие (тест 08.12). */
export function objectOf(label: string): string {
  let depth = 0;
  for (let i = 0; i < label.length; i++) {
    const ch = label[i];
    if (ch === '«') depth++;
    else if (ch === '»') depth = Math.max(0, depth - 1);
    else if (ch === ':' && depth === 0 && /\s/.test(label[i + 1] ?? '')) return label.slice(0, i);
  }
  return label;
}

/** Текст карточки конфликта: «Вы оба меняли …», что у тебя и что у друга. */
export function conflictText(c: ConflictView): { title: string; mine: string; theirs: string; who: string } {
  const who = c.nowBy ?? 'друг';
  // «Квест «Хлеб»: название «…» → «…»» → «Квест «Хлеб»»; без подписи — раздел
  const what = objectOf(c.label.replace(/^Отмена: /, '')) || MODULE_TITLE[c.op.m];
  const title = c.now === null || c.now === undefined ? `${who} удалил то, что ты меняешь: ${what}` : `Вы оба меняли: ${what}`;
  return { title, mine: valueText(c.op.after), theirs: valueText(c.now), who };
}

/** Квесты, которые сейчас правят друзья (для аватарок над квестами): id квеста → участники. */
export function marksBy(members: Member[], me: string, m: ModuleId, scope?: string): Map<string, Member[]> {
  const out = new Map<string, Member[]>();
  for (const x of members) {
    if (x.nick === me || x.m !== m || !x.sel || (scope && x.scope !== scope)) continue;
    out.set(x.sel, [...(out.get(x.sel) ?? []), x]);
  }
  return out;
}

/** Присутствие шлём не чаще раза в 100 мс; курсор округляем — меньше сообщений при дрожании мыши. */
export function throttle<T>(fn: (x: T) => void, ms = 100): (x: T) => void {
  let last = 0;
  let pending: T | null = null;
  let timer: ReturnType<typeof setTimeout> | null = null;
  return (x: T) => {
    const now = Date.now();
    if (now - last >= ms) {
      last = now;
      fn(x);
      return;
    }
    pending = x;
    timer ??= setTimeout(() => {
      timer = null;
      last = Date.now();
      if (pending !== null) fn(pending);
      pending = null;
    }, ms - (now - last));
  };
}
