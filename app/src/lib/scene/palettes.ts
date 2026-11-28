// Палитры живой сцены по сборкам и генерация пиксельного рельефа (из Patina OS).
import type { Effect } from '../bridge/types';

export interface Palette {
  sky: string;
  sun: string;
  sunX: number;
  sunY: number;
  sunR: number;
  far: string;
  hill: string;
  fog: string;
  mote: string;
  land: { g: string; g2: string; d: string; d2: string; s: string; s2: string; o: string };
  seed: number;
  islands?: boolean;
}

const L = {
  grass: { g: '#6e9a4a', g2: '#5e883e', d: '#7a5034', d2: '#6a462e', s: '#4e4a58', s2: '#423e4c', o: '#ffd36b' },
  dark: { g: '#3a4a3a', g2: '#334233', d: '#2a2420', d2: '#231e1a', s: '#1c1a20', s2: '#17151a', o: '#ff8a4c' },
  frost: { g: '#c8d8e8', g2: '#b4c6d8', d: '#5a6878', d2: '#4e5c6c', s: '#3a4452', s2: '#323b48', o: '#9cd3ff' },
  violet: { g: '#5e6aa0', g2: '#525e92', d: '#2e2a4a', d2: '#28243f', s: '#1e1b33', s2: '#19162b', o: '#e8c8ff' },
  tech: { g: '#7a8a6a', g2: '#6c7c5e', d: '#5e5b57', d2: '#55524e', s: '#4a4c50', s2: '#414347', o: '#6bf0cf' },
};

const P = (o: Omit<Palette, 'land' | 'seed'> & { land?: Palette['land']; seed: number }): Palette => ({ land: L.grass, ...o });

export const PALETTES: Record<string, Palette> = {
  immortal: P({ sky: 'linear-gradient(180deg,#120308 0%,#380912 40%,#87201f 72%,#ff6a3d 100%)', sun: '#ff8a4c', sunX: 72, sunY: 50, sunR: 90, far: '#3e0b12', hill: '#2a070c', fog: 'rgba(255,110,60,.22)', mote: '#ffb45e', land: L.dark, seed: 11 }),
  aeronautics: P({ sky: 'linear-gradient(180deg,#0d3a86 0%,#2b74cf 40%,#79bdf0 74%,#dcf0ff 100%)', sun: '#fffbe6', sunX: 74, sunY: 18, sunR: 80, far: '#5a86b8', hill: '#43709f', fog: 'rgba(255,255,255,.35)', mote: '#ffffff', land: L.tech, seed: 5, islands: true }),
  tlou: P({ sky: 'linear-gradient(180deg,#0e1216 0%,#25303a 45%,#5a6670 78%,#a8b0b4 100%)', sun: '#e8ecee', sunX: 66, sunY: 30, sunR: 70, far: '#2a333c', hill: '#1d242b', fog: 'rgba(200,210,220,.22)', mote: '#e8eef2', land: L.frost, seed: 3 }),
  'celestia-2': P({ sky: 'linear-gradient(180deg,#0a0618 0%,#2a1450 40%,#7a3a8c 72%,#f0a060 100%)', sun: '#ffd9a0', sunX: 70, sunY: 40, sunR: 70, far: '#2a1640', hill: '#1c0e30', fog: 'rgba(220,170,255,.2)', mote: '#f5d7ff', land: L.violet, seed: 9 }),
  avaloria: P({ sky: 'linear-gradient(180deg,#1e2a55 0%,#5b4a8c 34%,#d9776a 66%,#ffc07a 100%)', sun: '#ffe2a0', sunX: 72, sunY: 34, sunR: 96, far: '#46386a', hill: '#33284d', fog: 'rgba(255,196,176,.28)', mote: '#fff0b0', seed: 7 }),
  edenium: P({ sky: 'linear-gradient(180deg,#04121a 0%,#0b2f3a 40%,#167068 72%,#6be0c4 100%)', sun: '#c8fff0', sunX: 78, sunY: 26, sunR: 0, far: '#0d2a32', hill: '#081e24', fog: 'rgba(107,224,196,.2)', mote: '#b8fff0', land: L.tech, seed: 13 }),
  endforia: P({ sky: 'linear-gradient(180deg,#05040c 0%,#140f2a 50%,#2d1f4e 100%)', sun: '#e2c8ff', sunX: 76, sunY: 22, sunR: 50, far: '#1a1430', hill: '#120e22', fog: 'rgba(183,156,255,.18)', mote: '#e2c8ff', land: L.violet, seed: 17 }),
};

const BY_EFFECT: Record<Effect, Palette> = {
  embers: PALETTES.immortal,
  sparks: P({ sky: 'linear-gradient(180deg,#06161b 0%,#0e3538 40%,#1d6660 72%,#e89a62 100%)', sun: '#ffb27a', sunX: 76, sunY: 46, sunR: 72, far: '#0f2e30', hill: '#0a2224', fog: 'rgba(150,230,210,.18)', mote: '#ffc48a', land: L.tech, seed: 7 }),
  snow: PALETTES.tlou,
  leaves: PALETTES.avaloria,
  bubbles: P({ sky: 'linear-gradient(180deg,#041a2e 0%,#0b3c5e 45%,#1f78a0 80%,#7cd8f0 100%)', sun: '#dff8ff', sunX: 70, sunY: 24, sunR: 60, far: '#0c304c', hill: '#08243a', fog: 'rgba(156,211,255,.22)', mote: '#b8f2ff', seed: 21 }),
  stars: PALETTES['celestia-2'],
  aurora: PALETTES.edenium,
  none: P({ sky: 'linear-gradient(180deg,#05070f 0%,#0e1428 50%,#1e2a4a 100%)', sun: '#dde6ff', sunX: 76, sunY: 18, sunR: 0, far: '#10172e', hill: '#0b1022', fog: 'rgba(150,170,230,.14)', mote: '#c9d6ff', land: { g: '#3a4a6a', g2: '#33425f', d: '#232c42', d2: '#1e263a', s: '#1a2033', s2: '#161b2c', o: '#9cc3ff' }, seed: 2 }),
};

