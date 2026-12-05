// Каталог Мастерской: ~890 вещей старого лаунчера (catalog.json, собирается tools/build-workshop-catalog.mjs)
// + витрина сайта (цены, что куплено, что надето) + награды «Костра». Чистые функции — проверяются в catalog.test.ts.
import type { IconName } from '../icons/icons';
import { WINTER, WINTER_SUB } from './winter';

export type Slot = 'skin' | 'hat' | 'hair' | 'face' | 'ears' | 'body' | 'cape' | 'wings' | 'pet' | 'aura' | 'emote' | 'scene' | 'graffiti';
export type Rarity = 'base' | 'common' | 'uncommon' | 'rare' | 'epic' | 'legendary' | 'mythic';
export type Source = 'free' | 'shop' | 'reward' | 'streak';
export interface AuraSpec {
  e: string; // rise | orbit | fall | spiral | …
  s: string; // spark | star | petal | flame | shard | …
  c: string[];
  n: number;
  ring?: boolean;
  /** id ауры: по нему — слои частиц VORDA 2.0 (auraFx.ts) */
  id?: string;
}
export interface WItem {
  key: string; // 'slot:id'
  slot: Slot;
  id: string;
  name: string;
  rarity: Rarity;
  sub: string;
  m: string; // модель (форма)
  p: string; // палитра
  kind: 'dance' | 'emote' | null;
  source: Source;
  price: number | null; // ворды; null — не продаётся
  how: string | null;
  streak: number | null; // дней «Костра»
  soon: boolean; // есть в моде, на витрине сайта ещё нет
  duo: boolean;
  small: boolean;
  aura: AuraSpec | null;
  owned: boolean;
  /** Движение: real — по реальному референсу, original — придумано для VORDA. Только для внутреннего учёта:
      продаются все одинаково (решение владельца 20.11), в витрине не подчёркивается, имён артистов и песен нет. */
  origin: 'real' | 'original' | null;
  ref: { title?: string; author?: string; url?: string; year?: number } | null;
  about: string | null;
  /** Характерная поза для миниатюры движения, доля цикла 0..1 */
  pose: number;
  /** Слоты, с которыми вещь не носится (из данных мода) */
  conflicts?: string[];
  /** Граффити: номер клетки в атласе мода (GRAFFITI_ATLAS, 8 колонок по 64 px) */
  cell?: number;
  /** Плащ из «Ателье игроков»: готовая текстура 64×32 (data URL) вместо узора по m/p */
  tex?: string;
}
type Row = [Slot, string, string, Rarity, string, string, string, Record<string, unknown>?];
export interface CatalogFile {
  version: 1;
  streak: { days: number; kind: string; id: string; title: string; text: string }[];
  rows: Row[];
}

export const RARITY: Record<Rarity, { name: string; color: string; rank: number }> = {
  base: { name: 'Базовое', color: '#9aa0ad', rank: 0 },
  common: { name: 'Обычное', color: '#c9ced8', rank: 1 },
  uncommon: { name: 'Необычное', color: '#6be0a0', rank: 2 },
  rare: { name: 'Редкое', color: '#5bb8ff', rank: 3 },
  epic: { name: 'Эпическое', color: '#b98cff', rank: 4 },
  legendary: { name: 'Легендарное', color: '#ffb84d', rank: 5 },
  mythic: { name: 'Мифическое', color: '#ff6b9a', rank: 6 },
};

