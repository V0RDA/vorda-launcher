// «Студия вдвоём», квесты: друг сохранил книгу (она уже на диске), а у меня несохранённые правки.
// Слияние в три стороны: base — книга, какой я её открыл; mine — моя правка; theirs — книга с правкой друга.
// По полям и по id (группы, главы, квесты, задачи, награды, ссылки, таблицы): где менял один — его значение;
// где оба по-разному — пока моё, и это конфликт с выбором «Оставить моё» / «Взять у друга».
// Служебное (revs, формат, язык, problems) — всегда из theirs: после слияния сохранение не упрётся в
// «Файл … изменился после открытия Студии».
import { plain } from './logic';
import type { Book, Chapter, Quest } from './types';

type Obj = Record<string, unknown>;

export interface BookConflict {
  /** стабильный ключ для списка */
  key: string;
  /** «Квест «Пресс»», «Глава «Начало» · ссылка 2» */
  where: string;
  /** «название», «описание», «квест целиком» */
  field: string;
  mine: string;
  theirs: string;
  /** взять значение друга в книгу b (по умолчанию в слиянии стоит моё) */
  take: (b: Book) => void;
}

export interface Merged {
  book: Book;
  conflicts: BookConflict[];
}

const FIELD: Record<string, string> = {
  title: 'название',
  subtitle: 'подзаголовок',
  description: 'описание',
  deps: 'связи',
  icon: 'иконка',
  optional: 'необязательный',
  hideLines: 'линии связей',
  size: 'размер',
  shape: 'форма',
  pos: 'место на холсте',
  chapter: 'глава',
  order: 'порядок',
  group: 'группа',
  defaultShape: 'форма по умолчанию',
  images: 'картинки на холсте',
  items: 'предметы',
  filename: 'файл',
  count: 'количество',
  item: 'предмет',
  type: 'вид',
  target: 'цель',
  command: 'команда',
  table: 'таблица',
  consume: 'забирать предметы',
  linked: 'квест',
};
/** производные от названия — без своих конфликтов */
const QUIET = new Set(['shown', 'label']);
/** вложенные списки по id */
const LISTS: Record<string, string> = { tasks: 'задача', rewards: 'награда', links: 'ссылка', groups: 'группа', tables: 'таблица' };
const GONE = 'удалено';

function stable(v: unknown): string {
  if (v === undefined) return 'u';
  return JSON.stringify(v, (_k, x) => (x && typeof x === 'object' && !Array.isArray(x) ? Object.fromEntries(Object.keys(x).sort().map((k) => [k, x[k]])) : x));
}
const same = (a: unknown, b: unknown) => stable(a) === stable(b);
const clone = <T>(v: T): T => (v === undefined ? v : JSON.parse(JSON.stringify(v)));
const short = (s: string) => (s.length > 90 ? s.slice(0, 88) + '…' : s);

function show(k: string, v: unknown): string {
  if (v === undefined) return GONE;
  if (v === null || v === '') return '—';
  if (typeof v === 'boolean') return v ? 'да' : 'нет';
  if (typeof v === 'number') return String(v);
  if (typeof v === 'string') return short(plain(v)) || '—';
  if (k === 'pos' && Array.isArray(v)) return v.join(', ');
  if (Array.isArray(v)) return v.length ? short(v.map((x) => (typeof x === 'string' ? plain(x) : itemText(x))).join(' / ')) : '—';
  return itemText(v);
}
function itemText(v: unknown): string {
  const o = (v ?? {}) as Obj;
  const it = o.item as { id: string; count: number } | null | undefined;
  if (typeof o.id === 'string' && typeof o.count === 'number' && !('type' in o)) return `${o.id} ×${o.count}`;
  const t = typeof o.title === 'string' ? plain(o.title).trim() : '';
  return short(t || (it ? `${it.id} ×${it.count}` : '') || (o.target as string) || (o.type as string) || '…');
}

interface Ctx {
  out: (BookConflict & { ch?: string })[];
}

