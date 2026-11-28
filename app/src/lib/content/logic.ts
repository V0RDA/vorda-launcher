// Чистая логика каталога и сборщика: подписи, бейджи, корзина, итог. Покрыто vitest (logic.test.ts).
import type { Addon, CatalogKind, Compat, ContentHit, ContentPlan, ItemRef, PlanItem, PlanStatus, SourceRef } from '../bridge/content';
import type { Genre as PackGenre } from '../bridge/types';
import type { IconName } from '../icons/icons';

export const KIND_LABEL: Record<CatalogKind, string> = {
  mod: 'Моды',
  modpack: 'Сборки',
  resourcepack: 'Ресурспаки',
  shader: 'Шейдеры',
  datapack: 'Дополнения к миру',
  plugin: 'Плагины',
  world: 'Карты',
};
export const KIND_ONE: Record<CatalogKind, string> = {
  mod: 'мод',
  modpack: 'сборка',
  resourcepack: 'ресурспак',
  shader: 'шейдер',
  datapack: 'дополнение к миру',
  plugin: 'плагин',
  world: 'карта',
};
/** Что это и куда ставится — одной строкой, для пустых состояний и подсказок вкладок. */
export const KIND_HINT: Record<CatalogKind, string> = {
  mod: 'Меняют игру: новые блоки, механики, оптимизация. Ставятся в сборку с загрузчиком.',
  modpack: 'Готовые сборки с Modrinth и CurseForge — ставятся отдельной сборкой в Библиотеку.',
  resourcepack: 'Меняют текстуры, звуки и интерфейс. Работают и в чистом Minecraft.',
  shader: 'Свет, тени, вода. Нужен мод Iris или Oculus — лаунчер добавит его сам.',
  datapack: 'Датапаки: меняют мир — генерацию, рецепты, данжи. Ставятся в мир или как мод.',
  plugin: 'Для сервера Paper — или в свою сборку, если у плагина есть версия-мод: тогда он заработает в твоём мире и у друзей через VORDA Link.',
  world: 'Готовые миры с CurseForge: приключения, паркур, головоломки. Лаунчер кладёт карту в сборку — она появится в одиночной игре.',
};

/** Темы: общий словарь Modrinth и CurseForge (ядро сопоставляет их само). */
export const TOPICS: Record<string, string> = {
  optimization: 'Оптимизация',
  technology: 'Технологии',
  magic: 'Магия',
  adventure: 'Приключения',
  worldgen: 'Генерация мира',
  decoration: 'Декор',
  storage: 'Хранение',
  equipment: 'Снаряжение',
  mobs: 'Мобы',
  utility: 'Удобства',
  library: 'Библиотеки',
  food: 'Еда',
  transportation: 'Транспорт',
  'game-mechanics': 'Механики',
  management: 'Управление',
  economy: 'Экономика',
  social: 'Общение',
  minigame: 'Мини-игры',
  // Метки сборок, шейдеров и ресурспаков Modrinth
  lightweight: 'Лёгкая',
  multiplayer: 'Для мультиплеера',
  challenging: 'Хардкор',
  combat: 'Сражения',
  quests: 'Квесты',
  'kitchen-sink': 'Всё и сразу',
  'vanilla-like': 'Как ванилла',
  realistic: 'Реализм',
  'semi-realistic': 'Полуреализм',
  fantasy: 'Фэнтези',
  cartoon: 'Мультяшный',
  atmosphere: 'Атмосфера',
  'colored-lighting': 'Цветной свет',
  themed: 'Тематический',
  simplistic: 'Простой',
  tweaks: 'Правки',
  audio: 'Звук',
  fonts: 'Шрифты',
  gui: 'Интерфейс',
  cursed: 'Необычное',
  // Ресурспаки, шейдеры и карты (CurseForge сводит к тем же словам ядро)
  medieval: 'Средневековье',
  parkour: 'Паркур',
  puzzle: 'Головоломки',
  survival: 'Выживание',
  build: 'Постройки',
  'modded-world': 'С модами',
  potato: 'Для слабых ПК',
  low: 'Лёгкий',
  screenshot: 'Для скриншотов',
  'path-tracing': 'Трассировка лучей',
};

