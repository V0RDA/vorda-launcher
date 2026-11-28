// Образ игрока: что надето (сохранено) и что примеряется. Правила старой Мастерской:
// плащ и крылья вместе не носятся; «Снять» — 'none'; движение (emote) всегда есть.
// modLook — файл config/vorda-wardrobe.json для мода VORDA Nexus (формат v1 + extended, как в старом лаунчере).
import type { WItem } from './catalog';
import { validIds } from '../skins/skinplus';

export const LOOK_SLOTS = ['hat', 'hair', 'face', 'ears', 'body', 'cape', 'wings', 'pet', 'aura'] as const;
export type LookSlot = (typeof LOOK_SLOTS)[number];
export interface Look {
  version: 2;
  skin: string; // id скина, 'custom' (свой PNG) или 'account' (скин аккаунта Ely.by/Microsoft — не заменять)
  model: 'default' | 'slim';
  customSkin?: string; // data:image/png;base64 64×64
  hat: string; hair: string; face: string; ears: string; body: string; cape: string; wings: string; pet: string; aura: string;
  emote: string;
  scene: string;
  /** VORDA Skin+: объёмные части скина (toWire из lib/skins/skinplus.ts). В vorda-wardrobe.json НЕ пишется —
      ядро кладёт его отдельным файлом config/vorda-skinplus.json (wardrobe_save → skinPlus). */
  skinPlus?: Record<string, unknown>;
}
/** 29.11 («пропадают скины»): по умолчанию — скин аккаунта. Раньше был 'explorer', и мод надевал его поверх скина
    Ely.by/Microsoft, стоило игроку сохранить образ, не выбирая скин (например, только шапку). */
export const ACCOUNT_SKIN = 'account';
export const DEFAULT_LOOK: Look = {
  version: 2, skin: ACCOUNT_SKIN, model: 'default',
  hat: 'none', hair: 'none', face: 'none', ears: 'none', body: 'none', cape: 'none', wings: 'none', pet: 'none', aura: 'none',
  emote: 'Idle', scene: 'studio',
};

/** Надеть вещь (или снять, если она уже надета и снимается). Возвращает новый образ и что пришлось снять. */
/* ---------- Совместимость (бриф владельца, §12): что нельзя надеть вместе и почему ----------
   Правила — данными. Если мод Nexus пришлёт свои conflicts у вещи, они добавятся к этим. */
type Lite = Pick<WItem, 'slot' | 'id'> & Partial<Pick<WItem, 'm' | 'sub' | 'conflicts'>>;
const HELMET = ['helmet', 'hood', 'pumpkin'];
const HAT_KIND = (m = '') => (['kabuto', 'greathelm', 'viking', 'hornedHelm', 'plumeHelm', 'pharaoh', 'astro'].includes(m) ? 'helmet' : m === 'hood' ? 'hood' : m === 'pumpkin' ? 'pumpkin' : '');
const BACK_FULL = ['jetpack'];
const BACK = ['backpack', 'quiver', 'jetpack'];
export interface Conflict {
  slot: LookSlot;
  why: string;
}
/** Почему вещи a и b не носятся вместе (или null). Симметрично. */
export function conflictOf(a: Lite, b: Lite): string | null {
  const pair = (x: Lite, y: Lite): string | null => {
    if (x.slot === 'cape' && y.slot === 'wings') return 'Плащ и крылья вместе не носятся.';
    if (x.slot === 'hat' && HELMET.includes(HAT_KIND(x.m)) && (y.slot === 'hair' || y.slot === 'ears')) return 'Шлем и капюшон закрывают причёску, уши и рога.';
    if (x.slot === 'body' && BACK.includes(x.m ?? '') && y.slot === 'cape') return 'Предмет за спиной и плащ мешают друг другу.';
    if (x.slot === 'body' && BACK_FULL.includes(x.m ?? '') && y.slot === 'wings') return 'Ранец-ракета занимает место крыльев.';
    if (x.conflicts?.includes(y.slot)) return 'Эти вещи не носятся вместе.';
    return null;
  };
  return pair(a, b) ?? pair(b, a);
}

/** Надеть вещь (или снять, если она уже надета). Возвращает новый образ и что пришлось снять (с причиной).
    get — найти вещь по ключу 'slot:id' (нужно для правил по форме вещи: шлем, ранец). */