/** Поля объекта: m и t есть, b — может не быть (оба добавили с одним id — бывает только у ссылок/задач) */
function fields(b: Obj | undefined, m: Obj, t: Obj, where: string, key: string, set: (bk: Book, f: string, v: unknown) => void, locate: (bk: Book) => Obj | null, cx: Ctx, ch?: string): Obj {
  const out: Obj = { ...t };
  for (const k of new Set([...Object.keys(m), ...Object.keys(t)])) {
    const [bv, mv, tv] = [b?.[k], m[k], t[k]];
    if (same(mv, bv)) continue; // менял только друг (или никто) — уже его
    if (same(tv, bv) || same(mv, tv) || QUIET.has(k)) {
      if (mv === undefined) delete out[k];
      else out[k] = mv;
      continue;
    }
    if (LISTS[k] && idList(bv ?? []) && idList(mv) && idList(tv)) {
      out[k] = list((bv ?? []) as Obj[], mv as Obj[], tv as Obj[], k, (_o, n) => `${where} · ${LISTS[k]} ${n}`, key, locate, cx, ch);
      continue;
    }
    out[k] = mv;
    cx.out.push({ key: `${key}/${k}`, where, field: FIELD[k] ?? k, mine: show(k, mv), theirs: show(k, tv), take: (bk) => set(bk, k, clone(tv)), ch });
  }
  return out;
}

const idList = (v: unknown): v is Obj[] => Array.isArray(v) && v.every((x) => x && typeof x === 'object' && typeof (x as Obj).id === 'string' && (x as Obj).id !== '');

/** whereOf — подпись элемента: «Квест «…» · задача 2», «Группа «Начало»» */
function list(b: Obj[], m: Obj[], t: Obj[], k: string, whereOf: (o: Obj, n: number) => string, key: string, parent: (bk: Book) => Obj | null, cx: Ctx, ch?: string): Obj[] {
  const label = LISTS[k] ?? "элемент";
  const map = (l: Obj[]) => new Map(l.map((x) => [x.id as string, x]));
  const [B, M, T] = [map(b), map(m), map(t)];
  const arr = (bk: Book) => (parent(bk)?.[k] as Obj[] | undefined) ?? null;
  const out: Obj[] = [];
  for (const id of [...M.keys(), ...[...T.keys()].filter((x) => !M.has(x))]) {
    const [bi, mi, ti] = [B.get(id), M.get(id), T.get(id)];
    const what = whereOf((mi ?? ti ?? bi)!, out.length + 1);
    const ikey = `${key}/${k}:${id}`;
    if (mi && ti) {
      const locate = (bk: Book) => arr(bk)?.find((x) => x.id === id) ?? null;
      out.push(fields(bi, mi, ti, what, ikey, (bk, f, v) => {
        const x = locate(bk);
        if (x) x[f] = v;
      }, locate, cx, ch));
    } else if (!mi) {
      if (!bi) out.push(ti!); // друг добавил
      else if (!same(ti, bi)) {
        // я убрал, а друг правил — пока убрано
        const tv = clone(ti!);
        cx.out.push({ key: ikey, where: what, field: `${label} целиком`, mine: GONE, theirs: itemText(tv), take: (bk) => { const a = arr(bk); if (a && !a.some((x) => x.id === id)) a.push(clone(tv)); }, ch });
      }
    } else if (!bi) out.push(mi); // я добавил
    else if (!same(mi, bi)) {
      // друг убрал, а я правил — пока моё
      out.push(mi);
      cx.out.push({ key: ikey, where: what, field: `${label} целиком`, mine: itemText(mi), theirs: GONE, take: (bk) => { const a = arr(bk); const i = a?.findIndex((x) => x.id === id) ?? -1; if (a && i >= 0) a.splice(i, 1); }, ch });
    }
  }
  return out;
}

// ---------- квесты: по всей книге (квест может переехать в другую главу) ----------

type QF = Obj & { chapter: string };
const toQ = (q: Quest, chapter: string): QF => {
  const { x, y, ...rest } = q;
  return { ...(rest as unknown as Obj), pos: [x, y], chapter };
};
const fromQ = (o: Obj): Quest => {
  const { pos, chapter: _c, ...rest } = o;
  const [x, y] = (pos as number[]) ?? [0, 0];
  return { ...(rest as unknown as Quest), x, y };
};
/** порядок ключей как у образца: «есть ли правки» в панели сравнивает JSON-строки */
function like<T>(tmpl: object | undefined, o: T): T {
  if (!tmpl) return o;
  const src = o as unknown as Obj;
  const out: Obj = {};
  for (const k of Object.keys(tmpl)) if (k in src) out[k] = src[k];
  for (const k of Object.keys(src)) if (!(k in out)) out[k] = src[k];
  return out as T;
}
const quests = (bk: Book) => new Map(bk.chapters.flatMap((c) => c.quests.map((q) => [q.id, toQ(q, c.id)] as const)));