/** Жанр выдачи: свой у ресурспаков, шейдеров и карт (ядро: `GENRES` в content_catalog.rs). */
export interface ContentGenre {
  id: string;
  label: string;
  icon: IconName;
}
export const GENRES_FOR: Partial<Record<CatalogKind, ContentGenre[]>> = {
  resourcepack: [
    { id: 'vanilla-plus', label: 'Ванильные+', icon: 'cube' },
    { id: 'realistic', label: 'Реализм', icon: 'image' },
    { id: 'medieval', label: 'Средневековье', icon: 'crown' },
    { id: 'pvp', label: 'PvP', icon: 'sword' },
    { id: 'cartoon', label: 'Мультяшные', icon: 'palette' },
    { id: 'minimal', label: 'Минимализм', icon: 'grid' },
  ],
  shader: [
    { id: 'realistic', label: 'Реализм', icon: 'sun' },
    { id: 'potato', label: 'Для слабых ПК', icon: 'gauge' },
    { id: 'vanilla-plus', label: 'Ванильные+', icon: 'cube' },
    { id: 'fantasy', label: 'Фэнтези', icon: 'sparkles' },
    { id: 'cinematic', label: 'Кинематографичные', icon: 'camera' },
    { id: 'cartoon', label: 'Мультяшные', icon: 'palette' },
  ],
  world: [
    { id: 'adventure', label: 'Приключения', icon: 'flag' },
    { id: 'parkour', label: 'Паркур', icon: 'bolt' },
    { id: 'survival', label: 'Выживание', icon: 'pickaxe' },
    { id: 'horror', label: 'Хоррор', icon: 'skull' },
    { id: 'pvp', label: 'PvP', icon: 'sword' },
    { id: 'puzzle', label: 'Головоломки', icon: 'puzzle' },
    { id: 'minigame', label: 'Мини-игры', icon: 'gamepad' },
    { id: 'build', label: 'Постройки', icon: 'home' },
  ],
};

/** Какие жанры карт подходят сборке — по её темам в каталоге VORDA (RPG → приключения, хоррор → хоррор…). */
export function worldGenresFor(genres: readonly PackGenre[]): string[] {
  const map: Partial<Record<PackGenre, string[]>> = {
    rpg: ['adventure'],
    pokemon: ['adventure'],
    horror: ['horror'],
    survival: ['survival'],
    skyblock: ['survival'],
    cozy: ['build'],
    technology: ['build', 'survival'],
  };
  const out: string[] = [];
  for (const g of genres) for (const w of map[g] ?? []) if (!out.includes(w)) out.push(w);
  return out;
}

/** Аддон из ядра → карточка каталога (вкладка «Моды», «Дополнения к твоим модам»). */
export function addonHit(a: Addon): ContentHit {
  const id = a.key.split(':')[1] ?? a.key;
  return {
    key: a.key,
    kind: 'mod',
    title: a.title,
    summary: a.summary,
    summaryRu: isRussian(a.summary) ? a.summary : null,
    authors: a.authors,
    icon: a.icon,
    downloads: a.downloads,
    updated: null,
    categories: [],
    loaders: [],
    gameVersions: [],
    sources: [{ source: a.source, id, slug: id, url: a.url ?? '', downloads: a.downloads }],
    compat: { status: 'ok', reason: a.version ? `Подходит · встанет ${a.version}` : 'Подходит', needs: [] },
    clientSide: null,
    serverSide: null,
  };
}
export const TOPICS_FOR: Partial<Record<CatalogKind, string[]>> = {
  mod: ['optimization', 'technology', 'magic', 'adventure', 'worldgen', 'decoration', 'storage', 'equipment', 'mobs', 'utility', 'library'],
  modpack: ['optimization', 'technology', 'magic', 'adventure'],
  datapack: ['worldgen', 'adventure', 'game-mechanics', 'utility'],
  plugin: ['management', 'economy', 'social', 'minigame', 'game-mechanics', 'utility'],
};

/** Текст в основном по-русски (больше половины букв — кириллица). */
export function isRussian(text: string): boolean {
  const letters = text.match(/\p{L}/gu) ?? [];
  const cyr = text.match(/[а-яё]/giu) ?? [];
  return letters.length > 0 && cyr.length / letters.length > 0.5;
}

const KIND_TITLE: Record<CatalogKind, string> = {
  mod: 'Мод',
  modpack: 'Сборка',
  resourcepack: 'Ресурспак',
  shader: 'Шейдер',
  datapack: 'Дополнение к миру',
  plugin: 'Плагин',
  world: 'Карта',
};

