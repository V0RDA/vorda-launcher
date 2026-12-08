// Студия: quests — логика без интерфейса: проверка книги, автораскладка главы, новые квесты, имена.
import type { Book, Chapter, ItemRef, Quest } from "./types";

let seq = 0;
/** Временный id нового объекта: ядро заменит его настоящим при сохранении */
export function tempId(kind = "x"): string {
  seq += 1;
  return `new:${kind}${Date.now().toString(36)}${seq}`;
}

export const isTemp = (id: string) => id.startsWith("new:");

export function ns(id: string): string {
  const s = id.startsWith("#") ? id.slice(1) : id;
  const i = s.indexOf(":");
  return i < 0 ? "minecraft" : s.slice(0, i);
}

export const validItemId = (id: string) =>
  /^#?[a-z0-9_.-]+:[a-z0-9_./-]+$/.test(id);

/** Убрать коды форматирования `&6` / `§6` и цвет `&#RRGGBB` (FTB с 1.16) для показа */
export const plain = (s: string) =>
  s.replace(/[&§]#[0-9a-f]{6}|[&§][0-9a-fk-or]/gi, "");

/** Название квеста, как его увидит игрок: своё → перевод → предмет первой задачи */
export function questName(
  q: Quest,
  names: Record<string, string> = {},
): string {
  const t = plain(q.shown ?? q.title).trim();
  if (t) return t;
  const it = q.tasks.find((x) => x.item)?.item ?? q.icon;
  if (it) return names[it.id] ?? prettyId(it.id);
  const k = q.tasks[0];
  if (k?.target) return names[k.target] ?? prettyId(k.target);
  return "Квест без названия";
}

export function prettyId(id: string): string {
  const p = id.replace(/^#/, "").split(":").pop() ?? id;
  const s = p.split("/").pop()!.replace(/_/g, " ");
  return s.charAt(0).toUpperCase() + s.slice(1);
}

export function chapterName(c: Chapter): string {
  return plain(c.shown ?? c.title).trim() || c.filename || "Глава";
}

/** Все квесты книги: id → [глава, квест] */
export function index(book: Book): Map<string, [Chapter, Quest]> {
  const m = new Map<string, [Chapter, Quest]>();
  for (const c of book.chapters) for (const q of c.quests) m.set(q.id, [c, q]);
  return m;
}

// ---------------------------------------------------------------------------------------------
// Проверка книги
// ---------------------------------------------------------------------------------------------

export type IssueKind =
  | "cycle"
  | "missing-dep"
  | "missing-mod"
  | "missing-item"
  | "unsure-item"
  | "bad-item"
  | "no-rewards"
  | "no-tasks"
  | "dup-id";

/** Где в квесте предмет из замечания: «Показать» открывает квест на этой задаче/награде */
export interface IssueHit {
  quest: string;
  chapter: string;
  item: string;
  part: "task" | "reward" | "icon";
  /** id задачи или награды (у значка квеста — null) */
  partId: string | null;
}

/** Есть ли предмет в сборке: yes — нашёлся след (модель, состояние блока, строка lang); no — точно не зарегистрирован;
 *  unsure — мод стоит, но следов нет; undefined — ещё проверяется. */
export type ItemVerdict = "yes" | "no" | "unsure";

/**
 * Решение по следам предмета в файлах мода. Семена Brewery и Farmer's Respite — блок-предметы без своей строки
 * `item.*` в lang (имя берут у блока-посадки `barley_crop`), но модель предмета есть — значит, есть и предмет.
 * Модель + только строка `block.*` без состояния блока — вещь, которую мод не регистрирует (навесы Another Furniture 3.0.2).
 */
export function itemVerdict(
  id: string,
  f: {
    model: boolean;
    blockstate: boolean;
    lang: Record<string, unknown> | null;
  },
): ItemVerdict {
  const [n, p] = id.split(":");
  const itemKey = !!f.lang && `item.${n}.${p}` in f.lang;
  const blockKey = !!f.lang && `block.${n}.${p}` in f.lang;
  if (f.model && blockKey && !itemKey && !f.blockstate) return "no";
  if (f.model || f.blockstate || itemKey || blockKey) return "yes";
  return "unsure";
}

/** Файлы, по которым проверяется предмет `ns:p` (через `studio_quests_icons`, как ресурсы предпросмотра). */
export const verdictFiles = (id: string) => {
  const [n, p] = id.split(":");
  return {
    model: `asset:${n}:models/item/${p}.json`,
    blockstate: `asset:${n}:blockstates/${p}.json`,
    lang: `asset:${n}:lang/en_us.json`,
  };
};

export interface Issue {
  /** info — мягкое «не удалось подтвердить»: серым, в счётчик замечаний не идёт */
  level: "error" | "warn" | "info";
  kind: IssueKind;
  text: string;
  /** Квесты, к которым относится (для подсветки и «Показать») */
  quests: string[];
  /** Для «предметов без мода»: каких модов нет */
  mods?: string[];
  /** Для «предмет не найден»: какие id */
  items?: string[];
  /** Для замечаний о предметах: каждый квест и место в нём */
  hits?: IssueHit[];
}

/** Сильно связанные компоненты (Тарьян, без рекурсии): циклы зависимостей */
function cycles(book: Book): string[][] {
  const all = index(book);
  const ids = [...all.keys()];
  const idx = new Map<string, number>();
  const low = new Map<string, number>();
  const on = new Set<string>();
  const stack: string[] = [];
  const out: string[][] = [];
  let n = 0;
  for (const start of ids) {
    if (idx.has(start)) continue;
    const work: [string, number][] = [[start, 0]];
    while (work.length) {
      const top = work[work.length - 1];
      const [v, i] = top;
      if (i === 0) {
        idx.set(v, n);
        low.set(v, n);
        n++;
        stack.push(v);
        on.add(v);
      }
      const deps = all.get(v)![1].deps.filter((d) => all.has(d));
      if (i < deps.length) {
        top[1] = i + 1;
        const w = deps[i];
        if (!idx.has(w)) work.push([w, 0]);
        else if (on.has(w)) low.set(v, Math.min(low.get(v)!, idx.get(w)!));
        continue;
      }
      work.pop();
      if (work.length) {
        const p = work[work.length - 1][0];
        low.set(p, Math.min(low.get(p)!, low.get(v)!));
      }
      if (low.get(v) === idx.get(v)) {
        const comp: string[] = [];
        let w: string;
        do {
          w = stack.pop()!;
          on.delete(w);
          comp.push(w);
        } while (w !== v);
        const self = all.get(v)![1].deps.includes(v);
        if (comp.length > 1 || self) out.push(comp.reverse());
      }
    }
  }
  return out;
}

/**
 * Проверка книги. `known` — предметы, которые правда есть в сборке (справочник: у предмета есть модель и состояние блока
 * в JAR включённых модов). Предмет мода, который в сборке есть, но такого предмета у него нет, — FTB покажет
 * «Отсутствует предмет».
 */
function itemPlaces(
  q: Quest,
): { it: ItemRef; part: IssueHit["part"]; partId: string | null }[] {
  const out: { it: ItemRef; part: IssueHit["part"]; partId: string | null }[] =
    [];
  for (const t of q.tasks)
    if (t.item) out.push({ it: t.item, part: "task", partId: t.id });
  for (const r of q.rewards)
    if (r.item) out.push({ it: r.item, part: "reward", partId: r.id });
  if (q.icon) out.push({ it: q.icon, part: "icon", partId: null });
  return out;
}

/** Предметы книги, которых нет в справочнике, хотя мод стоит: их проверяем по файлам мода (`itemVerdict`). */
export function itemsToConfirm(
  book: Book,
  namespaces: string[] | null,
  known: Set<string> | null,
): string[] {
  if (!namespaces || !known) return [];
  const have = new Set(namespaces);
  const knownNs = new Set([...known].map(ns));
  const out = new Set<string>();
  for (const q of book.chapters.flatMap((c) => c.quests))
    for (const { it } of itemPlaces(q)) {
      const n = ns(it.id);
      if (
        validItemId(it.id) &&
        have.has(n) &&
        knownNs.has(n) &&
        !it.id.startsWith("#") &&
        !it.texture &&
        !known.has(it.id)
      )
        out.add(it.id);
    }
  return [...out].sort();
}

export function checkBook(
  book: Book,
  namespaces: string[] | null,
  names: Record<string, string> = {},
  known: Set<string> | null = null,
  /** проверка по файлам мода; без неё всё, чего нет в справочнике, — «не найден» */
  confirm: ((id: string) => ItemVerdict | undefined) | null = null,
  /** «Пропустить» в проверке: `квест|предмет` */
  skip: ReadonlySet<string> | null = null,
): Issue[] {
  const issues: Issue[] = [];
  const all = index(book);
  const nm = (id: string) => {
    const e = all.get(id);
    return e ? questName(e[1], names) : id;
  };
  // циклы и всё, что за ними: такие квесты не открыть никогда
  const cyc = cycles(book);
  const blocked = new Set(cyc.flat());
  let grew = true;
  while (grew) {
    grew = false;
    for (const [id, [, q]] of all) {
      if (!blocked.has(id) && q.deps.some((d) => blocked.has(d))) {
        blocked.add(id);
        grew = true;
      }
    }
  }
  for (const c of cyc) {
    const behind = [...blocked].filter(
      (id) => !c.includes(id) && reaches(all, id, c),
    ).length;
    issues.push({
      level: "error",
      kind: "cycle",
      text: `${c.length > 1 ? `${c.length} квеста ждут друг друга` : `«${nm(c[0])}» ждёт сам себя`} — их не открыть${behind ? `, и ещё ${behind} после них` : ""}: ${c.map(nm).join(" → ")}`,
      quests: c,
    });
  }
  // связи с несуществующими квестами
  const missing: string[] = [];
  for (const [id, [, q]] of all)
    if (q.deps.some((d) => !all.has(d))) missing.push(id);
  if (missing.length)
    issues.push({
      level: "warn",
      kind: "missing-dep",
      text: `${count(missing.length, "квест ссылается", "квеста ссылаются", "квестов ссылаются")} на удалённый квест — FTB Quests эту связь пропустит`,
      quests: missing,
    });
  // предметы
  if (namespaces) {
    const have = new Set(namespaces);
    const byMod = new Map<string, Set<string>>();
    const bad: string[] = [];
    // пространства имён, по которым справочник что-то знает: только их и можно так проверять
    const knownNs = known ? new Set([...known].map(ns)) : null;
    const lost = new Map<string, Set<string>>();
    const unsure = new Map<string, Set<string>>();
    const hits = {
      mod: [] as IssueHit[],
      lost: [] as IssueHit[],
      unsure: [] as IssueHit[],
    };
    for (const c of book.chapters)
      for (const q of c.quests) {
        const id = q.id;
        for (const { it, part, partId } of itemPlaces(q)) {
          if (skip?.has(`${id}|${it.id}`)) continue;
          const hit: IssueHit = {
            quest: id,
            chapter: c.id,
            item: it.id,
            part,
            partId,
          };
          if (!validItemId(it.id)) {
            bad.push(id);
            continue;
          }
          const n = ns(it.id);
          if (!have.has(n)) {
            if (!byMod.has(n)) byMod.set(n, new Set());
            byMod.get(n)!.add(id);
            hits.mod.push(hit);
          } else if (
            known &&
            knownNs?.has(n) &&
            !it.id.startsWith("#") &&
            !it.texture &&
            !known.has(it.id)
          ) {
            const v = confirm ? confirm(it.id) : "no";
            if (v === "yes" || v === undefined) continue;
            const to = v === "no" ? lost : unsure;
            if (!to.has(it.id)) to.set(it.id, new Set());
            to.get(it.id)!.add(id);
            (v === "no" ? hits.lost : hits.unsure).push(hit);
          }
        }
      }
    if (byMod.size) {
      const qs = [...new Set([...byMod.values()].flatMap((s) => [...s]))];
      const mods = [...byMod.keys()].sort();
      issues.push({
        level: "error",
        kind: "missing-mod",
        text: `Предметы из модов, которых нет в сборке (${mods.join(", ")}): ${count(qs.length, "квест", "квеста", "квестов")}. В игре вместо них будет пустой предмет.`,
        quests: qs,
        mods,
        hits: hits.mod,
      });
    }
    if (lost.size) {
      const ids = [...lost.keys()].sort();
      const qs = [...new Set([...lost.values()].flatMap((s) => [...s]))];
      issues.push({
        level: "warn",
        kind: "missing-item",
        text: `${ids.length === 1 ? `Предмет ${ids[0]} не найден в сборке` : `Предметы не найдены в сборке: ${ids.slice(0, 4).join(", ")}${ids.length > 4 ? ` и ещё ${ids.length - 4}` : ""}`} — ${count(qs.length, "квест", "квеста", "квестов")}. В игре будет «Отсутствует предмет»: выбери другой.`,
        quests: qs,
        items: ids,
        hits: hits.lost,
      });
    }
    if (unsure.size) {
      const ids = [...unsure.keys()].sort();
      const qs = [...new Set([...unsure.values()].flatMap((s) => [...s]))];
      issues.push({
        level: "info",
        kind: "unsure-item",
        text: `Не удалось подтвердить ${ids.length === 1 ? `предмет ${ids[0]}` : `предметы: ${ids.slice(0, 4).join(", ")}${ids.length > 4 ? ` и ещё ${ids.length - 4}` : ""}`} — мод в сборке есть, а следов предмета в его файлах нет (${count(qs.length, "квест", "квеста", "квестов")}). Возможно, всё в порядке: проверь в игре.`,
        quests: qs,
        items: ids,
        hits: hits.unsure,
      });
    }
    if (bad.length)
      issues.push({
        level: "error",
        kind: "bad-item",
        text: `Непонятный id предмета: ${count(bad.length, "квест", "квеста", "квестов")}`,
        quests: [...new Set(bad)],
      });
  }
  // повторы id (квест скопирован вместе с id)
  const seen = new Map<string, number>();
  for (const c of book.chapters) {
    for (const x of [
      c.id,
      ...c.quests.flatMap((q) => [
        q.id,
        ...q.tasks.map((t) => t.id),
        ...q.rewards.map((r) => r.id),
      ]),
    ]) {
      if (!x || isTemp(x)) continue;
      seen.set(x, (seen.get(x) ?? 0) + 1);
    }
  }
  const dups = [...seen].filter(([, n]) => n > 1).map(([id]) => id);
  if (dups.length)
    issues.push({
      level: "error",
      kind: "dup-id",
      text: `Повтор id: ${dups.length}. FTB Quests покажет только один из одинаковых.`,
      quests: dups.filter((d) => all.has(d)),
    });
  // без задач / без наград
  const quests = book.chapters.flatMap((c) => c.quests);
  const noTasks = quests.filter((q) => !q.tasks.length).map((q) => q.id);
  if (noTasks.length)
    issues.push({
      level: "warn",
      kind: "no-tasks",
      text: `${count(noTasks.length, "квест", "квеста", "квестов")} без задач`,
      quests: noTasks,
    });
  const noRewards = quests
    .filter((q) => !q.rewards.length && !q.optional)
    .map((q) => q.id);
  if (noRewards.length)
    issues.push({
      level: "warn",
      kind: "no-rewards",
      text: `${count(noRewards.length, "квест", "квеста", "квестов")} без награды`,
      quests: noRewards,
    });
  return issues;
}

function reaches(
  all: Map<string, [Chapter, Quest]>,
  from: string,
  targets: string[],
): boolean {
  const seen = new Set<string>();
  const st = [from];
  while (st.length) {
    const v = st.pop()!;
    for (const d of all.get(v)?.[1].deps ?? []) {
      if (targets.includes(d)) return true;
      if (!seen.has(d)) {
        seen.add(d);
        st.push(d);
      }
    }
  }
  return false;
}

export function count(
  n: number,
  one: string,
  few: string,
  many: string,
): string {
  const m10 = n % 10;
  const m100 = n % 100;
  const w =
    m10 === 1 && m100 !== 11
      ? one
      : m10 >= 2 && m10 <= 4 && (m100 < 12 || m100 > 14)
        ? few
        : many;
  return `${n} ${w}`;
}

/** Уровень проблемы для каждого квеста (для значков на холсте) */
export function questMarks(issues: Issue[]): Map<string, "error" | "warn"> {
  const m = new Map<string, "error" | "warn">();
  for (const i of issues) {
    if (i.level === "info") continue;
    if (i.kind === "no-tasks" || i.kind === "no-rewards") {
      for (const q of i.quests) if (!m.has(q)) m.set(q, "warn");
      continue;
    }
    for (const q of i.quests)
      if (i.level === "error" || !m.has(q)) m.set(q, i.level);
  }
  return m;
}

// ---------------------------------------------------------------------------------------------
// Правка
// ---------------------------------------------------------------------------------------------

/** Связь a → b (b зависит от a). Вернёт false, если связь даст цикл. */
export function canLink(book: Book, from: string, to: string): boolean {
  if (from === to) return false;
  const all = index(book);
  // цикл, если from уже (транзитивно) зависит от to
  return !(from === to || reaches(all, from, [to]));
}

export function toggleDep(q: Quest, dep: string): void {
  q.deps = q.deps.includes(dep)
    ? q.deps.filter((d) => d !== dep)
    : [...q.deps, dep];
}

export function newQuest(x: number, y: number, item?: ItemRef | null): Quest {
  return {
    id: tempId("q"),
    x: Math.round(x * 2) / 2,
    y: Math.round(y * 2) / 2,
    size: 1,
    shape: "",
    title: "",
    subtitle: "",
    description: [],
    deps: [],
    icon: null,
    optional: false,
    hideLines: false,
    tasks: item
      ? [
          {
            id: tempId("t"),
            type: "item",
            item: { id: item.id, count: 1 },
            count: item.count || 1,
            target: "",
            title: "",
          },
        ]
      : [],
    rewards: [],
  };
}

export function newChapter(title: string, order: number): Chapter {
  return {
    id: tempId("c"),
    filename: "",
    title,
    subtitle: [],
    group: "",
    icon: null,
    order,
    defaultShape: "",
    quests: [],
  };
}

/** Удалить квест и все связи на него */
export function removeQuest(book: Book, id: string): void {
  for (const c of book.chapters) {
    c.quests = c.quests.filter((q) => q.id !== id);
    for (const q of c.quests)
      if (q.deps.includes(id)) q.deps = q.deps.filter((d) => d !== id);
  }
}

/** Копия квеста с новыми id (FTB не любит одинаковые id) */
export function cloneQuest(q: Quest, dx = 1.5): Quest {
  const c: Quest = JSON.parse(JSON.stringify(q));
  c.id = tempId("q");
  c.x += dx;
  c.tasks.forEach((t) => (t.id = tempId("t")));
  c.rewards.forEach((r) => (r.id = tempId("r")));
  return c;
}

// ---------------------------------------------------------------------------------------------
// Автораскладка главы: колонка = глубина зависимостей внутри главы, порядок — по соседям
// ---------------------------------------------------------------------------------------------

export function autoLayout(
  ch: Chapter,
  gapX = 2,
  gapY = 1.5,
): Map<string, { x: number; y: number }> {
  const ids = new Set(ch.quests.map((q) => q.id));
  const byId = new Map(ch.quests.map((q) => [q.id, q]));
  const level = new Map<string, number>();
  const visiting = new Set<string>();
  const lv = (id: string): number => {
    if (level.has(id)) return level.get(id)!;
    if (visiting.has(id)) return 0; // цикл — проверка покажет его отдельно
    visiting.add(id);
    const deps = byId.get(id)!.deps.filter((d) => ids.has(d) && d !== id);
    const l = deps.length ? Math.max(...deps.map(lv)) + 1 : 0;
    visiting.delete(id);
    level.set(id, l);
    return l;
  };
  ch.quests.forEach((q) => lv(q.id));
  const cols = new Map<number, Quest[]>();
  for (const q of ch.quests) {
    const l = level.get(q.id)!;
    if (!cols.has(l)) cols.set(l, []);
    cols.get(l)!.push(q);
  }
  const pos = new Map<string, { x: number; y: number }>();
  const order = new Map<string, number>();
  for (const l of [...cols.keys()].sort((a, b) => a - b)) {
    const col = cols.get(l)!;
    // барицентр: среднее место родителей, при равенстве — прежний y
    const bary = (q: Quest) => {
      const ps = q.deps
        .map((d) => order.get(d))
        .filter((v): v is number => v !== undefined);
      return ps.length ? ps.reduce((a, b) => a + b, 0) / ps.length : q.y;
    };
    col.sort(
      (a, b) => bary(a) - bary(b) || a.y - b.y || a.id.localeCompare(b.id),
    );
    col.forEach((q, i) => {
      const y = (i - (col.length - 1) / 2) * gapY;
      order.set(q.id, y);
      pos.set(q.id, { x: l * gapX, y });
    });
  }
  return pos;
}

/** Границы главы в клетках FTB (для «Вписать» и миникарты) */
export function bounds(qs: { x: number; y: number; size?: number }[]): {
  x0: number;
  y0: number;
  x1: number;
  y1: number;
} {
  if (!qs.length) return { x0: -3, y0: -3, x1: 3, y1: 3 };
  let x0 = Infinity;
  let y0 = Infinity;
  let x1 = -Infinity;
  let y1 = -Infinity;
  for (const q of qs) {
    const r = (q.size ?? 1) / 2;
    x0 = Math.min(x0, q.x - r);
    y0 = Math.min(y0, q.y - r);
    x1 = Math.max(x1, q.x + r);
    y1 = Math.max(y1, q.y + r);
  }
  return { x0, y0, x1, y1 };
}

/** Короткий отчёт «что поменяется» до сохранения: сколько квестов добавили, удалили, изменили */
export function changeCount(before: Book | null, after: Book): number {
  if (!before) return 0;
  const a = new Map(
    before.chapters.flatMap((c) =>
      c.quests.map((q) => [q.id, JSON.stringify(q)] as const),
    ),
  );
  const b = new Map(
    after.chapters.flatMap((c) =>
      c.quests.map((q) => [q.id, JSON.stringify(q)] as const),
    ),
  );
  let n = 0;
  for (const [id, s] of b) if (a.get(id) !== s) n++;
  for (const id of a.keys()) if (!b.has(id)) n++;
  const meta = (k: Book) =>
    JSON.stringify(k.chapters.map((c) => ({ ...c, quests: c.quests.length }))) +
    JSON.stringify(k.groups);
  if (meta(before) !== meta(after)) n++;
  return n;
}

// ---------------------------------------------------------------------------------------------
// Достижения
// ---------------------------------------------------------------------------------------------

const TR: Record<string, string> = {
  а: "a",
  б: "b",
  в: "v",
  г: "g",
  д: "d",
  е: "e",
  ё: "e",
  ж: "zh",
  з: "z",
  и: "i",
  й: "i",
  к: "k",
  л: "l",
  м: "m",
  н: "n",
  о: "o",
  п: "p",
  р: "r",
  с: "s",
  т: "t",
  у: "u",
  ф: "f",
  х: "h",
  ц: "c",
  ч: "ch",
  ш: "sh",
  щ: "sch",
  ы: "y",
  э: "e",
  ю: "yu",
  я: "ya",
};

/** id ресурса из названия: «Глубже некуда» → `glubzhe_nekuda` */
export function slugId(title: string, taken: Iterable<string> = []): string {
  const base =
    [...plain(title).toLowerCase()]
      .map(
        (c) =>
          TR[c] ?? (/[a-z0-9]/.test(c) ? c : c === "ь" || c === "ъ" ? "" : "_"),
      )
      .join("")
      .replace(/_+/g, "_")
      .replace(/^_|_$/g, "")
      .slice(0, 40) || "adv";
  const used = new Set(taken);
  let id = base;
  for (let i = 2; used.has(id) || id === "root"; i++) id = `${base}_${i}`;
  return id;
}

/** Порядок дерева: корень вкладки → дети по родителям (глубина для отступа); чужие родители — от корня */
export function advTree<T extends { id: string; parent: string }>(
  advs: T[],
): { adv: T; depth: number }[] {
  const ids = new Set(advs.map((a) => a.id));
  const kids = new Map<string, T[]>();
  for (const a of advs) {
    const p =
      a.parent && ids.has(a.parent) && a.parent !== a.id ? a.parent : "";
    if (!kids.has(p)) kids.set(p, []);
    kids.get(p)!.push(a);
  }
  const out: { adv: T; depth: number }[] = [];
  const seen = new Set<string>();
  const walk = (p: string, d: number) => {
    for (const a of kids.get(p) ?? []) {
      if (seen.has(a.id)) continue;
      seen.add(a.id);
      out.push({ adv: a, depth: d });
      walk(a.id, d + 1);
    }
  };
  walk("", 1);
  // по кругу ссылающиеся — в конец (ядро не даст их сохранить)
  for (const a of advs) if (!seen.has(a.id)) out.push({ adv: a, depth: 1 });
  return out;
}

// ---------------------------------------------------------------------------------------------
// Быстрые исправления из окна проверки
// ---------------------------------------------------------------------------------------------

/** Разорвать цикл: убрать у первого квеста связь на соседа по циклу. Вернёт, что убрали. */
export function breakCycle(
  book: Book,
  cycle: string[],
): [string, string] | null {
  const all = index(book);
  for (const id of cycle) {
    const q = all.get(id)?.[1];
    const d = q?.deps.find((x) => cycle.includes(x));
    if (q && d) {
      q.deps = q.deps.filter((x) => x !== d);
      return [d, id];
    }
  }
  return null;
}

/** Убрать связи с удалёнными квестами */
export function dropMissingDeps(book: Book): number {
  const all = index(book);
  let n = 0;
  for (const c of book.chapters)
    for (const q of c.quests) {
      const keep = q.deps.filter((d) => all.has(d));
      n += q.deps.length - keep.length;
      q.deps = keep;
    }
  return n;
}

/** Всем квестам без награды — опыт */
export function giveXp(book: Book, ids: string[], xp: number): void {
  const want = new Set(ids);
  for (const c of book.chapters)
    for (const q of c.quests)
      if (want.has(q.id) && !q.rewards.length)
        q.rewards.push({
          id: tempId("r"),
          type: "xp",
          item: null,
          count: xp,
          command: "",
          table: "",
          title: "",
        });
}

/** Подставить настоящие id вместо временных после сохранения */
export function applyIds(book: Book, ids: Record<string, string>): void {
  const f = (x: string) => ids[x] ?? x;
  for (const c of book.chapters) {
    c.id = f(c.id);
    for (const q of c.quests) {
      q.id = f(q.id);
      q.deps = q.deps.map(f);
      q.tasks.forEach((t) => (t.id = f(t.id)));
      q.rewards.forEach((r) => (r.id = f(r.id)));
    }
  }
}