export type TabId = 'shop' | 'mine' | 'looks' | 'skin' | 'head' | 'body' | 'cape' | 'wings' | 'pet' | 'aura' | 'emote' | 'dance' | 'scene' | 'graffiti' | 'atelier';
export interface Tab {
  id: TabId;
  label: string;
  icon: IconName;
  slots: Slot[];
  kind?: 'dance' | 'emote';
  subs?: [string, string][]; // [sub или slot, подпись]
  hint: string;
}
export const TABS: Tab[] = [
  { id: 'shop', label: 'Витрина', icon: 'bag', slots: [], hint: 'Вещи за ворды и награды: остаются в аккаунте навсегда и видны друзьям в игре.' },
  { id: 'skin', label: 'Скины', icon: 'shirt', slots: ['skin'], hint: 'Объёмные образы VORDA Skin+, конструктор и классические PNG 64×64' },
  { id: 'head', label: 'Голова', icon: 'hat', slots: ['hat', 'hair', 'face', 'ears'], subs: [['hat', 'Шляпы'], ['hair', 'Причёски'], ['face', 'Лицо'], ['ears', 'Уши и рога']], hint: 'Шляпы, причёски, очки и маски, уши и рога.' },
  { id: 'body', label: 'Тело', icon: 'shield', slots: ['body'], subs: [['armor', 'Доспехи'], ['clothes', 'Одежда'], ['gear', 'Снаряжение'], ['magic', 'Магия']], hint: 'Доспехи, одежда и снаряжение поверх скина.' },
  { id: 'cape', label: 'Плащи', icon: 'cape', slots: ['cape'], subs: [['emblem', 'Гербы'], ['nature', 'Стихии'], ['flags', 'Флаги'], ['living', 'Живые'], ['atelier', 'Ателье']], hint: 'Плащ и крылья вместе не носятся — надетое заменит другое.' },
  { id: 'wings', label: 'Крылья', icon: 'wings', slots: ['wings'], subs: [['feather', 'Перья'], ['membrane', 'Перепонки'], ['insect', 'Лёгкие'], ['magic', 'Магия и техника']], hint: 'Крылья машут в игре, когда ты прыгаешь и летаешь.' },
  { id: 'pet', label: 'Питомцы', icon: 'pet', slots: ['pet'], subs: [['ground', 'Бегают'], ['flying', 'Летают'], ['spirits', 'Духи']], hint: 'Питомец ходит рядом в игре и в лобби.' },
  { id: 'aura', label: 'Ауры', icon: 'aura', slots: ['aura'], subs: [['nature', 'Природа'], ['magic', 'Магия'], ['elements', 'Стихии'], ['fun', 'Праздник']], hint: 'Частицы вокруг героя. В игре их можно приглушить в настройках Nexus.' },
  { id: 'emote', label: 'Эмоции', icon: 'star', slots: ['emote'], kind: 'emote', subs: [['gesture', 'Жесты'], ['reaction', 'Реакции'], ['action', 'Действия'], ['pose', 'Позы']], hint: 'Эмоции — на колесе в игре (клавиша B в VORDA Nexus).' },
  { id: 'dance', label: 'Танцы', icon: 'dance', slots: ['emote'], kind: 'dance', subs: [['street', 'Уличные'], ['party', 'Вечеринка'], ['classic', 'Классика'], ['funny', 'Смешные']], hint: 'Танцы видят все рядом с модом VORDA Nexus. Парные — зови друга.' },
  // раздела «Фон» нет (27.11, решение владельца: лагал); купленные фоны остаются в аккаунте — slot scene, см. visible
  { id: 'graffiti', label: 'Граффити', icon: 'palette', slots: ['graffiti'], subs: [['words', 'Слова'], ['fun', 'Приколы'], ['vibe', 'Вайб'], ['anime', 'Аниме'], ['crown', 'Короны']], hint: 'В игре: клавиша G — колесо граффити. Бесплатные уже в колесе, купленные добавятся к ним.' },
  // «Ателье игроков» (lib/atelier): свой редактор плаща и граффити, лента работ игроков — вещей каталога во вкладке нет
  { id: 'atelier', label: 'Ателье', icon: 'palette', slots: [], hint: 'Нарисуй плащ или граффити, продавай в ленте и получай половину с каждой продажи.' },
  { id: 'mine', label: 'Моё', icon: 'check', slots: [], hint: 'Всё, что у тебя есть: купленное, награды и открытое «Костром».' },
  { id: 'looks', label: 'Образы', icon: 'layers', slots: [], hint: 'Сохрани до 12 образов и переключайся одним кликом.' },
];