/**
 * Короткая строка по-русски для карточки, пока нет описания от VORDA AI (аудит §2 п. 4):
 * своё описание автора, если оно русское; иначе — что это и про что, по темам площадки.
 * Ничего не выдумываем: только тип и темы, которые указал автор.
 */
export function ruLine(h: Pick<ContentHit, 'kind' | 'summary' | 'categories' | 'loaders'> & { summaryRu?: string | null }): string {
  if (h.summaryRu) return h.summaryRu;
  if (isRussian(h.summary)) return h.summary;
  const topics = h.categories.map((c) => TOPICS[c]).filter(Boolean).slice(0, 3);
  const what = topics.length ? topics.join(', ').toLowerCase() : null;
  return what ? `${KIND_TITLE[h.kind]}: ${what}` : KIND_TITLE[h.kind];
}

const NAMED: Record<string, string> = { nbsp: ' ', amp: '&', lt: '<', gt: '>', quot: '"', apos: "'", middot: '·', mdash: '—', ndash: '–', hellip: '…', laquo: '«', raquo: '»', copy: '©', reg: '®', trade: '™', bull: '•' };

/** HTML-сущности в тексте автора (`&nbsp;`, `&#183;`, `&#x2022;`) → символы; неизвестные остаются как есть. */
export function decodeEntities(text: string): string {
  return text.replace(/&(#x[0-9a-f]{1,6}|#[0-9]{1,7}|[a-z]{2,8});/gi, (all, e: string) => {
    if (e[0] === '#') {
      const n = e[1] === 'x' || e[1] === 'X' ? parseInt(e.slice(2), 16) : parseInt(e.slice(1), 10);
      return n > 0 && n <= 0x10ffff && !(n >= 0xd800 && n <= 0xdfff) ? String.fromCodePoint(n) : all;
    }
    return NAMED[e.toLowerCase()] ?? all;
  });
}

/** Русское описание для страницы проекта: ручное/VORDA AI (у проекта или у карточки поиска) → русский текст автора → по темам. */
export function projectRu(p: { kind: CatalogKind; summary: string; categories: string[]; loaders: string[]; summaryRu?: string | null }, hitRu?: string | null): string | null {
  const own = p.summaryRu ?? hitRu ?? (isRussian(p.summary) ? p.summary : null);
  if (own) return own;
  const line = ruLine(p);
  return line === KIND_TITLE[p.kind] ? null : line;
}

export function topicLabel(id: string): string {
  return TOPICS[id] ?? id;
}

export const LOADER_TITLE: Record<string, string> = {
  fabric: 'Fabric',
  forge: 'Forge',
  neoforge: 'NeoForge',
  quilt: 'Quilt',
  vanilla: 'Без модов',
  paper: 'Paper',
  purpur: 'Purpur',
  folia: 'Folia',
  spigot: 'Spigot',
  bukkit: 'Bukkit',
  velocity: 'Velocity',
  bungeecord: 'BungeeCord',
  waterfall: 'Waterfall',
  iris: 'Iris',
  optifine: 'OptiFine',
  datapack: 'Датапак',
  minecraft: 'Minecraft',
};
export const loaderTitle = (l: string) => LOADER_TITLE[l] ?? l;

/** UI-загрузчик («Fabric», «Vanilla») → загрузчик ядра («fabric», «vanilla»). */
export function coreLoader(l: string): string {
  return l.toLowerCase();
}

/** 1 234 → «1,2 тыс.», 15 600 000 → «15,6 млн». */
export function formatCount(n: number): string {
  const f = (x: number) => (x >= 100 ? Math.round(x).toString() : x.toFixed(1).replace(/\.0$/, '').replace('.', ','));
  if (n >= 1e9) return `${f(n / 1e9)} млрд`;
  if (n >= 1e6) return `${f(n / 1e6)} млн`;
  if (n >= 1e3) return `${f(n / 1e3)} тыс.`;
  return String(Math.max(0, Math.round(n)));
}

export function formatSize(bytes: number): string {
  if (bytes <= 0) return '—';
  const mb = bytes / 1024 / 1024;
  return mb >= 1024 ? `${(mb / 1024).toFixed(1).replace('.', ',')} ГБ` : mb >= 10 ? `${Math.round(mb)} МБ` : `${mb.toFixed(1).replace('.', ',')} МБ`;
}

