// Список друзей v2 (концепт docs/concepts-04-12/launcher-v2.html, «А · Список» + сетка голов «не в сети» из «Б»).
// Чистые функции: группы «В игре / В сети / Не в сети», поиск, фильтр-группы, строки виртуального списка и окно
// видимых строк. Тесты — list.test.ts. Компонент рисует только видимые строки: 100–200 друзей не тормозят.
import type { Friend } from '../bridge';

export type Section = 'play' | 'on' | 'off';
export const SECTION_TITLE: Record<Section, string> = { play: 'В игре', on: 'В сети', off: 'Не в сети' };

export const sectionOf = (f: Pick<Friend, 'presence'>): Section => (f.presence === 'playing' ? 'play' : f.presence === 'offline' ? 'off' : 'on');

export interface FriendGroup {
  id: string;
  name: string;
  members: string[];
}
/** 'all' | 'fav' | id своей группы */
export type GroupFilter = string;

export interface ListOptions {
  q: string;
  group: GroupFilter;
  favs: ReadonlySet<string>;
  groups: readonly FriendGroup[];
}

const norm = (s: string) => s.toLowerCase().replace(/ё/g, 'е');
export function matches(f: Friend, o: ListOptions): boolean {
  if (o.group === 'fav' && !o.favs.has(f.id)) return false;
  if (o.group !== 'all' && o.group !== 'fav') {
    const g = o.groups.find((x) => x.id === o.group);
    if (!g || !g.members.includes(f.id)) return false;
  }
  const q = norm(o.q.trim().replace(/^@/, ''));
  return !q || norm(f.nick).includes(q) || (!!f.playingAs && norm(f.playingAs.name).includes(q));
}

/** Сколько друзей в группе-фильтре (числа на чипах) */
export function groupCount(friends: readonly Friend[], group: GroupFilter, favs: ReadonlySet<string>, groups: readonly FriendGroup[]): number {
  if (group === 'all') return friends.length;
  if (group === 'fav') return friends.filter((f) => favs.has(f.id)).length;
  const g = groups.find((x) => x.id === group);
  if (!g) return 0;
  const ids = new Set(g.members);
  return friends.filter((f) => ids.has(f.id)).length;
}

/** Порядок внутри группы: избранные выше; «не в сети» — кто был недавно; дальше по нику */
export function sortSection(list: Friend[], favs: ReadonlySet<string>): Friend[] {
  return list.sort((a, b) => {
    const fa = favs.has(a.id) ? 0 : 1, fb = favs.has(b.id) ? 0 : 1;
    if (fa !== fb) return fa - fb;
    if (a.presence === 'offline' && b.presence === 'offline') return (b.lastSeen ?? 0) - (a.lastSeen ?? 0) || a.nick.localeCompare(b.nick);
    if (a.presence !== b.presence) return a.presence === 'away' ? 1 : b.presence === 'away' ? -1 : 0;
    return a.nick.localeCompare(b.nick);
  });
}

export function sections(friends: readonly Friend[], o: ListOptions): Record<Section, Friend[]> {
  const out: Record<Section, Friend[]> = { play: [], on: [], off: [] };
  for (const f of friends) if (matches(f, o)) out[sectionOf(f)].push(f);
  for (const k of ['play', 'on', 'off'] as const) sortSection(out[k], o.favs);
  return out;
}

export type Row =
  | { kind: 'head'; key: string; section: Section; count: number; closed: boolean }
  | { kind: 'friend'; key: string; f: Friend }
  | { kind: 'heads'; key: string; list: Friend[] }
  | { kind: 'more'; key: string; left: number };

/** Высоты строк в px — одинаковые для всех строк вида: окно считается без замеров DOM */
export const ROW_H = { head: 40, friend: 56, heads: 92, more: 48 } as const;
export const rowHeight = (r: Row) => ROW_H[r.kind];

/** «Не в сети» без поиска показываем первыми OFF_FIRST головами; «Показать ещё» — все */
export const OFF_FIRST = 40;

export function buildRows(s: Record<Section, Friend[]>, opt: { closed: Partial<Record<Section, boolean>>; offCols: number; offAll: boolean; searching: boolean }): Row[] {
  const rows: Row[] = [];
  for (const k of ['play', 'on', 'off'] as const) {
    const list = s[k];
    if (!list.length) continue;
    // при поиске свёрнутая группа раскрывается — иначе найденного не видно
    const closed = !!opt.closed[k] && !opt.searching;
    rows.push({ kind: 'head', key: 'h:' + k, section: k, count: list.length, closed });
    if (closed) continue;
    if (k !== 'off') {
      for (const f of list) rows.push({ kind: 'friend', key: f.id, f });
      continue;
    }
    const cols = Math.max(1, Math.floor(opt.offCols));
    const shown = opt.offAll || opt.searching ? list : list.slice(0, OFF_FIRST);
    for (let i = 0; i < shown.length; i += cols) rows.push({ kind: 'heads', key: 'o:' + shown[i].id, list: shown.slice(i, i + cols) });
    if (shown.length < list.length) rows.push({ kind: 'more', key: 'more', left: list.length - shown.length });
  }
  return rows;
}

/** Начало каждой строки (последний элемент — полная высота) */
export function offsets(rows: readonly Row[]): number[] {
  const out = new Array<number>(rows.length + 1);
  out[0] = 0;
  for (let i = 0; i < rows.length; i++) out[i + 1] = out[i] + rowHeight(rows[i]);
  return out;
}

