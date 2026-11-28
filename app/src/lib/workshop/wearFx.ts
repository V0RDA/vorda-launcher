// Лёгкие эффекты надетых вещей в превью Мастерской (сессия cosmetics-fx): данные — /nexus/cosmetic-fx.json
// ({ "slot:id": { type, anchor, every, n, moving?, color } }, их же читает мод: core/CosmeticFx → NexusMoveFx.wear).
// Каждый тип превращается в маленький слой частиц движка аур (auraFx.ts): у места вещи (голова, грудь, спина,
// питомец сбоку) раз в every секунд появляется n частиц и гаснет за dur секунд — как редкие искры в игре.
import { CELLS, type AuraLayer } from './auraFx';

export interface WearFx {
  type: string;
  anchor: string;
  every: number;
  n: number;
  moving?: boolean;
  color: string;
}

let file: Record<string, WearFx> | null = null;
let loading: Promise<Record<string, WearFx> | null> | null = null;
export function loadWearFx(): Promise<Record<string, WearFx> | null> {
  loading ??= fetch('/nexus/cosmetic-fx.json')
    .then((r) => (r.ok ? (r.json() as Promise<Record<string, WearFx>>) : null))
    .then((f) => (file = f))
    .catch(() => null);
  return loading;
}
export const wearFxFile = () => file;

const cell = (n: string) => Math.max(0, CELLS.indexOf(n));
/** Высота и радиус места вещи (пиксели скина, ноги — 0) */
const ANCHOR: Record<string, { y: [number, number]; r: [number, number] }> = {
  head: { y: [26, 34], r: [3, 6] },
  chest: { y: [14, 23], r: [4, 7] },
  back: { y: [12, 24], r: [3, 6] },
  side: { y: [2, 10], r: [12, 16] },
};
/** Вид каждого типа: клетка, путь, размер, сложение, длительность жизни частицы */
const LOOK: Record<string, { cell: string; p: string; sz: [number, number]; add?: number; dur: number; rot?: number; spin?: number; up?: number }> = {
  glint: { cell: 'spark', p: 'rise', sz: [1.2, 1.8], add: 1, dur: 0.7, up: 2 },
  sparkle: { cell: 'star', p: 'rise', sz: [1.4, 2.2], add: 1, dur: 0.9, up: 3 },
  glow: { cell: 'dot', p: 'rise', sz: [1, 1.6], add: 1, dur: 1.4, up: 5 },
  flame: { cell: 'flame', p: 'rise', sz: [1.6, 2.4], add: 1, dur: 0.8, up: 5 },
  ash: { cell: 'dot', p: 'fall', sz: [0.8, 1.2], dur: 1.6, up: 6 },
  smoke: { cell: 'smoke', p: 'rise', sz: [2.4, 3.6], dur: 1.6, up: 5 },
  petals: { cell: 'petal', p: 'fall', sz: [1.6, 2.2], dur: 1.8, rot: 2, spin: 2, up: 8 },
  spore: { cell: 'dot', p: 'rise', sz: [0.8, 1.2], add: 1, dur: 1.8, up: 6 },
  snow: { cell: 'snowflake', p: 'fall', sz: [1.4, 2], dur: 1.8, rot: 2, spin: 1, up: 8 },
  soul: { cell: 'soul', p: 'souls', sz: [1.6, 2.2], add: 1, dur: 1.6, rot: 1, up: 6 },
  zap: { cell: 'bolt', p: 'flash', sz: [2.6, 3.4], add: 1, dur: 0.25, up: 0 },
  notes: { cell: 'note', p: 'rise', sz: [1.8, 2.4], dur: 1.4, up: 6 },
  hearts: { cell: 'heart', p: 'rise', sz: [1.6, 2.2], dur: 1.4, up: 6 },
  bubbles: { cell: 'bubble', p: 'rise', sz: [1.2, 2], dur: 1.4, up: 6 },
  enchant: { cell: 'rune1', p: 'rise', sz: [1.4, 1.8], add: 1, dur: 1.2, up: 5 },
  emerald: { cell: 'gem', p: 'rise', sz: [1.4, 1.8], dur: 1, up: 4 },
};

/** Слои движка аур для эффектов надетых вещей (до maxLayers — дороже не делаем) */
export function wearLayers(fxs: WearFx[], maxLayers = 4): AuraLayer[] {
  const out: AuraLayer[] = [];
  for (const fx of fxs.slice(0, maxLayers)) {
    const look = LOOK[fx.type] ?? LOOK.glint;
    const at = ANCHOR[fx.anchor] ?? ANCHOR.chest;
    const color = parseInt(fx.color.replace('#', '').slice(0, 6), 16) || 0xffffff;
    const y0 = at.y[0], y1 = look.p === 'fall' ? at.y[1] : at.y[1] + (look.up ?? 3);
    out.push({
      p: look.p,
      cell: cell(look.cell),
      cv: fx.type === 'enchant' ? 4 : undefined,
      n: Math.max(1, Math.min(4, fx.n)),
      life: Math.max(1, fx.every),
      dur: look.dur,
      c: [color],
      add: look.add,
      sz: look.sz,
      r: at.r,
      y: look.p === 'fall' ? [y0 - (look.up ?? 6), y1] : [y0, y1],
      z0: fx.anchor === 'back' ? -3 : 0,
      v: 0.4,
      w: 1,
      rot: look.rot,
      spin: look.spin,
      fi: 0.1,
      fo: 0.5,
      gl: look.add ? 2 : 0,
      ga: 0.3,
      // плащ и крылья на бегу — лёгкий шлейф (как core/WearFx)
      wl: fx.moving ? 0.35 : 0,
    });
  }
  return out;
}
