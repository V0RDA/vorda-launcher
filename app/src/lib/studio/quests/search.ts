// Студия: quests — поиск для всех списков панели: по русскому и английскому названию, по id и моду,
// с опечатками (одна-две буквы) и в неверной раскладке («ptvkz» → «земля»). Недавние — наверх.

export interface Findable {
  id: string;
  name: string;
  en?: string;
  /** название мода — тоже ищется */
  modName?: string;
}

const EN = "qwertyuiop[]asdfghjkl;'zxcvbnm,.`";
const RU = 'йцукенгшщзхъфывапролджэячсмитьбюё';

/** Текст, набранный не в той раскладке: английские клавиши → русские буквы и наоборот. */
export function swapLayout(s: string): string {
  let out = '';
  for (const c of s.toLowerCase()) {
    const i = EN.indexOf(c);
    const j = RU.indexOf(c);
    out += i >= 0 ? RU[i] : j >= 0 ? EN[j] : c;
  }
  return out;
}

export function norm(s: string): string {
  return s.toLowerCase().replace(/ё/g, 'е').replace(/[§&][0-9a-fk-or]/g, '').replace(/[_\-:/.,()«»"']/g, ' ').replace(/\s+/g, ' ').trim();
}

/** Расстояние Дамерау — Левенштейна с ранним выходом (больше max — Infinity). */
export function distance(a: string, b: string, max = 2): number {
  if (Math.abs(a.length - b.length) > max) return Infinity;
  const d: number[][] = Array.from({ length: a.length + 1 }, (_, i) => [i, ...Array(b.length).fill(0)]);
  for (let j = 1; j <= b.length; j++) d[0][j] = j;
  for (let i = 1; i <= a.length; i++) {
    let rowMin = Infinity;
    for (let j = 1; j <= b.length; j++) {
      const cost = a[i - 1] === b[j - 1] ? 0 : 1;
      let v = Math.min(d[i - 1][j] + 1, d[i][j - 1] + 1, d[i - 1][j - 1] + cost);
      if (i > 1 && j > 1 && a[i - 1] === b[j - 2] && a[i - 2] === b[j - 1]) v = Math.min(v, d[i - 2][j - 2] + 1);
      d[i][j] = v;
      rowMin = Math.min(rowMin, v);
    }
    if (rowMin > max) return Infinity;
  }
  return d[a.length][b.length];
}

/** Сколько опечаток прощаем слову запроса. */
const allowed = (w: string) => (w.length >= 8 ? 2 : w.length >= 4 ? 1 : 0);

/** Очки одного слова запроса против слов текста: 0 — не подходит. */
function wordScore(q: string, words: string[]): number {
  let best = 0;
  for (const w of words) {
    if (w === q) return 10;
    if (w.startsWith(q)) best = Math.max(best, 8);
    else if (w.includes(q)) best = Math.max(best, 5);
    else if (allowed(q) && best < 3) {
      // опечатка: целое слово или его начало той же длины
      const cut = w.slice(0, q.length);
      if (distance(q, w, allowed(q)) <= allowed(q) || distance(q, cut, allowed(q)) <= allowed(q)) best = 3;
    }
  }
  return best;
}

/** Очки записи по запросу: 0 — не подходит. Все слова запроса должны найтись. */
export function score(e: Findable, query: string): number {
  const q = norm(query);
  if (!q) return 1;
  const raw = query.trim().toLowerCase();
  if (e.id === raw) return 1000;
  const fields = [norm(e.name), norm(e.en ?? ''), norm(e.id), norm(e.modName ?? '')];
  const words = fields.join(' ').split(' ').filter(Boolean);
  const whole = fields.join(' | ');
  let total = 0;
  for (const part of q.split(' ')) {
    const s = wordScore(part, words);
    if (!s) return 0;
    total += s;
  }
  // целиком с начала названия — выше
  if (fields[0].startsWith(q) || fields[1].startsWith(q)) total += 20;
  else if (whole.includes(q)) total += 6;
  // короче название — ближе к запросу
  return total + 1 / (1 + e.name.length);
}

/** Поиск с запасом: если ничего — та же строка в другой раскладке. Недавние при равных очках — выше. */
export function find<T extends Findable>(list: T[], query: string, recent: string[] = [], limit = 200): T[] {
  const run = (q: string) => {
    const scored: { e: T; s: number }[] = [];
    for (const e of list) {
      const s = score(e, q);
      if (s > 0) scored.push({ e, s: s + (recent.includes(e.id) ? 0.5 + (recent.length - recent.indexOf(e.id)) / 100 : 0) });
    }
    scored.sort((a, b) => b.s - a.s || a.e.name.localeCompare(b.e.name, 'ru'));
    return scored.slice(0, limit).map((x) => x.e);
  };
  if (!query.trim()) {
    const rec = recent.map((id) => list.find((e) => e.id === id)).filter((e): e is T => !!e);
    const rest = list.filter((e) => !recent.includes(e.id));
    return [...rec, ...rest].slice(0, limit);
  }
  const found = run(query);
  if (found.length) return found;
  return run(swapLayout(query));
}

/** Недавние выборы списка — в localStorage. */
export function recentOf(key: string): string[] {
  try {
    const v = JSON.parse(localStorage.getItem(`vorda.studio.quests.recent.${key}`) ?? '[]');
    return Array.isArray(v) ? v.filter((x) => typeof x === 'string').slice(0, 12) : [];
  } catch {
    return [];
  }
}

export function remember(key: string, id: string): string[] {
  const next = [id, ...recentOf(key).filter((x) => x !== id)].slice(0, 12);
  try {
    localStorage.setItem(`vorda.studio.quests.recent.${key}`, JSON.stringify(next));
  } catch {
    /* без недавних */
  }
  return next;
}
