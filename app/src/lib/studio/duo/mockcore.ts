// Студия вдвоём: мок ядра для превью и тестов интерфейса — те же правила, что в src-tauri/src/studio_duo
// (пути с ключами, сверка «было», всё-или-ничего, отмена), но документы в памяти. В лаунчере не используется.
import type { ConflictView, ModuleId, Op, Reply } from './types';

type Step = { f: string } | { k: string };

const KEYS: Partial<Record<ModuleId, Record<string, string>>> = {
  quests: { groups: 'id', chapters: 'id', quests: 'id', tasks: 'id', rewards: 'id', links: 'id', tables: 'id' },
  recipes: { recipes: 'name', unify: 'material', loot: 'table', ores: 'feature', spawns: 'entity', trades: 'id', removed: '.' },
};
/** Ключ элемента; '.' — сам элемент (убранные рецепты — множество id), как path::SELF_KEY в ядре. */
const keyOf = (e: unknown, kf: string) => String(kf === '.' ? e : (e as Record<string, unknown>)?.[kf]);
const NOUN: Record<string, string> = { chapters: 'Глава', quests: 'Квест', tasks: 'Задача', rewards: 'Награда', recipes: 'Рецепт', loot: 'Добыча', lines: 'Строка' };
const FIELD: Record<string, string> = {
  title: 'название',
  description: 'описание',
  x: 'место на холсте',
  y: 'место на холсте',
  count: 'количество',
  spawn: 'точка спавна',
  rules: 'правила',
  kit: 'стартовый набор',
  summary: 'коротко о сборке',
};
const TITLE: Record<ModuleId, string> = { quests: 'Квесты', world: 'Мир и спавн', recipes: 'Рецепты', translate: 'Перевод', publish: 'Проверка и выпуск' };

export function parse(p: string): Step[] {
  const out: Step[] = [];
  const re = /([A-Za-z0-9_]+)|\[([^\]]+)\]|\./g;
  let m: RegExpExecArray | null;
  while ((m = re.exec(p))) {
    if (m[1]) out.push({ f: m[1] });
    else if (m[2]) out.push({ k: m[2] });
  }
  return out;
}

const name = (s: Step) => ('f' in s ? s.f : s.k);
const eq = (a: unknown, b: unknown) => JSON.stringify(a ?? null) === JSON.stringify(b ?? null);
const clone = <T>(x: T): T => (x === undefined ? x : JSON.parse(JSON.stringify(x)));

export function get(doc: unknown, p: Step[], m: ModuleId): unknown {
  let cur: unknown = doc;
  let parent = '';
  for (const s of p) {
    if (Array.isArray(cur)) {
      const kf = KEYS[m]?.[parent];
      cur = kf && 'k' in s ? cur.find((e) => keyOf(e, kf) === s.k) : undefined;
    } else if (cur && typeof cur === 'object') cur = (cur as Record<string, unknown>)[name(s)];
    else return undefined;
    parent = name(s);
  }
  return cur;
}

export function put(doc: Record<string, unknown>, p: Step[], val: unknown, m: ModuleId) {
  let cur: unknown = doc;
  let parent = '';
  for (let i = 0; i < p.length; i++) {
    const s = p[i];
    const last = i === p.length - 1;
    if (Array.isArray(cur)) {
      const kf = KEYS[m]?.[parent];
      if (!kf || !('k' in s)) throw new Error('Путь правки не совпадает с документом.');
      const at = cur.findIndex((e) => keyOf(e, kf) === s.k);
      if (last) {
        if (val === null || val === undefined) {
          if (at >= 0) cur.splice(at, 1);
        } else if (at >= 0) cur[at] = val;
        else cur.push(val);
        return;
      }
      cur = cur[at];
    } else if (cur && typeof cur === 'object') {
      const o = cur as Record<string, unknown>;
      if (last) {
        if (val === null || val === undefined) delete o[name(s)];
        else o[name(s)] = val;
        return;
      }
      o[name(s)] ??= {};
      cur = o[name(s)];
    } else throw new Error('Нет элемента — его удалили.');
    parent = name(s);
  }
}

function short(v: unknown): string {
  if (v === null || v === undefined) return '—';
  if (typeof v === 'boolean') return v ? 'вкл' : 'выкл';
  if (typeof v === 'string') return `«${v.slice(0, 40)}»`;
  if (Array.isArray(v)) return v.every((x) => typeof x === 'number') ? v.join(', ') : `${v.length} шт.`;
  if (typeof v === 'object') return '…';
  return String(v);
}

export function label(op: Op, doc: unknown): string {
  const p = parse(op.path);
  let place = TITLE[op.m];
  let lastObj = 0;
  for (let i = 1; i < p.length; i++) {
    const prev = name(p[i - 1]);
    if ('k' in p[i] && NOUN[prev]) {
      const el = (get(doc, p.slice(0, i + 1), op.m) ?? (op.after as Record<string, unknown>)) as Record<string, unknown> | undefined;
      const t = el && typeof el === 'object' ? (el.title ?? el.name) : null;
      place = t ? `${NOUN[prev]} «${t}»` : NOUN[prev];
      lastObj = i + 1;
    }
  }
  const rest = p.slice(lastObj).map((s) => ('f' in s ? (FIELD[s.f] ?? s.f) : s.k));
  let what: string;
  if (!rest.length && op.k === 'add') what = `Добавлено: ${place[0].toLowerCase()}${place.slice(1)}`;
  else if (!rest.length && op.k === 'del') what = `Удалено: ${place[0].toLowerCase()}${place.slice(1)}`;
  else what = `${place}${rest.length ? ': ' + rest.join(' → ') : ''} ${short(op.before)} → ${short(op.after)}`;
  return op.undoes ? `Отмена: ${what}` : what;
}