export function wear(look: Look, i: Lite, get?: (key: string) => Lite | undefined): { look: Look; removed: Conflict[]; off: boolean } {
  const s = i.slot;
  if (s === 'skin') {
    const { skinPlus: _, ...rest } = look; // классический скин снимает объёмные части Skin+
    return { look: { ...rest, skin: i.id }, removed: [], off: false };
  }
  if (s === 'emote') return { look: { ...look, emote: i.id }, removed: [], off: false };
  if (s === 'scene') return { look: { ...look, scene: i.id }, removed: [], off: false };
  const slot = s as LookSlot;
  if (look[slot] === i.id) return { look: { ...look, [slot]: 'none' }, removed: [], off: true };
  const next: Look = { ...look, [slot]: i.id };
  const removed: Conflict[] = [];
  for (const o of LOOK_SLOTS) {
    if (o === slot || look[o] === 'none') continue;
    const other: Lite = get?.(`${o}:${look[o]}`) ?? { slot: o, id: look[o] };
    const why = conflictOf(i, other);
    if (why) {
      next[o] = 'none';
      removed.push({ slot: o, why });
    }
  }
  return { look: next, removed, off: false };
}

/** Ключи 'slot:id' всего, что есть в образе (для подсветки карточек). */
export function keysOf(look: Look): Set<string> {
  const out = new Set<string>([`skin:${look.skin}`, `emote:${look.emote}`, `scene:${look.scene}`]);
  for (const s of LOOK_SLOTS) if (look[s] !== 'none') out.add(`${s}:${look[s]}`);
  return out;
}

/** Убрать из образа всё, чего у игрока нет (после «Снять примерку» и перед сохранением). */
export function onlyOwned(look: Look, owned: (key: string) => boolean, base: Look = DEFAULT_LOOK): Look {
  const out = { ...look };
  if (look.skin !== 'custom' && look.skin !== ACCOUNT_SKIN && !owned(`skin:${look.skin}`)) out.skin = base.skin;
  if (!owned(`emote:${look.emote}`)) out.emote = base.emote;
  if (!owned(`scene:${look.scene}`)) out.scene = base.scene;
  for (const s of LOOK_SLOTS) if (look[s] !== 'none' && !owned(`${s}:${look[s]}`)) out[s] = base[s] !== 'none' && owned(`${s}:${base[s]}`) ? base[s] : 'none';
  return out;
}

/** Вещи образа, которых у игрока нет — их покупают одной кнопкой «Купить образ». */
export function missing(look: Look, items: Map<string, WItem>): WItem[] {
  return [...keysOf(look)].map((k) => items.get(k)).filter((i): i is WItem => !!i && !i.owned);
}

export function sameLook(a: Look, b: Look): boolean {
  return JSON.stringify({ ...a, customSkin: a.customSkin ?? null }) === JSON.stringify({ ...b, customSkin: b.customSkin ?? null });
}

const customPng = (s: unknown): s is string => typeof s === 'string' && s.length < 90000 && /^data:image\/png;base64,[A-Za-z0-9+/=]+$/.test(s);

/** Принять сохранённый образ (localStorage, файл из игры) — или null, если он испорчен. */
export function normalizeLook(o: unknown, exists: (key: string) => boolean): Look | null {
  if (!o || typeof o !== 'object') return null;
  const r = o as Record<string, unknown>;
  if (r.version !== 1 && r.version !== 2) return null;
  const src = r.version === 1 && r.extended && typeof r.extended === 'object' ? { ...r, ...(r.extended as object) } : r;
  const look: Look = { ...DEFAULT_LOOK };
  if (src.skin === 'custom') {
    if (!customPng(src.customSkin)) return null;
    look.skin = 'custom';
    look.customSkin = src.customSkin;
  } else if (src.skin === ACCOUNT_SKIN) look.skin = ACCOUNT_SKIN;
  else if (typeof src.skin === 'string' && exists(`skin:${src.skin}`)) look.skin = src.skin;
  else return null;
  look.model = src.model === 'slim' ? 'slim' : 'default';
  for (const s of LOOK_SLOTS) {
    const id = src[s];
    look[s] = typeof id === 'string' && (id === 'none' || exists(`${s}:${id}`)) ? id : 'none';
  }
  if (typeof src.emote === 'string' && exists(`emote:${src.emote}`)) look.emote = src.emote;
  if (typeof src.scene === 'string' && exists(`scene:${src.scene}`)) look.scene = src.scene;
  if (look.skin === 'custom' && validIds(src.skinPlus)) look.skinPlus = src.skinPlus as Record<string, unknown>;
  return look;
}