function findQ(bk: Book, id: string): [Chapter, number] | null {
  for (const c of bk.chapters) {
    const i = c.quests.findIndex((q) => q.id === id);
    if (i >= 0) return [c, i];
  }
  return null;
}
function setQ(bk: Book, id: string, f: string, v: unknown) {
  const at = findQ(bk, id);
  if (!at) return;
  const [c, i] = at;
  const q = c.quests[i] as unknown as Obj;
  if (f === 'pos') [q.x, q.y] = v as number[];
  else if (f === 'chapter') {
    const to = bk.chapters.find((x) => x.id === v);
    if (to && to !== c) to.quests.push(...c.quests.splice(i, 1));
  } else q[f] = v;
}
function putQ(bk: Book, q: QF) {
  if (findQ(bk, q.id as string)) return;
  bk.chapters.find((c) => c.id === q.chapter)?.quests.push(fromQ(clone(q)));
}
function dropQ(bk: Book, id: string) {
  const at = findQ(bk, id);
  if (at) at[0].quests.splice(at[1], 1);
}

const chapterBody = (c: Chapter): Obj => {
  const { quests: _q, ...rest } = c;
  return rest as unknown as Obj;
};

/**
 * Слить свою несохранённую книгу с книгой, которую только что записал друг.
 * nameOf — как подписать квест в конфликте (по умолчанию название или id).
 */