export const SLOT_NAME: Record<Slot, string> = {
  skin: 'Скин', hat: 'Шляпа', hair: 'Причёска', face: 'Лицо', ears: 'Уши и рога', body: 'Тело', cape: 'Плащ',
  wings: 'Крылья', pet: 'Питомец', aura: 'Аура', emote: 'Движение', scene: 'Фон', graffiti: 'Граффити',
};

/** Ответ сайта на GET cosmetics (lib/cosmetics.mjs → showcase). */
export interface Showcase {
  shop: boolean;
  balance: { vords: number } | null;
  /** early — новый танец до начала продажи (VORDA+ покупает на неделю раньше): без цены — «скоро» */
  items: { key: string; price: number | null; owned: boolean; early?: 'early' | 'soon' }[];
  equipped: Record<string, string>;
}

/** Строки каталога + витрина сайта + рекорд «Костра» → вещи для экрана. */
/** 29.11: «Скин аккаунта» — первым среди скинов: Мастерская не заменяет скин Ely.by/Microsoft (мод Nexus 1.5.3+). */
const ACCOUNT_ROW: Row = ['skin', 'account', 'Скин аккаунта', 'base', 'base', 'png', '', { about: 'Твой скин Ely.by или Microsoft — в игре он остаётся как есть, вещи Мастерской надеваются поверх.' }];
export function buildItems(file: CatalogFile, showcase: Showcase | null, streakBest: number): WItem[] {
  const server = new Map((showcase?.items ?? []).map((s) => [s.key, s]));
  const rows = file.rows.some((r) => r[0] === 'skin') && !file.rows.some((r) => r[0] === 'skin' && r[1] === 'account') ? [ACCOUNT_ROW, ...file.rows] : file.rows;
  return rows.map(([slot, id, name, rarity, sub, m, p, x = {}]) => {
    const key = slot + ':' + id;
    const s = server.get(key);
    const src = x.src as 'shop' | 'reward' | undefined;
    const streak = typeof x.streak === 'number' ? x.streak : null;
    const move = slot === 'emote' && (x.k === 'dance' || x.k === 'emote');
    // Движение, которое мод пометил shop:false (раньше — реальные референсы), теперь тоже продаётся
    const source: Source = streak ? 'streak' : (src ?? (move && x.noShop === true ? 'shop' : 'free'));
    // Цена — только с сайта, когда витрина открыта; иначе — из каталога (для показа «скоро»).
    // Танцы по чужой хореографии не продаются без решения владельца — цену не показываем вовсе.
    // Движения продаются все (и по реальным референсам — решение владельца 20.11). Цена — с сайта; без неё —
    // из каталога мода, а если и там нет — по шкале редкостей (MOVE_PRICE).
    const sellable = source === 'shop';
    const price = sellable ? (s?.price ?? (typeof x.price === 'number' && x.price > 0 ? x.price : (MOVE_PRICE[rarity] ?? null))) : null;
    const owned = source === 'free' ? true : source === 'streak' ? streakBest >= (streak ?? Infinity) : !!s?.owned;
    return {
      key, slot, id, name, rarity, sub, m, p,
      kind: (x.k as WItem['kind']) ?? null,
      source, price, owned,
      how: (x.how as string) ?? null,
      streak,
      // review — движение ещё не проверено в игре: «скоро» и не продаётся, даже если сайт уже отдал цену (27.11)
      soon: !!x.review || (!!s?.early && s.price === null && !s.owned) || ((!!x.soon || (move && x.noShop === true)) && !s),
      duo: !!x.duo,
      small: !!x.small,
      // id — чтобы Aura.svelte взяла слои ауры VORDA 2.0 (auraLooks.json, сессия cosmetics-fx)
      aura: x.aura ? { ...(x.aura as AuraSpec), id } : null,
      origin: (x.origin as WItem['origin']) ?? (slot === 'emote' ? 'original' : null),
      ref: (x.ref as WItem['ref']) ?? null,
      about: (x.about as string) ?? null,
      pose: typeof x.pose === 'number' ? x.pose : 0.3,
      ...(Array.isArray(x.conflicts) ? { conflicts: x.conflicts as string[] } : {}),
      // retired — снято владельцем (04.12: движения с клинком): не показываем, кроме уже купленного (права сохраняются)
      ...(x.retired ? { retired: true } : {}),
    };
  }).filter((i) => !(i as { retired?: boolean }).retired || (i.source === 'shop' && i.owned));
}

