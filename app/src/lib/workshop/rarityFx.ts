// Язык редкостей (cosmetics-hd, 04.12; концепт docs/concepts-04-12/nexus-v2.html «Язык редкости»): шесть уровней —
// от обычного до мифического — один цвет, свечение, искры и анимация открытия. Та же таблица, что в моде
// (mod core/Rarity.java): легендарная корона выглядит легендарной и в Мастерской, и в игре. Чистые функции (тесты —
// rarityFx.test.ts).
import { CELLS, type AuraLayer } from './auraFx';
import type { Rarity, WItem } from './catalog';

export const NAMES = ['common', 'uncommon', 'rare', 'epic', 'legendary', 'mythic'] as const;
export const TITLES = ['Обычное', 'Необычное', 'Редкое', 'Эпическое', 'Легендарное', 'Мифическое'];
/** Цвета каталога Мастерской (catalog.ts RARITY) — в моде те же числа */
export const COLORS = [0xc9ced8, 0x6be0a0, 0x5bb8ff, 0xb98cff, 0xffb84d, 0xff6b9a];
/** Сила свечения карточки и вещи 0..1 */
export const GLOW = [0, 0, 0.15, 0.35, 0.55, 0.75];
/** Искр в момент открытия */
export const SPARKS = [0, 1, 0, 6, 10, 16];
/** Длительность открытия, секунды */
export const REVEAL = [0.5, 0.8, 1.2, 1.6, 2.2, 2.8];
/** Слоты, чья редкость видна в мире (у ауры свои частицы, у движений и скинов — нет) */
export const WORN = ['hat', 'hair', 'face', 'ears', 'body', 'cape', 'wings', 'pet'];

/** Уровень 0..5; «базовое» и неизвестное — 0 */
export function tier(r: Rarity | string | null | undefined): number {
  const i = NAMES.indexOf((r ?? '') as (typeof NAMES)[number]);
  return i < 0 ? 0 : i;
}
export const hex = (c: number) => '#' + c.toString(16).padStart(6, '0');

/** Где живут искры вещи: голова, грудь, спина или рядом у ног (как якоря wearFx) */
export function anchor(slot: string | null | undefined): 'head' | 'chest' | 'back' | 'side' {
  switch (slot) {
    case 'hat': case 'hair': case 'face': case 'ears': return 'head';
    case 'cape': case 'wings': return 'back';
    case 'pet': return 'side';
    default: return 'chest';
  }
}

/** Самая редкая надетая вещь (как signature() в моде: при равенстве — первая по WORN) */
export function rarest(items: Partial<Record<string, WItem | null>>): { tier: number; slot: string } | null {
  let best = -1, at = '';
  for (const s of WORN) {
    const it = items[s];
    const t = it ? tier(it.rarity) : -1;
    if (t > best) (best = t), (at = s);
  }
  return best < 0 ? null : { tier: best, slot: at };
}

const cell = (n: string) => Math.max(0, CELLS.indexOf(n));
/**
 * Искры редкости в мире — слой движка аур (Rarity.layer в моде): эпическое — мерцающие искры у вещи,
 * легендарное — орбита искр со следом, мифическое — наклонное кольцо звёзд с длинными следами. Ниже эпического — нет.
 */
export function rarityLayer(t: number, slot: string): AuraLayer | null {
  if (t < 3 || t > 5) return null;
  const a = anchor(slot);
  const [y0, y1, r1] = a === 'head' ? [26, 34, 6] : a === 'back' ? [12, 24, 6] : a === 'side' ? [2, 10, 14] : [14, 23, 7];
  const base = { c: [COLORS[t], 0xffffff], add: 1, z0: a === 'back' ? -3 : 0 };
  if (t === 3)
    return { ...base, p: 'rise', cell: cell('star'), n: 2, life: 2.4, dur: 0.9, sz: [1.2, 1.8], r: [r1 * 0.6, r1], y: [y0, y1 + 3], v: 0.4, w: 1, fi: 0.1, fo: 0.5, gl: 2, ga: 0.3, tw: 1 };
  const myth = t === 5, mid = (y0 + y1) / 2;
  return {
    ...base,
    p: 'orbit',
    cell: cell(myth ? 'star' : 'spark'),
    n: myth ? 5 : 3,
    life: 4,
    sz: myth ? [1.3, 1.9] : [1.1, 1.5],
    r: [r1 + (myth ? 3 : 1), r1 + (myth ? 3 : 1)],
    y: [mid, mid],
    v: myth ? 1.1 : 1.6,
    w: myth ? 1.2 : 0.6,
    tl: myth ? 0.25 : 0,
    tr: myth ? 7 : 5,
    td: 0.05,
    fi: 0.2,
    fo: 0.2,
    gl: 2,
    ga: myth ? 0.45 : 0.35,
  };
}

/**
 * Открытие вещи уровня t через s секунд — огибающие 0..1 (Rarity.reveal в моде):
 * [вспышка, радиус кольца, прозрачность кольца, лучи, тряска (px), доля букв имени, темнота].
 */
export function reveal(t: number, s: number): number[] {
  t = Math.max(0, Math.min(5, t));
  const d = REVEAL[t], u = clamp(s / d), r = clamp(s / (0.6 * d)), sh = 0.3 * d;
  return [
    t >= 1 ? Math.max(0, 1 - Math.abs(s - 0.12 * d) / (0.12 * d)) : 0,
    t >= 2 ? 1 - (1 - r) ** 3 : 0,
    t >= 2 ? (1 - r) * (u < 1 ? 1 : 0) : 0,
    t >= 4 ? Math.sin(Math.PI * u) : 0,
    t >= 3 && s < sh ? Math.sin(s * 60) * (1 - s / sh) * 2 : 0,
    t >= 4 ? clamp((s - 0.35 * d) / (0.4 * d)) : 1,
    t === 5 ? Math.max(0, 1 - s / (0.35 * d)) : 0,
  ];
}
const clamp = (v: number) => (v < 0 ? 0 : v > 1 ? 1 : v);