/** Окно видимых строк [from, to) с запасом overscan px сверху и снизу — двоичным поиском */
export function visibleRange(off: readonly number[], top: number, height: number, overscan = 240): [number, number] {
  const n = off.length - 1;
  if (n <= 0) return [0, 0];
  const lo = Math.max(0, top - overscan), hi = top + height + overscan;
  let a = 0, b = n - 1;
  while (a < b) {
    const m = (a + b + 1) >> 1;
    if (off[m] <= lo) a = m;
    else b = m - 1;
  }
  let to = a;
  while (to < n && off[to] < hi) to++;
  return [a, Math.max(to, Math.min(n, a + 1))];
}

/** Группа строки, к которой относится строка i (для липкого заголовка над окном) */
export function sectionAt<R extends { kind: string }>(rows: readonly R[], i: number): Extract<R, { kind: 'head' }> | null {
  for (let k = Math.min(i, rows.length - 1); k >= 0; k--) {
    const r = rows[k];
    if (r.kind === 'head') return r as Extract<R, { kind: 'head' }>;
  }
  return null;
}

/* ---------- Подписи ---------- */
const SCREEN_RU: Record<string, string> = { home: 'На главной', settings: 'В настройках', packs: 'Выбирает сборку', catalog: 'Выбирает сборку', library: 'В библиотеке', friends: 'В друзьях', workshop: 'В Мастерской', wardrobe: 'В Мастерской', profile: 'В профиле', create: 'Создаёт мод в Genesis', worlds: 'Смотрит миры', servers: 'Смотрит серверы VORDA', server: 'На сервере 24/7', myserver: 'На сервере 24/7', instance: 'Настраивает сборку', museum: 'В Музее', discover: 'Ищет, во что поиграть', configurator: 'Собирает сборку', party: 'Ищет пати' };
const PRES = { playing: 'Играет', online: 'В сети', away: 'Отошёл', offline: 'Не в сети' } as const;
/** Чем занят друг — по-русски (сайт может отдать служебный экран «settings» — игроку это ничего не говорит) */
export function activityText(f: Pick<Friend, 'presence' | 'activity'>): string {
  if (f.presence === 'offline') return PRES.offline;
  const a = (f.activity ?? '').trim();
  if (!a || a === 'playing') return PRES[f.presence];
  if (/^[a-z_:-]+$/.test(a)) return SCREEN_RU[a.split(/[:_-]/)[0]] ?? 'В лаунчере';
  return a;
}
/** Во что играет: «Играет в Immortal» → «Immortal» */
export const packOf = (f: Pick<Friend, 'activity'>) => (f.activity ?? '').replace(/^Играет в\s*/i, '').trim() || 'Minecraft';

/** «был 3 ч назад» коротко для сетки голов */
export function seenShort(ts: number | null, now = Date.now()): string {
  if (!ts) return 'давно';
  const m = Math.max(0, Math.round((now - ts) / 60_000));
  if (m < 60) return `${Math.max(1, m)} мин`;
  const h = Math.round(m / 60);
  if (h < 24) return `${h} ч`;
  const d = Math.round(h / 24);
  return d < 30 ? `${d} д` : 'давно';
}

/* ---------- Сетка карточек (06.12, концепт docs/concepts-06-12/friends-cards.html) ---------- */
export type CardSize = 'card' | 'mini' | 'big';
/** высота карточки по виду (px) и зазор между рядами; big 08.12: 272 → 300 — с «Любимой сборкой» и витриной карточка 298 px и налезала на «Добавить друга» */
export const CARD_H: Record<CardSize, number> = { card: 206, mini: 170, big: 300 };
export const CARD_GAP = 12;
/** минимальная ширина карточки — от неё считается число колонок */
export const CARD_MIN: Record<CardSize, number> = { card: 212, mini: 196, big: 300 };
/** Друзей мало — карточки крупнее, ниже «Найти компанию» (экран владельца 06.12: два друга на пустом фоне) */
export const FEW_FRIENDS = 6;

export type GridRow =
  | { kind: 'head'; key: string; section: Section; count: number; closed: boolean; h: number }
  | { kind: 'cards'; key: string; list: Friend[]; size: CardSize; h: number; cols: number };

export const colsFor = (width: number, size: CardSize) => Math.max(1, Math.floor((width + CARD_GAP) / (CARD_MIN[size] + CARD_GAP)));

/** Ряды сетки: заголовок группы и ряды карточек по cols. «Не в сети» — компактные (mini), при малом числе друзей — big. */
export function buildGridRows(s: Record<Section, Friend[]>, opt: { closed: Partial<Record<Section, boolean>>; width: number; few: boolean; searching: boolean }): GridRow[] {
  const rows: GridRow[] = [];
  for (const k of ['play', 'on', 'off'] as const) {
    const list = s[k];
    if (!list.length) continue;
    const closed = !!opt.closed[k] && !opt.searching;
    rows.push({ kind: 'head', key: 'h:' + k, section: k, count: list.length, closed, h: 44 });
    if (closed) continue;
    const size: CardSize = opt.few ? 'big' : k === 'off' ? 'mini' : 'card';
    const cols = colsFor(opt.width, size);
    for (let i = 0; i < list.length; i += cols) rows.push({ kind: 'cards', key: `c:${k}:${list[i].id}`, list: list.slice(i, i + cols), size, h: CARD_H[size] + CARD_GAP, cols });
  }
  return rows;
}
/** Начала рядов сетки (последний элемент — полная высота) */
export function gridOffsets(rows: readonly GridRow[]): number[] {
  const out = new Array<number>(rows.length + 1);
  out[0] = 0;
  for (let i = 0; i < rows.length; i++) out[i + 1] = out[i] + rows[i].h;
  return out;
}