/* ---------- Граффити VORDA Nexus 1.5 (клавиша G — колесо граффити) ----------
   public/graffiti/catalog.json и atlas.png — копии файлов мода (mod/.../assets/vorda_nexus/graffiti/catalog.json,
   textures/graffiti/atlas.png). Платные продаёт сайт (cosmetics.mjs, ключи graffiti:<id>), бесплатные есть у всех. */
export interface GraffitiFile {
  version: 1;
  cell: number;
  columns: number;
  size: number;
  atlas: string;
  items: { id: string; name: string; set: string; price: number; cell: number }[];
}
export const GRAFFITI_ATLAS = '/graffiti/atlas.png';
export const GRAFFITI_COLS = 8;
/** Редкость по цене — та же шкала, что у граффити на сайте (10 — необычное, 20 — редкое, 40 — эпическое). */
export function graffitiRarity(price: number): Rarity {
  return price <= 0 ? 'common' : price <= 10 ? 'uncommon' : price <= 20 ? 'rare' : price <= 40 ? 'epic' : price <= 60 ? 'legendary' : 'mythic';
}
/** background-position клетки атласа (атлас квадратный, cols × cols клеток): проценты для background-size cols×100%. */
export function graffitiPos(cell: number, cols = GRAFFITI_COLS): string {
  const pct = (n: number) => (cols > 1 ? Math.round(((n * 100) / (cols - 1)) * 1e4) / 1e4 : 0);
  return `${pct(cell % cols)}% ${pct(Math.floor(cell / cols))}%`;
}
/** Каталог граффити мода + витрина сайта → вещи Мастерской (слот graffiti). */
export function buildGraffiti(file: GraffitiFile, showcase: Showcase | null): WItem[] {
  const server = new Map((showcase?.items ?? []).map((s) => [s.key, s]));
  return file.items.map((g) => {
    const key = 'graffiti:' + g.id;
    const s = server.get(key);
    const paid = g.price > 0;
    const price = paid ? (s?.price ?? g.price) : null;
    return {
      key, slot: 'graffiti', id: g.id, name: g.name,
      rarity: graffitiRarity(price ?? 0),
      sub: g.set, m: 'graffiti', p: '',
      kind: null,
      source: paid ? 'shop' : 'free',
      price,
      owned: !paid || !!s?.owned,
      how: null, streak: null,
      // витрина сайта ответила, но этой граффити на ней ещё нет — «скоро»
      soon: paid && !!showcase && !s,
      duo: false, small: false, aura: null, origin: null, ref: null, about: null, pose: 0,
      cell: g.cell,
    };
  });
}

export type Sort = 'order' | 'rarity' | 'price' | 'name';
/** Цена движения по редкости (шкала витрины, согласована с модом Nexus): обычное — бесплатно. */
export const MOVE_PRICE: Partial<Record<Rarity, number>> = { uncommon: 10, rare: 20, epic: 40, legendary: 60, mythic: 80 };
/** На витрине сначала то, что видно на персонаже издалека, потом движения. */
const SHOP_ORDER: Slot[] = ['wings', 'cape', 'aura', 'pet', 'hat', 'body', 'face', 'ears', 'hair', 'skin', 'scene', 'emote', 'graffiti'];
export interface Filter {
  tab: TabId;
  sub: string | null;
  q: string;
  sort: Sort;
  only: 'all' | 'owned' | 'locked' | 'fav' | 'worn';
}