/** Ядро-заглушка одной копии сборки: документы, база (согласованное), журнал. */
export class MockCore {
  docs: Partial<Record<ModuleId, Record<string, unknown>>> = {};
  base: Partial<Record<ModuleId, Record<string, unknown>>> = {};
  journal: Op[] = [];
  #n = 0;

  constructor(docs: Partial<Record<ModuleId, Record<string, unknown>>>) {
    this.docs = clone(docs);
    this.base = clone(docs);
  }

  id() {
    return `m${Date.now().toString(36)}${(this.#n++).toString(36)}`;
  }

  snapshot() {
    return clone(this.docs);
  }

  adopt(docs: Partial<Record<ModuleId, unknown>>) {
    for (const [m, d] of Object.entries(docs)) {
      this.docs[m as ModuleId] = clone(d as Record<string, unknown>);
      this.base[m as ModuleId] = clone(d as Record<string, unknown>);
    }
  }

  /** Правка «в панели»: меняем документ, как будто модуль сохранил. */
  edit(m: ModuleId, path: string, value: unknown) {
    const d = (this.docs[m] ??= {});
    put(d, parse(path), clone(value), m);
  }

  /** Свои правки: разница между базой и документом — в моке только листья (достаточно для превью). */
  local(m: ModuleId, by: string): Op[] {
    const out: Op[] = [];
    const walk = (b: unknown, a: unknown, path: string, parent: string) => {
      if (eq(b, a)) return;
      const kf = KEYS[m]?.[parent];
      if (Array.isArray(b) && Array.isArray(a) && kf) {
        const key = (e: unknown) => keyOf(e, kf);
        for (const e of b) {
          const other = a.find((x) => key(x) === key(e));
          if (other === undefined) out.push(this.#op(m, by, `${path}[${key(e)}]`, e, null));
          else walk(e, other, `${path}[${key(e)}]`, '');
        }
        for (const e of a) if (!b.some((x) => key(x) === key(e))) out.push(this.#op(m, by, `${path}[${key(e)}]`, null, e));
        return;
      }
      if (b && a && typeof b === 'object' && typeof a === 'object' && !Array.isArray(b) && !Array.isArray(a)) {
        const keys = new Set([...Object.keys(b), ...Object.keys(a)]);
        for (const k of keys) {
          const seg = /^[A-Za-z0-9_]+$/.test(k) ? (path ? `${path}.${k}` : k) : `${path}[${k}]`;
          walk((b as Record<string, unknown>)[k], (a as Record<string, unknown>)[k], seg, k);
        }
        return;
      }
      out.push(this.#op(m, by, path, b ?? null, a ?? null));
    };
    walk(this.base[m] ?? {}, this.docs[m] ?? {}, '', '');
    return out;
  }

  #op(m: ModuleId, by: string, path: string, before: unknown, after: unknown): Op {
    const k = before === null ? 'add' : after === null ? 'del' : 'set';
    return { v: 1, id: this.id(), by, at: Date.now(), seq: 0, m, k, path, before: clone(before), after: clone(after), label: '' };
  }

  hostReceive(batch: Op[], by: string): Reply {
    const m = batch[0]?.m;
    if (!m) return { t: 'applied', ops: [] };
    const base = clone(this.base[m] ?? {});
    const before = clone(base);
    const conflicts: ConflictView[] = [];
    const done: Op[] = [];
    for (const raw of batch) {
      const op = { ...raw, by, at: Date.now() };
      const now = get(base, parse(op.path), m) ?? null;
      if (eq(now, op.after)) continue;
      if (!eq(now, op.before)) {
        const last = [...this.journal].reverse().find((o) => o.m === m && (o.path === op.path || op.path.startsWith(o.path)));
        conflicts.push({ op, now, nowBy: last?.by ?? null, label: label({ ...op, before: now }, base) });
        continue;
      }
      put(base, parse(op.path), clone(op.after), m);
      done.push(op);
    }
    if (conflicts.length) return { t: 'conflict', conflicts };
    let seq = (this.journal.at(-1)?.seq ?? 0) + 1;
    const out = done.map((o) => ({ ...o, seq: seq++, label: label(o, before) }));
    for (const o of out) put((this.docs[m] ??= {}), parse(o.path), clone(o.after), m);
    this.base[m] = base;
    this.journal.push(...out);
    return { t: 'applied', ops: out };
  }

  guestReceive(ops: Op[]) {
    for (const o of ops) {
      const p = parse(o.path);
      const mine = get(this.docs[o.m], p, o.m) ?? null;
      const was = get(this.base[o.m], p, o.m) ?? null;
      if (eq(mine, was) || eq(mine, o.after)) put((this.docs[o.m] ??= {}), p, clone(o.after), o.m);
      put((this.base[o.m] ??= {}), p, clone(o.after), o.m);
      if (!this.journal.some((j) => j.seq === o.seq)) this.journal.push(o);
    }
  }

  takeTheirs(c: ConflictView) {
    put((this.docs[c.op.m] ??= {}), parse(c.op.path), clone(c.now), c.op.m);
    put((this.base[c.op.m] ??= {}), parse(c.op.path), clone(c.now), c.op.m);
  }

  undoOp(seq: number, by: string): Op {
    const op = this.journal.find((o) => o.seq === seq);
    if (!op) throw new Error('Такой правки в журнале нет.');
    if (this.journal.some((o) => o.undoes === seq)) throw new Error('Эту правку уже отменили.');
    return { ...op, id: this.id(), by, seq: 0, before: op.after, after: op.before, k: op.after === null ? 'add' : op.before === null ? 'del' : 'set', label: '', undoes: seq };
  }
}