/** Строковый хэш (FNV-1a) — детерминированно для одинакового названия на любом ПК. */
export function strHash(s: string): number {
  let h = 2166136261;
  for (let i = 0; i < s.length; i++) h = Math.imul(h ^ s.charCodeAt(i), 16777619);
  return h >>> 0;
}

const GEN_BASES: Palette[] = [BY_EFFECT.embers, BY_EFFECT.sparks, BY_EFFECT.snow, BY_EFFECT.leaves, BY_EFFECT.bubbles, BY_EFFECT.stars, BY_EFFECT.aurora];
const LOADER_BASE: Record<string, number[]> = {
  Forge: [0, 1, 3], // тёплые: угли, искры, листья
  NeoForge: [1, 6, 0],
  Fabric: [4, 3, 6], // светлые: пузыри, листья, сияние
  Quilt: [5, 6, 4],
  Vanilla: [3, 2, 4],
};

/**
 * Палитра для обложки своей сборки без картинки: семейство цветов по загрузчику, вариант — по хэшу названия,
 * рельеф — по хэшу названия и числу модов. Одинаковые данные — одинаковая обложка.
 */
export function paletteForCustom(name: string, loader: string, modCount: number | null): Palette {
  const h = strHash(`${name}|${loader}`);
  const fam = LOADER_BASE[loader] ?? LOADER_BASE.Vanilla;
  const base = GEN_BASES[fam[h % fam.length]];
  return { ...base, seed: (h % 997) + (modCount ?? 0) * 0.013, islands: (h >> 7) % 5 === 0, sunX: 18 + ((h >> 3) % 64), sunY: 18 + ((h >> 9) % 30), sunR: base.sunR || 40 + ((h >> 11) % 40) };
}

export function paletteFor(id: string | null | undefined, effect: Effect = 'none'): Palette {
  return (id && PALETTES[id]) || BY_EFFECT[effect] || BY_EFFECT.none;
}

/* ---------- Генерация рельефа ---------- */
export function hash(a: number, b: number, s: number): number {
  let h = (Math.imul(a, 374761393) + Math.imul(b, 668265263) + Math.imul(s, 2246822519)) | 0;
  h = Math.imul(h ^ (h >>> 13), 1274126177);
  return (h ^ (h >>> 16)) >>> 0;
}

export function ridge(seed: number, W: number, H: number, step: number, amp: number, base: number, k: number): string {
  let d = 'M0 ' + H;
  for (let x = 0; x <= W; x += step) {
    const n = Math.sin(x * 0.004 * k + seed) * 0.55 + Math.sin(x * 0.011 * k + seed * 2.1) * 0.3 + Math.sin(x * 0.027 + seed * 0.7) * 0.15;
    d += ' V' + Math.round(base - ((n + 1) / 2) * amp) + ' H' + (x + step);
  }
  return d + ' V' + H + ' Z';
}

export interface Land {
  vb: string;
  paths: { d: string; fill: string; glow: boolean }[];
}

const landCache = new Map<string, Land>();
export function land(p: Palette, cols = 100, cell = 16, maxC = 14): Land {
  const key = `${p.seed}:${p.islands ? 1 : 0}:${cols}:${p.land.g}`;
  const hit = landCache.get(key);
  if (hit) return hit;
  const s = p.seed;
  const H = maxC * cell;
  const W = cols * cell;
  const sc = 96 / cols;
  const G: Record<keyof Palette['land'], string> = { g: '', g2: '', d: '', d2: '', s: '', s2: '', o: '' };
  for (let x = 0; x < cols; x++) {
    const n = Math.sin(x * 0.13 * sc + s) * 0.5 + Math.sin(x * 0.31 * sc + s * 2.3) * 0.3 + Math.sin(x * 0.7 * sc + s * 0.7) * 0.2;
    let h = Math.round(((n + 1) / 2) * (maxC - 5)) + 4;
    let gap = 0;
    if (p.islands) {
      const m = Math.sin(x * 0.21 * sc + s * 1.7) + Math.sin(x * 0.09 * sc + s);
      if (m < 0.15) h = 0;
      else {
        gap = 2 + (hash(x, 1, s) % 3);
        h = Math.max(2, Math.min(h - 3, Math.round(m * 3) + 1));
      }
    }
    const bottom = H - gap * cell;
    const top = bottom - h * cell;
    for (let y = 0; y < h; y++) {
      const r = hash(x, y, s) % 100;
      const k: keyof Palette['land'] = y === 0 ? (r < 50 ? 'g' : 'g2') : y <= 2 ? (r < 60 ? 'd' : 'd2') : r < 5 ? 'o' : r < 55 ? 's' : 's2';
      G[k] += `M${x * cell} ${top + y * cell}h${cell}v${cell}h-${cell}z`;
    }
  }
  const res: Land = {
    vb: `0 0 ${W} ${H}`,
    paths: (Object.keys(G) as (keyof Palette['land'])[]).filter((k) => G[k]).map((k) => ({ d: G[k], fill: p.land[k], glow: k === 'o' })),
  };
  landCache.set(key, res);
  return res;
}