// Мод знает «старые» значения напрямую, остальное — через extended (контракт Nexus, docs nexus-contract).
const LEGACY: Record<string, string[]> = {
  skin: ['explorer', 'sakura', 'arcanist', 'custom'],
  hat: ['wizard', 'goggles', 'crown'],
  cape: ['aurora', 'sakura'],
  aura: ['crystal', 'stars', 'sakura'],
  emote: ['Idle', 'Wave', 'Dance', 'Shuffle', 'Clap', 'Victory', 'Nod', 'Salute', 'Heart', 'Zen', 'Walk', 'Groove'],
};
export interface ModLook {
  version: 1;
  skin: string; hat: string; cape: string; emote: string; model: 'default' | 'slim'; aura: string;
  customSkin?: string;
  /** только строки: в моде extended — Map<String,String>, объект внутри ломает весь файл у модов 1.0–1.4.2 */
  extended: Record<string, string>;
}
/** generatedSkin — PNG скина, нарисованного лаунчером (для скинов, которых мод не знает). */
export function modLook(look: Look, generatedSkin?: string | null): ModLook {
  const pick = (slot: string, id: string, fallback: string) => (LEGACY[slot].includes(id) ? id : fallback);
  const out: ModLook = {
    version: 1,
    skin: pick('skin', look.skin, 'explorer'),
    hat: pick('hat', look.hat, look.face === 'goggles' ? 'goggles' : 'none'),
    cape: pick('cape', look.cape, 'none'),
    emote: pick('emote', look.emote, 'Idle'),
    model: look.model,
    aura: pick('aura', look.aura, 'none'),
    extended: Object.fromEntries([...LOOK_SLOTS, 'emote', 'skin'].map((s) => [s, look[s as keyof Look] as string])),
  };
  // скин аккаунта: старые моды (до 1.5.3) id «account» не знают — им «explorer», мод 1.5.3 читает extended.skin
  if (look.skin === ACCOUNT_SKIN) return out;
  if (look.skin === 'custom' && look.customSkin) out.customSkin = look.customSkin;
  else if (customPng(generatedSkin) && !LEGACY.skin.includes(look.skin)) {
    out.skin = 'custom';
    out.customSkin = generatedSkin;
  }
  return out;
}

/** Палитра цвета ника (контракт Nexus и ядра): другое значение ядро отвергнет. */
export const NICKS = ['patina', 'copper', 'amethyst', 'frost', 'gold', 'rose', 'mint', 'white'];
/** Цвета палитры мода (core/AppearanceNet.NICK) — чтобы перевести цвет с сайта в ближайший цвет мода. */
const NICK_RGB: Record<string, number> = { patina: 0x6be0c4, copper: 0xf2a36c, amethyst: 0xb79cff, frost: 0x9cd3ff, gold: 0xffd36b, rose: 0xff8fb1, mint: 0x7ff0c0, white: 0xffffff };
/**
 * Сайт хранит цвет ника как hex своей палитры (site/lib/badges.mjs NICK_COLORS), а мод и ядро понимают только id
 * своей палитры (patina, copper…) — менять их контракт нельзя: id ходят между игроками разных версий мода.
 * Поэтому hex переводится в ближайший цвет мода; id пропускается как есть. 27.11: раньше hex молча выпадал из файла.
 */
export function modNick(c: string | null | undefined): string | null {
  if (!c) return null;
  if (NICKS.includes(c)) return c;
  if (!/^#[0-9a-f]{6}$/i.test(c)) return null;
  const v = parseInt(c.slice(1), 16);
  const d = (a: number, b: number) => ((a >> 16) - (b >> 16)) ** 2 + (((a >> 8) & 255) - ((b >> 8) & 255)) ** 2 + ((a & 255) - (b & 255)) ** 2;
  return NICKS.filter((n) => n !== 'white').reduce((best, n) => (d(v, NICK_RGB[n]) < d(v, NICK_RGB[best]) ? n : best), 'patina');
}

/** config/vorda-owned.json: купленные движения и VORDA+ (контракт Nexus 1.0). */
export function ownedFile(items: WItem[], plus: { active: boolean; endsAt: string | null; nick?: string | null }) {
  const moves = items.filter((i) => i.slot === 'emote' && i.source !== 'free' && i.owned).map((i) => i.id);
  return { version: 1 as const, moves, ...(plus.active ? { plus: { active: true, ...(plus.endsAt ? { until: plus.endsAt } : {}), ...(modNick(plus.nick) ? { nick: modNick(plus.nick) } : {}) } } : {}) };
}

/**
 * 29.11: один раз переводим сохранённый «explorer» в «скин аккаунта». Прежде explorer стоял по умолчанию и
 * записывался в каждый сохранённый образ — отличить его от выбранного нельзя, а заменял он скин Ely.by/Microsoft.
 * Кто хотел именно «Искателя», наденет его снова одной кнопкой.
 */
export function migrateAccountSkin(look: Look, done: boolean): { look: Look; changed: boolean } {
  if (done || look.skin !== 'explorer') return { look, changed: false };
  return { look: { ...look, skin: ACCOUNT_SKIN }, changed: true };
}