/** Что показать во вкладке. `fav` — избранное, `worn` — ключи надетого. */
export function visible(items: WItem[], f: Filter, fav: Set<string>, worn: Set<string>): WItem[] {
  const tab = TABS.find((t) => t.id === f.tab);
  const q = f.q.trim().toLowerCase();
  // зимняя подборка: на витрине показываем и бесплатные зимние вещи — это коллекция, а не только магазин
  const winter = f.sub === WINTER_SUB;
  let list = items.filter((i) => {
    if (i.slot === 'scene') return false; // фоны в Мастерской не показываются (раздел убран 27.11)
    if (f.tab === 'shop') { if (i.source === 'free' && !winter) return false; }
    else if (f.tab === 'mine') { if (i.source === 'free' || !i.owned) return false; }
    else if (f.tab === 'looks') return false;
    else if (tab) {
      if (!tab.slots.includes(i.slot)) return false;
      if (tab.kind && i.kind !== tab.kind) return false;
    }
    if (winter) {
      if (!WINTER.has(i.key)) return false;
    } else if (f.sub?.startsWith('o:')) {
      if (i.origin !== f.sub.slice(2)) return false;
    } else if (f.sub && i.sub !== f.sub && i.slot !== f.sub) return false;
    if (q && !i.name.toLowerCase().includes(q) && !i.id.includes(q)) return false;
    if (f.only === 'owned' && !i.owned) return false;
    if (f.only === 'locked' && i.owned) return false;
    if (f.only === 'fav' && !fav.has(i.key)) return false;
    if (f.only === 'worn' && !worn.has(i.key)) return false;
    return true;
  });
  if (f.sort === 'rarity') list = [...list].sort((a, b) => RARITY[b.rarity].rank - RARITY[a.rarity].rank);
  else if (f.sort === 'name') list = [...list].sort((a, b) => a.name.localeCompare(b.name, 'ru'));
  else if (f.sort === 'price') list = [...list].sort((a, b) => (a.price ?? -1) - (b.price ?? -1));
  else if (f.tab === 'shop') list = [...list].sort((a, b) => Number(a.soon) - Number(b.soon) || SHOP_ORDER.indexOf(a.slot) - SHOP_ORDER.indexOf(b.slot) || Number(a.owned) - Number(b.owned) || RARITY[b.rarity].rank - RARITY[a.rarity].rank);
  return list;
}

export type ItemState = 'worn' | 'trying' | 'owned' | 'buy' | 'streak' | 'reward' | 'soon' | 'closed';
/** Состояние карточки: что написать и какую кнопку показать. */
export function stateOf(i: WItem, saved: Set<string>, look: Set<string>, shopOpen: boolean): ItemState {
  if (i.owned) return saved.has(i.key) ? 'worn' : look.has(i.key) ? 'trying' : 'owned';
  if (look.has(i.key)) return 'trying';
  if (i.soon) return 'soon';
  if (i.source === 'streak') return 'streak';
  if (i.source === 'reward') return 'reward';
  return shopOpen ? 'buy' : 'closed';
}

export const STATE_TEXT: Record<ItemState, string> = {
  worn: 'Надето',
  trying: 'Примерка',
  owned: 'Есть у тебя',
  buy: 'Купить',
  streak: 'Награда «Костра»',
  reward: 'Награда',
  soon: 'Скоро',
  closed: 'Витрина скоро',
};

export function plural(n: number, forms: [string, string, string]): string {
  const a = Math.abs(n) % 100, b = a % 10;
  return forms[a > 10 && a < 20 ? 2 : b === 1 ? 0 : b >= 2 && b <= 4 ? 1 : 2];
}
export const vords = (n: number) => `${n.toLocaleString('ru-RU')} ${plural(n, ['ворд', 'ворда', 'вордов'])}`;