/** «обновлён 3 дня назад» — относительно `now` (мс). */
export function ago(iso: string | null, now = Date.now()): string {
  if (!iso) return '';
  const t = Date.parse(iso);
  if (Number.isNaN(t)) return '';
  const days = Math.floor((now - t) / 86_400_000);
  if (days < 1) return 'сегодня';
  if (days < 2) return 'вчера';
  if (days < 31) return `${plural(days, 'день', 'дня', 'дней')} назад`;
  const months = Math.floor(days / 30.4);
  if (months < 12) return `${plural(months, 'месяц', 'месяца', 'месяцев')} назад`;
  const years = Math.floor(months / 12);
  return `${plural(years, 'год', 'года', 'лет')} назад`;
}

export function plural(n: number, one: string, few: string, many: string): string {
  const a = n % 10;
  const b = n % 100;
  const w = a === 1 && b !== 11 ? one : a >= 2 && a <= 4 && (b < 12 || b > 14) ? few : many;
  return `${n} ${w}`;
}

export const SOURCE_TITLE: Record<SourceRef['source'], string> = { modrinth: 'Modrinth', curseforge: 'CurseForge' };
export function sourcesLabel(sources: SourceRef[]): string {
  return sources.map((s) => SOURCE_TITLE[s.source]).join(' + ');
}

/** Бейдж совместимости карточки: цвет (класс .tag) и короткая подпись. */
export function compatBadge(c: Compat | null): { cls: 'ok' | 'warn' | 'bad' | 'info'; label: string } | null {
  if (!c) return null;
  switch (c.status) {
    case 'ok':
      return { cls: 'ok', label: 'Подходит' };
    case 'needs':
      return { cls: 'info', label: c.reason || 'Нужен ещё мод — добавим сами' };
    case 'bridge':
      return { cls: 'warn', label: 'Через Connector' };
    case 'warning':
      return { cls: 'warn', label: 'С оговоркой' };
    case 'no':
      return { cls: 'bad', label: 'Не подходит' };
  }
}

/** Бейдж позиции корзины после плана. */
export function planBadge(s: PlanStatus): { cls: 'ok' | 'warn' | 'bad' | 'info' | 'mute'; label: string } {
  switch (s) {
    case 'ok':
      return { cls: 'ok', label: 'Подходит' };
    case 'dependency':
      return { cls: 'info', label: 'Нужен для работы — добавим сами' };
    case 'bridge':
      return { cls: 'warn', label: 'Через Connector' };
    case 'warning':
      return { cls: 'warn', label: 'С оговоркой' };
    case 'present':
      return { cls: 'mute', label: 'Уже есть' };
    case 'no':
      return { cls: 'bad', label: 'Не подходит' };
  }
}

// ---------- Корзина ----------

export interface CartItem extends ItemRef {
  title: string;
  icon: string | null;
  /** Откуда добавлено: id набора или «search» */
  from: string;
}

export function cartFromHit(h: ContentHit, from = 'search'): CartItem {
  return { key: h.key, kind: h.kind, title: h.title, icon: h.icon, from };
}

/** Добавить без дублей (по ключу и по второму источнику слитой карточки). */
export function cartAdd(cart: CartItem[], items: CartItem[]): CartItem[] {
  const out = [...cart];
  for (const it of items) if (!out.some((c) => c.key === it.key)) out.push(it);
  return out;
}

export function cartRemove(cart: CartItem[], keys: string[]): CartItem[] {
  const drop = new Set(keys);
  return cart.filter((c) => !drop.has(c.key));
}

/** Убрать весь набор (только то, что добавлено из него). */
export function cartRemoveSet(cart: CartItem[], setId: string): CartItem[] {
  return cart.filter((c) => c.from !== setId);
}

/** Сопоставить позицию корзины с позицией плана (ядро меняет slug на id проекта). */
export function planFor(item: CartItem, plan: ContentPlan | null, index: number): PlanItem | null {
  if (!plan) return null;
  return plan.items.find((p) => p.key === item.key) ?? plan.items[index] ?? null;
}

/** Ключи позиций корзины, которые план признал неподходящими. */
export function unfitKeys(cart: CartItem[], plan: ContentPlan | null): string[] {
  if (!plan) return [];
  return cart.filter((c, i) => planFor(c, plan, i)?.status === 'no').map((c) => c.key);
}