export function mergeBooks(base: Book, mine: Book, theirs: Book, nameOf: (q: Quest) => string = (q) => plain(q.shown ?? q.title).trim() || q.id): Merged {
  const cx: Ctx = { out: [] };
  const book = clone(theirs);
  const root = (bk: Book) => bk as unknown as Obj;
  const setRoot = (bk: Book, f: string, v: unknown) => ((bk as unknown as Obj)[f] = v);

  // заголовок книги, форма по умолчанию
  for (const f of ['title', 'defaultShape'] as const) {
    const r = fields({ [f]: base[f] }, { [f]: mine[f] }, { [f]: theirs[f] }, 'Книга', 'book', setRoot, root, cx);
    (book as unknown as Obj)[f] = r[f];
  }
  // группы и таблицы наград — списки по id
  const named = (title: string) => (o: Obj) => `${title} «${plain(String(o.shown ?? o.title ?? "")).trim() || o.id}»`;
  for (const [k, title] of [["groups", "Группа"], ["tables", "Таблица наград"]] as const) {
    const [b, m, t] = [base[k], mine[k], theirs[k]] as unknown as Obj[][];
    (book as unknown as Obj)[k] = list(b, m, t, k, named(title), "book", root, cx);
  }

  // главы: поля без квестов; «правила главу» — и когда правила квесты в ней
  const [qb, qm, qt] = [quests(base), quests(mine), quests(theirs)];
  const touched = (side: Map<string, QF>, other: Map<string, QF>) => {
    const s = new Set<string>();
    for (const [id, q] of side) if (!same(q, other.get(id))) s.add(q.chapter);
    for (const [id, q] of other) if (!side.has(id)) s.add(q.chapter);
    return s;
  };
  const mineTouched = touched(qm, qb);
  const theirsTouched = touched(qt, qb);
  const [cb, cm, ct] = [base, mine, theirs].map((bk) => new Map(bk.chapters.map((c) => [c.id, c])));
  const qTmpl = new Map([...[mine, theirs].flatMap((bk) => bk.chapters.flatMap((c) => c.quests.map((x) => [x.id, x] as const)))]);
  const chapters: Chapter[] = [];
  /** друг удалил главу, а я её правил — глава остаётся с моими квестами */
  const rescued = new Set<string>();
  /** я удалил главу, а друг её правил — пока убрана */
  const dropped = new Set<string>();
  const chName = (c: Chapter) => `Глава «${plain(c.shown ?? c.title).trim() || c.filename || c.id}»`;
  for (const id of [...cm.keys(), ...[...ct.keys()].filter((x) => !cm.has(x))]) {
    const [b, m, t] = [cb.get(id), cm.get(id), ct.get(id)];
    if (m && t) {
      const locate = (bk: Book) => (bk.chapters.find((c) => c.id === id) as unknown as Obj) ?? null;
      const f = fields(b && chapterBody(b), chapterBody(m), chapterBody(t), chName(m), `ch:${id}`, (bk, k, v) => {
        const c = locate(bk);
        if (c) c[k] = v;
      }, locate, cx, id);
      chapters.push(like(t, { ...(f as unknown as Chapter), quests: [] }));
    } else if (!m) {
      if (!b) chapters.push({ ...t!, quests: [] });
      else if (!same(chapterBody(t!), chapterBody(b)) || theirsTouched.has(id)) {
        dropped.add(id);
        const tv = clone(t!);
        cx.out.push({ key: `ch:${id}`, where: chName(tv), field: 'глава целиком', mine: GONE, theirs: `${tv.quests.length} квестов`, take: (bk) => {
          if (bk.chapters.some((c) => c.id === id)) return;
          bk.chapters.push({ ...tv, quests: tv.quests.filter((q) => !findQ(bk, q.id)) });
        } });
      }
    } else if (!b) chapters.push({ ...m, quests: [] });
    else if (!same(chapterBody(m), chapterBody(b)) || mineTouched.has(id)) {
      rescued.add(id);
      chapters.push({ ...m, quests: [] });
      cx.out.push({ key: `ch:${id}`, where: chName(m), field: 'глава целиком', mine: `${m.quests.length} квестов`, theirs: GONE, take: (bk) => {
        const i = bk.chapters.findIndex((c) => c.id === id);
        if (i >= 0) bk.chapters.splice(i, 1);
      } });
    }
  }

  // квесты
  const qName = (q: QF) => `Квест «${nameOf(fromQ(q))}»`;
  const merged = new Map<string, QF>();
  for (const id of [...qm.keys(), ...[...qt.keys()].filter((x) => !qm.has(x))]) {
    const [b, m, t] = [qb.get(id), qm.get(id), qt.get(id)];
    if (m && t) {
      const locate = (bk: Book) => {
        const at = findQ(bk, id);
        return at ? (at[0].quests[at[1]] as unknown as Obj) : null;
      };
      merged.set(id, fields(b, m, t, qName(m), `q:${id}`, (bk, f, v) => setQ(bk, id, f, v), locate, cx, undefined) as QF);
    } else if (!m) {
      if (!b) merged.set(id, t!); // друг добавил
      else if (!same(t, b) && !dropped.has(t!.chapter)) {
        const tv = clone(t!);
        cx.out.push({ key: `q:${id}`, where: qName(tv), field: 'квест целиком', mine: GONE, theirs: 'есть, с правкой', take: (bk) => putQ(bk, tv), ch: tv.chapter });
      }
    } else if (!b) merged.set(id, m); // я добавил
    else if (!same(m, b) || rescued.has(m.chapter)) {
      merged.set(id, m);
      if (!rescued.has(m.chapter)) cx.out.push({ key: `q:${id}`, where: qName(m), field: 'квест целиком', mine: 'есть, с правкой', theirs: GONE, take: (bk) => dropQ(bk, id), ch: m.chapter });
    }
  }
  // раскладка по главам: мой порядок, потом добавленное другом
  const order = new Map<string, number>();
  for (const bk of [mine, theirs]) for (const c of bk.chapters) for (const q of c.quests) if (!order.has(q.id)) order.set(q.id, order.size);
  const byCh = new Map(chapters.map((c) => [c.id, c]));
  for (const q of [...merged.values()].sort((a, b) => order.get(a.id as string)! - order.get(b.id as string)!)) byCh.get(q.chapter)?.quests.push(like(qTmpl.get(q.id as string), fromQ(q)));
  book.chapters = chapters;

  // конфликты внутри глав, которых в итоге нет, не показываем — их закрывает выбор по главе
  const conflicts = cx.out.filter((c) => !c.ch || c.key.startsWith('ch:') || byCh.has(c.ch));
  return { book, conflicts: conflicts.map(({ ch: _ch, ...c }) => c) };
}

/** Тема FTB Quests (ключ → значение): по ключам, где менял один — его, где оба — моё. */
export function mergeTheme(base: Record<string, string>, mine: Record<string, string>, theirs: Record<string, string>): Record<string, string> {
  const out = { ...theirs };
  for (const k of new Set([...Object.keys(mine), ...Object.keys(base)])) if ((mine[k] ?? '') !== (base[k] ?? '')) out[k] = mine[k] ?? '';
  return out;
}