/** Неподходящие моды корзины, у которых план нашёл равноценную замену (владелец 27.11). */
export function replacements(cart: CartItem[], plan: ContentPlan | null): { key: string; alt: NonNullable<PlanItem['alternative']> }[] {
  if (!plan) return [];
  return cart.flatMap((c, i) => {
    const p = planFor(c, plan, i);
    return p?.status === 'no' && p.alternative ? [{ key: c.key, alt: p.alternative }] : [];
  });
}

/** Заменить позиции корзины аналогами на тех же местах (аналог уже в корзине — просто убрать оригинал). */
export function cartReplace(cart: CartItem[], pairs: { key: string; alt: { key: string; title: string } }[]): CartItem[] {
  const out: CartItem[] = [];
  for (const c of cart) {
    const r = pairs.find((x) => x.key === c.key);
    if (!r) out.push(c);
    else if (!cart.some((x) => x.key === r.alt.key) && !out.some((x) => x.key === r.alt.key)) out.push({ key: r.alt.key, kind: 'mod', title: r.alt.title, icon: null, from: c.from });
  }
  return out;
}

/** Итог корзины одной строкой: «12 модов, 1 шейдер + 4 зависимости · ≈ 86 МБ». */
export function cartSummary(cart: CartItem[], plan: ContentPlan | null): string {
  if (!cart.length) return 'Пока пусто — добавь набор или найди мод';
  const counts = new Map<CatalogKind, number>();
  for (const c of cart) counts.set(c.kind, (counts.get(c.kind) ?? 0) + 1);
  const words: Record<CatalogKind, [string, string, string]> = {
    mod: ['мод', 'мода', 'модов'],
    modpack: ['сборка', 'сборки', 'сборок'],
    resourcepack: ['ресурспак', 'ресурспака', 'ресурспаков'],
    shader: ['шейдер', 'шейдера', 'шейдеров'],
    datapack: ['датапак', 'датапака', 'датапаков'],
    plugin: ['плагин', 'плагина', 'плагинов'],
    world: ['карта', 'карты', 'карт'],
  };
  const parts = [...counts].map(([k, n]) => plural(n, ...words[k]));
  let s = parts.join(', ');
  if (plan?.added.length) s += ` + ${plural(plan.added.length, 'нужный мод', 'нужных мода', 'нужных модов')}`;
  if (plan && plan.sizeBytes > 0) s += ` · ≈ ${formatSize(plan.sizeBytes)}`;
  return s;
}

/** Ключ, по которому план устаревает: состав корзины. */
export function cartSignature(cart: CartItem[]): string {
  return cart.map((c) => `${c.kind}:${c.key}`).join('|');
}

/** Кнопка «Собрать»: что на ней написать и можно ли жать. */
export function buildAction(cart: CartItem[], plan: ContentPlan | null, planning: boolean, offline: boolean): { label: string; enabled: boolean; fix: boolean } {
  if (offline) return { label: 'Нет связи — собрать нельзя', enabled: false, fix: false };
  if (!cart.length) return { label: 'Собрать', enabled: false, fix: false };
  if (planning || !plan) return { label: 'Проверяем совместимость…', enabled: false, fix: false };
  const bad = unfitKeys(cart, plan).length;
  if (bad) {
    // сначала замена равноценными, отказ — только если замены нет (владелец 27.11)
    const alts = replacements(cart, plan).length;
    const label = alts === bad ? `Заменить неподходящие (${bad})` : alts ? `Заменить ${alts}, убрать ${bad - alts}` : `Убрать неподходящие (${bad})`;
    return { label, enabled: true, fix: true };
  }
  const n = plan.install.length;
  return { label: n ? `Собрать · ${plural(n, 'позиция', 'позиции', 'позиций')}` : 'Собрать', enabled: n > 0, fix: false };
}

/** Версии Minecraft проекта коротко: «1.16.5 – 1.21.1» (только релизы). */
export function versionRange(list: string[]): string {
  const rel = list.filter((v) => /^\d+\.\d+(\.\d+)?$/.test(v));
  if (!rel.length) return '';
  const key = (v: string) => v.split('.').map((x) => x.padStart(3, '0')).join('.');
  const sorted = [...rel].sort((a, b) => key(a).localeCompare(key(b)));
  return sorted.length === 1 ? sorted[0] : `${sorted[0]} – ${sorted[sorted.length - 1]}`;
}
