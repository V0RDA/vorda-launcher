// Слои сцены: дальние хребты-силуэты, земля из текстурных блоков, деревья, растения и постройки.
// Всё рисуется один раз в «текселях» (логических пикселях) на холст слоя; кадр потом только переносит слои
// с целым масштабом без сглаживания — пиксели остаются чёткими на любом экране.
import { blockTex } from './blocks';
import { fbm1, hash, mix, rgb, rgba, shade, noise1 } from './util';
import type { LayerSpec, RidgeSpec, TerrainSpec, CitySpec, CaveSpec, IslandsSpec, Deco, Build } from './scenes';

export type Anim =
  | { k: 'flame'; x: number; y: number; w: number; soul?: boolean }
  | { k: 'fall'; x: number; y: number; w: number; h: number; mat: 'water' | 'lava' }
  | { k: 'surface'; x: number; y: number; w: number; mat: 'water' | 'lava' }
  | { k: 'portal'; x: number; y: number; w: number; h: number }
  | { k: 'crystal'; x: number; y: number }
  | { k: 'beam'; x: number; y: number; len: number; color: string }
  | { k: 'glint'; x: number; y: number; color: string }
  | { k: 'emit'; x: number; y: number; type: 'smoke' | 'ember' | 'soul' | 'spark'; rate: number };

export interface Layer {
  c: HTMLCanvasElement;
  /** Размытая карта свечения (половина разрешения слоя) или null */
  glow: HTMLCanvasElement | null;
  depth: number;
  margin: number;
  anims: Anim[];
  /** Где у слоя «земля» (минимальная высота поверхности, тексели от верха) — для дымки у подножия */
  foot: number;
  /** Первая непустая строка слоя (выше — прозрачно, не переносим) */
  top: number;
  /** Рамка свечения в пикселях карты свечения [x, y, w, h] */
  glowBox: [number, number, number, number] | null;
  fogBase: string;
  haze: number;
}

export interface Built {
  w: number;
  h: number;
  ctx: CanvasRenderingContext2D;
  g: CanvasRenderingContext2D;
  glowUsed: boolean;
  anims: Anim[];
}

export function makeCanvas(w: number, h: number): HTMLCanvasElement {
  const c = document.createElement('canvas');
  c.width = Math.max(1, Math.ceil(w));
  c.height = Math.max(1, Math.ceil(h));
  return c;
}

/** Закрасить прямоугольник текселей (и в свечение, если glow). */
function px(b: Built, x: number, y: number, w: number, h: number, color: string, glow = false) {
  b.ctx.fillStyle = color;
  b.ctx.fillRect(x, y, w, h);
  if (glow) {
    b.g.fillStyle = color;
    b.g.fillRect(x, y, w, h);
    b.glowUsed = true;
  }
}

/** Поставить блок материала (левый верхний угол x, y; размер bs). */
function block(b: Built, mat: string, x: number, y: number, bs: number, v = 0) {
  const t = blockTex(mat, bs, v);
  b.ctx.drawImage(t.img, x, y);
  if (t.glow) {
    b.g.drawImage(t.glow, x, y);
    b.glowUsed = true;
  }
}

/* ===================================== хребты-силуэты ===================================== */

function buildRidge(b: Built, s: RidgeSpec, fog: string) {
  const { w, h } = b;
  const bs = s.block;
  const cols = Math.ceil(w / bs) + 1;
  const tops: number[] = [];
  for (let i = 0; i < cols; i++) {
    const n = fbm1(i * s.freq + s.seed * 13.7, s.seed, 5);
    let hh = s.base + s.amp * (n * 2 - 1);
    if (s.jag) hh += s.jag * (hash(i, 3, s.seed) - 0.5);
    if (s.peaks) for (const p of s.peaks) hh += p.h * Math.max(0, 1 - Math.abs(i * bs - p.x * w) / (p.w * w));
    tops.push(Math.round((h - hh * h) / bs) * bs);
  }
  const img = b.ctx.createImageData(w, h);
  const d32 = new Uint32Array(img.data.buffer);
  const base = rgb(s.color);
  const topC = rgb(s.top ?? s.color);
  const fogC = rgb(fog);
  const capC = s.cap ? rgb(s.cap) : null;
  const minTop = Math.min(...tops);
  for (let i = 0; i < cols; i++) {
    const t = tops[i];
    const x0 = i * bs;
    const prev = tops[i - 1] ?? t;
    const next = tops[i + 1] ?? t;
    for (let x = x0; x < Math.min(w, x0 + bs); x++)
      for (let y = Math.max(0, t); y < h; y++) {
        const depthBelow = (y - t) / bs;
        // цвет: от верхнего тона к основному вниз, к низу — в дымку
        const k = Math.min(1, (y - minTop) / Math.max(1, h - minTop));
        let r = topC[0] + (base[0] - topC[0]) * Math.min(1, depthBelow / 4);
        let g = topC[1] + (base[1] - topC[1]) * Math.min(1, depthBelow / 4);
        let bl = topC[2] + (base[2] - topC[2]) * Math.min(1, depthBelow / 4);
        if (capC && depthBelow < (s.capDepth ?? 1.5) && t < h * (1 - (s.capMin ?? 0.3))) {
          const edge = depthBelow > (s.capDepth ?? 1.5) - 1 && hash(x, y >> 1, s.seed + 5) < 0.5;
          if (!edge) {
            r = capC[0];
            g = capC[1];
            bl = capC[2];
          }
        }
        const fz = k * (s.fogFoot ?? 0.55);
        r += (fogC[0] - r) * fz;
        g += (fogC[1] - g) * fz;
        bl += (fogC[2] - bl) * fz;
        // свет сверху и с солнечной стороны: верхняя кромка ступени светлее, теневая грань темнее
        let lit = 1;
        if (y === t) lit = 1.12;
        else if (x === x0 && prev > t && y < prev) lit = s.sunLeft === false ? 0.86 : 1.08;
        else if (x === x0 + bs - 1 && next > t && y < next) lit = s.sunLeft === false ? 1.08 : 0.86;
        const dn = hash(x, y, s.seed);
        if (dn < 0.07) lit *= 0.94;
        else if (dn > 0.95) lit *= 1.05;
        d32[y * w + x] = (255 << 24) | (Math.min(255, bl * lit) << 16) | (Math.min(255, g * lit) << 8) | Math.min(255, r * lit);
      }
  }
  b.ctx.putImageData(img, 0, 0);
  // деревья-силуэты на гребне
  if (s.trees) {
    const tc = s.trees.color;
    for (let i = 1; i < cols - 1; i++) {
      if (hash(i, 7, s.seed) > s.trees.dens) continue;
      const t = tops[i];
      if (t >= h - 2) continue;
      const cx = i * bs + Math.floor(hash(i, 8, s.seed) * bs);
      const u = Math.max(1, Math.round(bs / 4));
      const ht = (4 + Math.floor(hash(i, 9, s.seed) * 4)) * u;
      if (s.trees.kind === 'spruce') {
        for (let r = 0; r < ht; r += u) {
          const ww = Math.max(u, Math.round(((r + u) / ht) * 4) * u);
          const sn = s.trees.snow && r % (2 * u) === 0;
          px(b, cx - Math.floor(ww / 2), t - ht + r, ww, u, sn ? s.trees.snow! : tc);
        }
      } else if (s.trees.kind === 'round') {
        const rw = 3 * u;
        px(b, cx - Math.floor(rw / 2), t - ht, rw, ht - u * 2, tc);
        px(b, cx - Math.floor(rw / 2) - u, t - ht + u, rw + 2 * u, ht - u * 4 > 0 ? ht - u * 4 : u, tc);
        px(b, cx, t - 2 * u, u, 2 * u, shade(tc, 0.8));
      } else if (s.trees.kind === 'mush') {
        px(b, cx, t - ht + u, u, ht - u, shade(tc, 1.2));
        px(b, cx - 2 * u, t - ht, 5 * u, u * 2, tc);
      } else if (s.trees.kind === 'bamboo') {
        px(b, cx, t - ht * 2, u, ht * 2, tc);
      }
    }
  }
  if (s.builds) for (const bd of s.builds) buildStructure(b, bd, bs, (x) => tops[Math.max(0, Math.min(cols - 1, Math.floor(x / bs)))]);
}

/* ===================================== земля из блоков ===================================== */

function surfaceRows(s: TerrainSpec, cols: number, rows: number): number[] {
  const out: number[] = [];
  for (let i = 0; i < cols; i++) {
    const n = fbm1(i * s.freq + s.seed * 7.3, s.seed + 1, 4);
    let hh = s.base + s.amp * (n * 2 - 1);
    if (s.flat) for (const f of s.flat) {
      const fx = i / cols;
      if (fx >= f[0] && fx <= f[1]) hh = s.base + (hh - s.base) * 0.15 + (f[2] ?? 0);
    }
    if (s.peaks) for (const p of s.peaks) hh += p.h * Math.max(0, 1 - Math.abs(i / cols - p.x) / p.w);
    out.push(Math.max(1, Math.min(rows - 1, Math.round(hh * rows))));
  }
  return out;
}

function buildTerrain(b: Built, s: TerrainSpec) {
  const bs = s.block;
  const cols = Math.ceil(b.w / bs) + 1;
  const rows = Math.ceil(b.h / bs);
  const yOff = b.h - rows * bs; // нижний ряд прижат к низу холста
  const hts = surfaceRows(s, cols, rows);
  const topY = (i: number) => yOff + (rows - hts[Math.max(0, Math.min(cols - 1, i))]) * bs;
  // озёра: колонны ниже уровня заливаются жидкостью
  const lakeRows = s.lake ? Math.round(s.lake.level * rows) : 0;
  for (let i = 0; i < cols; i++) {
    const r0 = rows - hts[i];
    for (let r = r0; r < rows; r++) {
      const d = r - r0;
      let mat = d === 0 ? s.top : d <= (s.subDepth ?? 3) ? s.sub : s.deep;
      if (d === 0 && s.lake && hts[i] < lakeRows) mat = s.lake.bed ?? s.sub;
      if (d > (s.subDepth ?? 3) && s.ores && hash(i, r, s.seed + 9) < 0.05) mat = s.ores[Math.floor(hash(i, r, s.seed + 10) * s.ores.length)];
      if (d === 0 && s.topAlt && hash(i, 1, s.seed + 11) < s.topAlt.p) mat = s.topAlt.mat;
      block(b, mat, i * bs, yOff + r * bs, bs, Math.floor(hash(i, r, s.seed) * 4));
    }
    if (s.lake && hts[i] < lakeRows) {
      for (let r = rows - lakeRows; r < r0; r++) block(b, s.lake.mat, i * bs, yOff + r * bs, bs, (i + r) & 3);
    }
  }
  // глубже под поверхностью темнее (разрез земли читается как земля, а не как стена)
  const ctx = b.ctx;
  ctx.save();
  ctx.globalCompositeOperation = 'source-atop';
  for (let i = 0; i < cols; i++) {
    const t = topY(i);
    const g = ctx.createLinearGradient(0, t + bs * 0.6, 0, t + bs * (s.darkDepth ?? 5));
    g.addColorStop(0, 'rgba(0,0,0,0)');
    g.addColorStop(1, `rgba(0,0,0,${s.dark ?? 0.55})`);
    ctx.fillStyle = g;
    ctx.fillRect(i * bs, t, bs, b.h - t);
    // тень на грани ступени: соседняя колонна ниже — правая/левая кромка темнее
    const nt = topY(i + 1);
    if (nt > t) {
      ctx.fillStyle = 'rgba(0,0,0,0.22)';
      ctx.fillRect(i * bs + bs - Math.max(1, bs / 8), t, Math.max(1, bs / 8), nt - t);
    }
    const pt = topY(i - 1);
    if (pt > t) {
      ctx.fillStyle = 'rgba(255,255,255,0.08)';
      ctx.fillRect(i * bs, t, Math.max(1, bs / 8), pt - t);
    }
  }
  ctx.restore();
  // поверхность жидкости — блики в кадре
  if (s.lake) {
    let run = -1;
    for (let i = 0; i <= cols; i++) {
      const wet = i < cols && hts[i] < lakeRows;
      if (wet && run < 0) run = i;
      if (!wet && run >= 0) {
        const mat = s.lake.mat === 'lava' ? 'lava' : 'water';
        if (s.lake.mat !== 'ice') b.anims.push({ k: 'surface', x: run * bs, y: yOff + (rows - lakeRows) * bs, w: (i - run) * bs, mat });
        // кувшинки на воде
        if (s.lake.lily)
          for (let k = run; k < i; k++) if (hash(k, 5, s.seed) < s.lake.lily) lily(b, k * bs + Math.floor(hash(k, 6, s.seed) * bs * 0.5), yOff + (rows - lakeRows) * bs, bs);
        run = -1;
      }
    }
  }
  // декор и постройки
  const taken = new Uint8Array(cols);
  if (s.builds)
    for (const bd of s.builds) {
      const i0 = Math.floor((bd.x * b.w) / bs);
      const wcols = bd.w ?? 7;
      for (let k = i0 - 1; k <= i0 + wcols + 1; k++) if (k >= 0 && k < cols) taken[k] = 1;
      // выровнять землю под постройкой по самой высокой колонне
      let top = Infinity;
      for (let k = i0; k < i0 + wcols; k++) top = Math.min(top, topY(k));
      for (let k = i0; k < i0 + wcols; k++) {
        const t = topY(k);
        for (let y = top; y < t; y += bs) block(b, s.sub, k * bs, y, bs, k & 3);
      }
      buildStructure(b, { ...bd, x: (i0 * bs) / b.w }, bs, () => top);
    }
  const dry = s.decoAbove ? Math.round(s.decoAbove * rows) : 0;
  if (s.deco) decorate(b, s.deco, s, cols, bs, topY, taken, (i) => (!!s.lake && hts[i] < lakeRows) || hts[i] < dry);
  if (s.falls) for (const f of s.falls) {
    const x = Math.floor((f.x * b.w) / bs) * bs;
    const y0 = f.from === 'top' ? 0 : topY(Math.floor(x / bs)) - (f.h ?? 0) * b.h;
    b.anims.push({ k: 'fall', x, y: y0, w: (f.w ?? 1) * bs, h: (f.to ?? topY(Math.floor(x / bs))) - y0, mat: f.mat });
  }
}

/* ===================================== растения и деревья ===================================== */

function decorate(b: Built, deco: Deco[], s: TerrainSpec, cols: number, bs: number, topY: (i: number) => number, taken: Uint8Array, wet: (i: number) => boolean) {
  const k = bs / 16;
  // сначала деревья (с отступом друг от друга), потом мелочь
  let lastTree = -99;
  for (let i = 1; i < cols - 1; i++) {
    if (taken[i] || wet(i)) continue;
    for (const d of deco) {
      if (!isTree(d.kind)) continue;
      if (i - lastTree < (d.gap ?? 4)) continue;
      if (d.zone && (i / cols < d.zone[0] || i / cols > d.zone[1])) continue;
      if (hash(i, 31, s.seed + d.kind.length) < d.dens) {
        tree(b, d.kind, i * bs, topY(i), bs, s.seed + i);
        lastTree = i;
        break;
      }
    }
  }
  for (let i = 0; i < cols; i++) {
    if (wet(i)) continue;
    for (const d of deco) {
      if (isTree(d.kind)) continue;
      if (d.zone && (i / cols < d.zone[0] || i / cols > d.zone[1])) continue;
      const per = d.per ?? 1;
      for (let j = 0; j < per; j++) {
        if (hash(i, 41 + j, s.seed + d.kind.length * 3) >= d.dens) continue;
        const x = i * bs + Math.floor(hash(i, 43 + j, s.seed) * (bs - 4 * k));
        plant(b, d.kind, x, topY(i), k, s.seed + i * 7 + j);
      }
    }
  }
}

const TREES = new Set(['oak', 'birch', 'spruce', 'spruce_snow', 'dark_oak', 'jungle', 'cherry', 'mush_red', 'mush_brown', 'crimson', 'warped', 'chorus', 'bamboo', 'cactus', 'mangrove', 'azalea']);
const isTree = (k: string) => TREES.has(k);

function canopy(b: Built, mat: string, cx: number, cy: number, rw: number, rh: number, bs: number, seed: number, round = true) {
  // эллипс из блоков, углы — случайно; верх кроны светлее, низ — в собственной тени
  for (let r = -rh; r <= rh; r++)
    for (let c = -rw; c <= rw; c++) {
      const e = (c * c) / ((rw + 0.5) * (rw + 0.5)) + (r * r) / ((rh + 0.5) * (rh + 0.5));
      if (e > 1) continue;
      if (round && e > 0.62 && hash(c, r, seed) < 0.45) continue;
      const x = cx + c * bs;
      const y = cy + r * bs;
      block(b, mat, x, y, bs, (c + r + seed) & 3);
      const k = rh ? (r + rh) / (2 * rh) : 0.5;
      b.ctx.save();
      b.ctx.globalCompositeOperation = 'source-atop';
      b.ctx.fillStyle = k < 0.3 ? 'rgba(255,250,210,' + (0.14 - k * 0.3).toFixed(3) + ')' : 'rgba(0,12,0,' + ((k - 0.3) * 0.34).toFixed(3) + ')';
      b.ctx.fillRect(x, y, bs, bs);
      if (c < 0 && k < 0.7) {
        b.ctx.fillStyle = 'rgba(255,250,210,0.05)';
        b.ctx.fillRect(x, y, bs, bs);
      }
      b.ctx.restore();
    }
}

function tree(b: Built, kind: string, x: number, ground: number, bs: number, seed: number) {
  const R = (k: number) => hash(seed, k, 77);
  const col = (mat: string, h: number, xx = x) => {
    for (let r = 1; r <= h; r++) block(b, mat, xx, ground - r * bs, bs, r & 3);
  };
  switch (kind) {
    case 'oak':
    case 'birch':
    case 'azalea': {
      const h = 4 + Math.floor(R(1) * 3);
      col(kind === 'birch' ? 'log_birch' : 'log_oak', h);
      const leaf = kind === 'birch' ? 'leaves_birch' : kind === 'azalea' ? 'leaves_azalea' : 'leaves_oak';
      const top = ground - h * bs;
      // округлая крона 5×5 поверх верхушки ствола
      canopy(b, leaf, x, top - bs, 2, 2, bs, seed);
      break;
    }
    case 'spruce':
    case 'spruce_snow': {
      const h = 7 + Math.floor(R(1) * 5);
      col('log_spruce', h);
      const leaf = kind === 'spruce_snow' ? 'leaves_spruce_snow' : 'leaves_spruce';
      const top = ground - h * bs;
      const widths = [0, 1, 1, 2, 1, 2, 3, 2, 3];
      const n = Math.min(widths.length, h);
      for (let r = 0; r < n; r++) {
        const half = widths[r];
        for (let c = -half; c <= half; c++) block(b, leaf, x + c * bs, top + (r - 1) * bs, bs, (r + c) & 3);
      }
      break;
    }
    case 'dark_oak': {
      const h = 6 + Math.floor(R(1) * 3);
      col('log_dark', h);
      col('log_dark', h, x + bs);
      canopy(b, 'leaves_oak', x, ground - h * bs - bs, 4, 2, bs, seed);
      break;
    }
    case 'mangrove': {
      const h = 6 + Math.floor(R(1) * 3);
      // корни-ходули
      for (let k = -1; k <= 1; k += 2) for (let r = 1; r <= 2; r++) block(b, 'log_mangrove', x + k * bs * (r === 1 ? 1 : 1), ground - r * bs, bs, r);
      col('log_mangrove', h);
      canopy(b, 'leaves_mangrove', x, ground - h * bs - bs, 3, 2, bs, seed);
      vines(b, x - 3 * bs, ground - h * bs, 7, bs, seed, 'vine_leaves');
      break;
    }
    case 'jungle': {
      const h = 10 + Math.floor(R(1) * 6);
      col('log_jungle', h);
      col('log_jungle', h, x + bs);
      canopy(b, 'leaves_jungle', x, ground - h * bs - bs, 5, 2, bs, seed);
      canopy(b, 'leaves_jungle', x - 2 * bs, ground - Math.floor(h * 0.6) * bs, 2, 1, bs, seed + 3);
      vines(b, x - 5 * bs, ground - h * bs + bs, 12, bs, seed, 'vine_leaves');
      break;
    }
    case 'cherry': {
      const h = 5 + Math.floor(R(1) * 2);
      const lean = R(2) < 0.5 ? -1 : 1;
      for (let r = 1; r <= h; r++) block(b, 'log_cherry', x + (r > h - 2 ? lean * bs : 0), ground - r * bs, bs, r & 3);
      const cx = x + lean * bs;
      const top = ground - h * bs - bs;
      canopy(b, 'leaves_cherry', cx, top, 4, 1, bs, seed);
      canopy(b, 'leaves_cherry', cx, top - bs, 2, 1, bs, seed + 1);
      // свисающие ветви
      for (let c = -4; c <= 4; c++) if (R(30 + c) < 0.35) block(b, 'leaves_cherry', cx + c * bs, top + 2 * bs, bs, c & 3);
      break;
    }
    case 'mush_red': {
      const h = 5 + Math.floor(R(1) * 3);
      col('stem_mush', h);
      const top = ground - h * bs - bs;
      for (let c = -2; c <= 2; c++) block(b, 'mush_red', x + c * bs, top - bs, bs, c & 3);
      for (let c = -3; c <= 3; c++) block(b, 'mush_red', x + c * bs, top, bs, c & 3);
      for (let c = -3; c <= 3; c += 6) block(b, 'mush_red', x + c * bs, top + bs, bs, 1);
      for (let c = -2; c <= 2; c++) if (c !== 0) block(b, 'mush_under', x + c * bs, top + bs, bs, c & 3);
      break;
    }
    case 'mush_brown': {
      const h = 5 + Math.floor(R(1) * 3);
      col('stem_mush', h);
      for (let c = -4; c <= 4; c++) block(b, 'mush_brown', x + c * bs, ground - (h + 1) * bs, bs, c & 3);
      break;
    }
    case 'crimson':
    case 'warped': {
      const h = 6 + Math.floor(R(1) * 5);
      col(kind === 'crimson' ? 'stem_crimson' : 'stem_warped', h);
      const wart = kind === 'crimson' ? 'nether_wart' : 'warped_wart';
      const top = ground - h * bs;
      canopy(b, wart, x, top - bs, 3, 1, bs, seed, false);
      for (let c = -3; c <= 3; c++) if (R(50 + c) < 0.3) block(b, 'shroomlight', x + c * bs, top - bs + (R(60 + c) < 0.5 ? 0 : bs), bs, 0);
      for (let c = -3; c <= 3; c += 6) block(b, wart, x + c * bs, top + bs, bs, 2);
      if (kind === 'crimson') vines(b, x - 3 * bs, top + bs, 7, bs, seed, 'nether_wart', 0.35, 4);
      break;
    }
    case 'chorus': {
      // ветвистый ствол фиолетовых блоков
      let cx = x;
      let y = ground;
      const h = 5 + Math.floor(R(1) * 4);
      for (let r = 0; r < h; r++) {
        y -= bs;
        block(b, 'chorus', cx, y, bs, r & 3);
        if (r > 1 && R(70 + r) < 0.35) {
          const dir = R(80 + r) < 0.5 ? -1 : 1;
          block(b, 'chorus', cx + dir * bs, y, bs, 1);
          block(b, 'chorus', cx + dir * bs, y - bs, bs, 2);
          block(b, 'chorus_flower', cx + dir * bs, y - 2 * bs, bs, 0);
        }
      }
      block(b, 'chorus_flower', cx, y - bs, bs, 0);
      break;
    }
    case 'bamboo': {
      const h = 9 + Math.floor(R(1) * 8);
      const u = Math.max(1, Math.round(bs / 5));
      for (let y = ground - h * bs; y < ground; y++) {
        const seg = (ground - y) % (bs * 2) === 0;
        px(b, x + bs / 2 - u, y, u * 2, 1, seg ? '#4f7a22' : (ground - y) % 3 ? '#6f9e32' : '#80b03c');
      }
      for (let r = 0; r < 4; r++) {
        const ly = ground - h * bs + r * bs * 2 + Math.floor(R(90 + r) * bs);
        const dir = r % 2 ? 1 : -1;
        for (let k = 0; k < bs * 0.6; k++) px(b, x + bs / 2 + dir * (u + k), ly - Math.floor(k / 3), 1, 2, k % 2 ? '#3f7a28' : '#4f8f30');
      }
      break;
    }
    case 'cactus': {
      const h = 2 + Math.floor(R(1) * 2);
      col('cactus', h);
      break;
    }
  }
}

function vines(b: Built, x0: number, y0: number, span: number, bs: number, seed: number, mat: string, p = 0.45, maxLen = 5) {
  for (let c = 0; c < span; c++) {
    if (hash(c, 3, seed) > p) continue;
    const len = 1 + Math.floor(hash(c, 4, seed) * maxLen);
    for (let r = 0; r < len; r++) block(b, mat, x0 + c * bs, y0 + r * bs, bs, (c + r) & 3);
  }
}

function lily(b: Built, x: number, y: number, bs: number) {
  const k = bs / 16;
  const w = Math.max(3, Math.round(10 * k));
  px(b, x, y - Math.max(1, Math.round(k)), w, Math.max(1, Math.round(k)), '#2f7a20');
  px(b, x + 1, y - Math.max(1, Math.round(k)), Math.max(1, Math.round(2 * k)), Math.max(1, Math.round(k)), '#4a9a30');
}

/** Мелкие растения и огоньки: x — левый край, ground — верх блока под ними, k — масштаб (bs/16). */
function plant(b: Built, kind: string, x: number, ground: number, k: number, seed: number) {
  const R = (n: number) => hash(seed, n, 91);
  const u = Math.max(1, Math.round(k));
  const P = (dx: number, dy: number, c: string, glow = false, w = 1, h = 1) => px(b, x + dx * u, ground - (dy + h) * u, w * u, h * u, c, glow);
  const [kindBase, arg] = kind.split(':');
  switch (kindBase) {
    case 'grass':
    case 'roots': {
      const greens = kindBase === 'roots' ? (arg === 'warped' ? ['#147a74', '#1a9088', '#22a89e'] : ['#7a1414', '#961c1c', '#b02424']) : arg === 'dry' ? ['#8a9a42', '#9aaa4c', '#a8b858'] : arg === 'snow' ? ['#6a8a5a', '#7a9a68'] : ['#4f8f30', '#5ea03a', '#6db045', '#7cc050'];
      const n = 3 + Math.floor(R(1) * 4);
      for (let i = 0; i < n; i++) {
        const bx = Math.floor(R(2 + i) * 12);
        const hh = 3 + Math.floor(R(10 + i) * 8);
        const lean = R(20 + i) < 0.3 ? 1 : R(20 + i) > 0.7 ? -1 : 0;
        for (let j = 0; j < hh; j++) P(bx + (j > hh * 0.6 ? lean : 0), j, greens[Math.min(greens.length - 1, Math.floor((j / hh) * greens.length))]);
      }
      break;
    }
    case 'flower': {
      const C: Record<string, [string, string]> = { red: ['#c8282a', '#e8484a'], yellow: ['#e8c818', '#fff060'], blue: ['#3a5ad8', '#6a8af0'], white: ['#e8e8e8', '#ffffff'], pink: ['#e070b0', '#f8a0d0'], orange: ['#e07018', '#ff9a40'], purple: ['#9a4ad0', '#c080f0'] };
      const [c1, c2] = C[arg] ?? C.red;
      const sh = 4 + Math.floor(R(1) * 4);
      for (let j = 0; j < sh; j++) P(5, j, '#3f7a28');
      if (R(2) < 0.6) P(6, 2, '#4f8f30');
      if (R(3) < 0.6) P(4, 1, '#4f8f30');
      P(4, sh, c1, false, 3, 2);
      P(5, sh + 2, c1);
      P(5, sh - 1, c1);
      P(5, sh + 1, c2);
      if (arg === 'white') P(5, sh + 1, '#f0d020');
      break;
    }
    case 'tulip': {
      const sh = 5;
      for (let j = 0; j < sh; j++) P(5, j, '#3f7a28');
      P(4, 2, '#4f8f30');
      P(4, sh, arg === 'red' ? '#d0302a' : '#f08ab8', false, 3, 3);
      P(5, sh + 3, arg === 'red' ? '#e8483a' : '#ffb0d0');
      break;
    }
    case 'fern':
      for (let j = 0; j < 7; j++) {
        P(5, j, '#3f7a28');
        if (j % 2 === 1) (P(4 - Math.floor(j / 3), j, '#4f8f30'), P(6 + Math.floor(j / 3), j, '#4f8f30'));
      }
      break;
    case 'bush':
      P(2, 0, '#2f6b1f', false, 9, 4);
      P(3, 4, '#3a7d27', false, 7, 2);
      if (arg === 'berry') for (let i = 0; i < 4; i++) P(3 + Math.floor(R(i) * 7), 1 + Math.floor(R(i + 9) * 4), '#c8202a');
      break;
    case 'deadbush':
      for (let j = 0; j < 6; j++) P(5 + (j > 2 ? (j % 2 ? 1 : -1) * Math.floor(j / 2) : 0), j, '#7a5a30');
      P(3, 4, '#6a4a28');
      P(8, 5, '#6a4a28');
      break;
    case 'mushroom':
      P(5, 0, '#d8d0c0', false, 1, 2);
      P(4, 2, arg === 'brown' ? '#977251' : '#c02a28', false, 3, 2);
      if (arg !== 'brown') P(5, 3, '#f0e8e0');
      break;
    case 'torch':
      P(5, 0, '#6b5130', false, 1, 6);
      P(5, 6, '#ffe08a', true, 1, 1);
      b.anims.push({ k: 'flame', x: x + 5 * u + u / 2, y: ground - 7 * u, w: 2 * u });
      break;
    case 'lantern':
    case 'soul_lantern': {
      const soul = kindBase === 'soul_lantern';
      P(4, 0, '#2a2a30', false, 4, 1);
      P(4, 1, soul ? '#5ae0f0' : '#ffb050', true, 4, 3);
      P(4, 4, '#2a2a30', false, 4, 1);
      P(5, 5, '#2a2a30', false, 2, 1);
      b.anims.push({ k: 'glint', x: x + 6 * u, y: ground - 3 * u, color: soul ? '#5ae0f0' : '#ffb050' });
      break;
    }
    case 'campfire':
      P(1, 0, '#4a341b', false, 12, 2);
      P(3, 2, '#5a4325', false, 8, 1);
      P(0, 0, '#3a2914', false, 2, 1);
      P(12, 0, '#3a2914', false, 2, 1);
      P(4, 1, '#ff8a2a', true, 6, 1);
      b.anims.push({ k: 'flame', x: x + 7 * u, y: ground - 2 * u, w: 7 * u });
      b.anims.push({ k: 'emit', x: x + 7 * u, y: ground - 8 * u, type: 'ember', rate: 3 });
      b.anims.push({ k: 'emit', x: x + 7 * u, y: ground - 12 * u, type: 'smoke', rate: 1.2 });
      break;
    case 'pumpkin':
      P(1, 0, '#c86a10', false, 10, 8);
      P(2, 8, '#4a6a20', false, 1, 1);
      P(5, 8, '#5a4325', false, 2, 2);
      for (const cx of [3, 6, 9]) P(cx, 0, '#b05a0c', false, 1, 8);
      if (arg === 'lit') {
        P(3, 4, '#ffd040', true, 2, 2);
        P(7, 4, '#ffd040', true, 2, 2);
        P(3, 1, '#ffb030', true, 6, 2);
        b.anims.push({ k: 'glint', x: x + 6 * u, y: ground - 4 * u, color: '#ffa030' });
      }
      break;
    case 'amethyst': {
      const n = 3 + Math.floor(R(1) * 3);
      for (let i = 0; i < n; i++) {
        const cx = 2 + Math.floor(R(2 + i) * 9);
        const hh = 3 + Math.floor(R(8 + i) * 7);
        for (let j = 0; j < hh; j++) P(cx, j, j === hh - 1 ? '#f0e0ff' : j > hh / 2 ? '#b892f0' : '#8a64cc', j === hh - 1);
        if (hh > 4) P(cx + 1, 0, '#6a4ca8', false, 1, Math.floor(hh / 2));
      }
      b.anims.push({ k: 'glint', x: x + 7 * u, y: ground - 4 * u, color: '#c8a8ff' });
      break;
    }
    case 'coral': {
      const C: Record<string, string[]> = { pink: ['#d8649a', '#f088b6'], yellow: ['#e0c93a', '#f5e060'], blue: ['#3a56d8', '#6a8af0'], red: ['#c02a32', '#e04a4a'], purple: ['#9a3ad0', '#c070f0'] };
      const [a, c2] = C[arg] ?? C.pink;
      const n = 3 + Math.floor(R(1) * 3);
      for (let i = 0; i < n; i++) {
        let cx = 3 + Math.floor(R(2 + i) * 6);
        const hh = 4 + Math.floor(R(8 + i) * 8);
        for (let j = 0; j < hh; j++) {
          if (j > 2 && R(30 + i * 9 + j) < 0.3) cx += R(50 + j) < 0.5 ? -1 : 1;
          P(cx, j, j === hh - 1 ? c2 : a);
        }
      }
      break;
    }
    case 'seagrass':
    case 'kelp': {
      const tall = kindBase === 'kelp';
      const n = tall ? 1 : 3;
      for (let i = 0; i < n; i++) {
        const cx = 3 + Math.floor(R(2 + i) * 8);
        const hh = tall ? 20 + Math.floor(R(5) * 30) : 5 + Math.floor(R(8 + i) * 6);
        for (let j = 0; j < hh; j++) {
          const sw = Math.round(Math.sin(j * 0.35 + seed) * (tall ? 1.5 : 0.7));
          P(cx + sw, j, tall ? (j % 4 === 0 ? '#5a8a2a' : '#4a7a22') : j % 2 ? '#3a8a3a' : '#4a9a48');
          if (tall && j % 4 === 2) P(cx + sw + 1, j, '#6a9a32');
        }
      }
      break;
    }
    case 'endrod':
      P(5, 0, '#e8e0f0', false, 2, 1);
      P(5.5, 1, '#ffffff', true, 1, 10);
      b.anims.push({ k: 'glint', x: x + 6 * u, y: ground - 8 * u, color: '#f0e8ff' });
      break;
    case 'sensor':
      P(2, 0, '#0d2530', false, 8, 4);
      P(3, 4, '#1fb8c4', true, 1, 3);
      P(8, 4, '#1fb8c4', true, 1, 3);
      P(5, 4, '#29d6e0', true, 2, 1);
      b.anims.push({ k: 'glint', x: x + 6 * u, y: ground - 5 * u, color: '#29d6e0' });
      break;
    case 'wheat': {
      for (let i = 0; i < 4; i++) {
        const cx = 1 + i * 3;
        const hh = 7 + Math.floor(R(i) * 3);
        for (let j = 0; j < hh; j++) P(cx, j, j > hh - 4 ? (j % 2 ? '#d4b042' : '#c8a43a') : '#7a8a2a');
      }
      break;
    }
    case 'cane':
      for (let j = 0; j < 30; j++) P(5 + (j % 7 === 3 ? 1 : 0), j, j % 6 === 0 ? '#6a9a4a' : '#8ac25a');
      break;
    case 'snowlayer':
      P(0, 0, '#f4fbff', false, 16, 2);
      break;
  }
}

/* ===================================== постройки ===================================== */

function buildStructure(b: Built, s: Build, bs: number, groundAt: (x: number) => number) {
  const x0 = Math.floor((s.x * b.w) / bs) * bs;
  const g = groundAt(x0 + bs);
  const B = (mat: string, cx: number, cy: number, v = 0) => block(b, mat, x0 + cx * bs, g - (cy + 1) * bs, bs, v);
  const W = s.w ?? 7;
  switch (s.kind) {
    case 'house': {
      const H = s.h ?? 4;
      for (let c = 0; c < W; c++) B('cobble', c, 0, c);
      for (let r = 1; r <= H; r++)
        for (let c = 0; c < W; c++) {
          const corner = c === 0 || c === W - 1;
          const win = !corner && r === 2 && c !== Math.floor(W / 2) && (c === 1 || c === W - 2 || c % 2 === 1);
          const door = c === Math.floor(W / 2) && r <= 2;
          B(corner ? 'log_oak' : door ? 'planks_dark' : win ? (s.lit === false ? 'glass' : 'window_warm') : 'planks_oak', c, r, r + c);
        }
      // крыша лесенкой под 45°, с выносом на блок по краям
      for (let r = 0; -1 + r <= W - r; r++) for (let c = -1 + r; c <= W - r; c++) B(s.roof ?? 'planks_spruce', c, H + 1 + r, (c + r) & 3);
      // труба и дым
      for (let r = H + 2; r <= H + 5; r++) B('cobble', W - 2, r, r);
      b.anims.push({ k: 'emit', x: x0 + (W - 2) * bs + bs / 2, y: g - (H + 6) * bs, type: 'smoke', rate: 0.9 });
      // фонарь у двери
      plant(b, 'lantern', x0 + (Math.floor(W / 2) + 1) * bs, g - bs, bs / 16, 5);
      break;
    }
    case 'castle': {
      const H = s.h ?? 9;
      const towers = [0, Math.floor(W / 2) - 1, W - 3];
      for (let c = 0; c < W; c++) {
        const inTower = towers.some((t) => c >= t && c < t + 3);
        const hh = inTower ? H + (c >= towers[1] && c < towers[1] + 3 ? 3 : 0) : H - 3;
        for (let r = 0; r < hh; r++) {
          const winRow = r > 2 && r % 3 === 1 && inTower && (c - (towers.find((t) => c >= t && c < t + 3) ?? 0)) === 1;
          const gate = c >= Math.floor(W / 2) - 1 && c <= Math.floor(W / 2) && r < 2 && !inTower;
          if (gate) {
            B('planks_dark', c, r, r);
            continue;
          }
          B(winRow ? 'window_warm' : r === 0 ? 'cobble' : 'stone_bricks', c, r, r + c);
        }
        // зубцы
        if (c % 2 === 0) B('stone_bricks', c, hh, c);
        if (inTower && c % 3 === 1) plant(b, 'torch', x0 + c * bs, g - (hh + 1) * bs, bs / 16, c);
      }
      break;
    }
    case 'tent': {
      for (let r = 0; r < 4; r++)
        for (let c = r; c < 7 - r; c++) B(c % 2 ? 'wool_red' : 'wool_white', c, r, r + c);
      B('planks_dark', 3, 0);
      // костёр рядом с палаткой
      plant(b, 'campfire', x0 + 8 * bs, g, bs / 16, 3);
      break;
    }
    case 'lighthouse': {
      const H = s.h ?? 12;
      for (let r = 0; r < H; r++) for (let c = 0; c < 3; c++) B(Math.floor(r / 2) % 2 ? 'red_concrete' : 'quartz', c, r, r + c);
      for (let c = -1; c < 4; c++) B('planks_dark', c, H, c & 3);
      for (let c = 0; c < 3; c++) B(c === 1 ? 'sea_lantern' : 'glass', c, H + 1, c);
      for (let c = -1; c < 4; c++) B('red_concrete', c, H + 2, c & 3);
      B('red_concrete', 1, H + 3);
      b.anims.push({ k: 'beam', x: x0 + 1.5 * bs, y: g - (H + 1.5) * bs, len: b.w * 0.5, color: '#fff2c8' });
      break;
    }
    case 'pyramid': {
      const H = Math.ceil(W / 2);
      for (let r = 0; r < H; r++) for (let c = r; c < W - r; c++) B(r === H - 1 || (c + r) % 5 === 0 ? 'sandstone' : 'sand', c, r, r + c);
      B('planks_dark', Math.floor(W / 2), 0);
      break;
    }
    case 'igloo': {
      const rows = [5, 5, 3];
      for (let r = 0; r < rows.length; r++) {
        const half = Math.floor(rows[r] / 2);
        for (let c = -half; c <= half; c++) B('snow', 3 + c, r, r + c);
      }
      B('window_warm', 3, 0);
      B('window_warm', 3, 1);
      break;
    }
    case 'hut': {
      // хижина на сваях над болотом
      for (const c of [0, W - 1]) for (let r = 0; r < 3; r++) B('log_spruce', c, r, r);
      for (let c = 0; c < W; c++) B('planks_spruce', c, 3, c);
      for (let r = 4; r < 7; r++) for (let c = 0; c < W; c++) B(c === 0 || c === W - 1 ? 'log_spruce' : r === 5 && (c === 2 || c === W - 3) ? 'window_warm' : 'planks_spruce', c, r, r + c);
      for (let r = 0; r < 3; r++) for (let c = -1 + r; c <= W - r; c++) B('planks_dark', c, 7 + r, c & 3);
      break;
    }
    case 'portal': {
      for (let r = 0; r < 5; r++) for (let c = 0; c < 4; c++) if (r === 0 || r === 4 || c === 0 || c === 3) B(hash(c, r, 9) < 0.25 ? 'crying_obsidian' : 'obsidian', c, r, r + c);
      b.anims.push({ k: 'portal', x: x0 + bs, y: g - 4 * bs, w: 2 * bs, h: 3 * bs });
      break;
    }
    case 'bridge': {
      // мост крепости Незера: настил, опоры-арки
      const H = s.h ?? 6;
      for (let c = 0; c < W; c++) {
        B('nether_bricks', c, H, c);
        if (c % 2 === 0) B('nether_bricks', c, H + 1, c);
        if (c % 6 === 0) for (let r = 0; r < H; r++) B('nether_bricks', c, r, r);
        if (c % 6 === 1 || c % 6 === 5) B('nether_bricks', c, H - 1, c);
      }
      for (let c = 0; c < W; c += 9) {
        for (let r = H + 1; r < H + 5; r++) for (let k = 0; k < 3; k++) B(r === H + 3 && k === 1 ? 'magma' : 'nether_bricks', c + k, r, r + k);
      }
      break;
    }
    case 'pillars': {
      // обсидиановые колонны Края с кристаллами наверху
      const n = s.n ?? 5;
      for (let i = 0; i < n; i++) {
        const cx = Math.floor((i * W) / n) + Math.floor(hash(i, 1, 3) * 2);
        const hh = 8 + Math.floor(hash(i, 2, 3) * 10);
        for (let r = 0; r < hh; r++) for (let c = 0; c < 3; c++) B('obsidian', cx + c, r, r + c + i);
        b.anims.push({ k: 'crystal', x: x0 + (cx + 1.5) * bs, y: g - (hh + 1.6) * bs });
      }
      break;
    }
    case 'endcity': {
      const tiers = [[7, 4], [5, 4], [5, 3], [3, 5]];
      let base = 0;
      for (const [tw, th] of tiers) {
        const off = Math.floor((7 - tw) / 2);
        for (let r = 0; r < th; r++) for (let c = 0; c < tw; c++) B('purpur', off + c, base + r, r + c);
        for (let c = 0; c < tw; c++) if (c % 2 === 0) B('purpur', off + c, base + th, c);
        plant(b, 'endrod', x0 + (off + tw - 1) * bs, g - (base + th + 1) * bs, bs / 16, base);
        base += th + 1;
      }
      break;
    }
    case 'ancient': {
      // древний город: арка из глубинного сланца, синие фонари душ
      const H = s.h ?? 10;
      for (let r = 0; r < H; r++) for (const c of [0, 1, W - 2, W - 1]) B('deepslate_bricks', c, r, r + c);
      for (let c = 0; c < W; c++) for (let r = H; r < H + 2; r++) B('deepslate_bricks', c, r, r + c);
      for (let c = 2; c < W - 2; c++) if (c % 2) B('deepslate_bricks', c, H - 1, c);
      for (const c of [2, W - 3]) plant(b, 'soul_lantern', x0 + c * bs, g - (H - 1) * bs, bs / 16, c);
      for (let c = 0; c < W; c++) if (hash(c, 5, 1) < 0.4) B('sculk', c, H + 2, c);
      break;
    }
    case 'temple': {
      const H = Math.ceil(W / 2);
      for (let r = 0; r < H; r++) for (let c = r; c < W - r; c++) B(hash(c, r, 7) < 0.4 ? 'mossy' : 'cobble', c, r, r + c);
      break;
    }
    case 'farm': {
      for (let c = 0; c < W; c++) {
        if (c % 4 === 2) continue;
        plant(b, 'wheat', x0 + c * bs, g, bs / 16, c * 3);
      }
      break;
    }
  }
}

/* ===================================== город и пещера ===================================== */

function buildCity(b: Built, s: CitySpec) {
  const bs = s.block;
  let x = -bs * 2;
  let i = 0;
  while (x < b.w) {
    const bw = (s.minW + Math.floor(hash(i, 1, s.seed) * (s.maxW - s.minW + 1))) * bs;
    const bh = Math.round((s.minH + hash(i, 2, s.seed) * (s.maxH - s.minH)) * b.h / bs) * bs;
    const y0 = b.h - bh;
    const body = ['concrete_black', 'concrete_gray', 'concrete_steel'][Math.floor(hash(i, 3, s.seed) * 3)];
    const wins = ['window_cyan', 'window_pink', 'window_white', 'window_warm'];
    const wcol = wins[Math.floor(hash(i, 4, s.seed) * wins.length)];
    for (let yy = y0; yy < b.h; yy += bs)
      for (let xx = x; xx < x + bw; xx += bs) {
        const edge = xx === x || xx >= x + bw - bs || yy === y0;
        const r = (yy - y0) / bs;
        const c = (xx - x) / bs;
        const isWin = !edge && r % 2 === 1 && c % 2 === 1;
        const on = hash(c + i * 31, r, s.seed) < s.lit;
        block(b, isWin ? (on ? wcol : 'window_off') : body, xx, yy, bs, (r + c) & 3);
      }
    // антенна, вывеска
    if (hash(i, 5, s.seed) < 0.4) {
      px(b, x + Math.floor(bw / 2), y0 - bs * 2, Math.max(1, bs / 8), bs * 2, '#2a2c34');
      px(b, x + Math.floor(bw / 2) - 1, y0 - bs * 2 - 1, Math.max(2, bs / 4), Math.max(2, bs / 4), '#ff3a5a', true);
      b.anims.push({ k: 'glint', x: x + Math.floor(bw / 2), y: y0 - bs * 2, color: '#ff3a5a' });
    }
    if (s.signs && hash(i, 6, s.seed) < 0.45 && bw >= bs * 3) {
      const sc = ['#ff4ad8', '#3af0ff', '#ffe04a', '#7a5aff'][Math.floor(hash(i, 7, s.seed) * 4)];
      const sy = y0 + bs * (2 + Math.floor(hash(i, 8, s.seed) * 4));
      const sw = bw - bs * 2;
      px(b, x + bs, sy, sw, Math.max(2, Math.round(bs / 3)), sc, true);
      px(b, x + bs, sy + Math.max(3, Math.round(bs / 2)), Math.round(sw * 0.6), Math.max(1, Math.round(bs / 6)), sc, true);
    }
    x += bw + Math.floor(hash(i, 9, s.seed) * 2) * bs;
    i++;
  }
}

function buildCave(b: Built, s: CaveSpec) {
  // свод пещеры сверху: неровный потолок со сталактитами
  const bs = s.block;
  const cols = Math.ceil(b.w / bs) + 1;
  for (let i = 0; i < cols; i++) {
    const n = fbm1(i * s.freq + s.seed, s.seed, 4);
    const rows = Math.max(1, Math.round(((s.base + s.amp * (n * 2 - 1)) * b.h) / bs));
    for (let r = 0; r < rows; r++) {
      const d = rows - 1 - r;
      const mat = d === 0 ? s.edge : d < 3 ? s.sub : s.deep;
      block(b, mat, i * bs, r * bs, bs, (i + r) & 3);
    }
    // сталактиты / свисающие кристаллы
    if (hash(i, 3, s.seed) < (s.drip ?? 0.25)) {
      const len = 2 + Math.floor(hash(i, 4, s.seed) * 6);
      const y = rows * bs;
      const u = Math.max(1, Math.round(bs / 8));
      for (let k = 0; k < len * u * 2; k++) {
        const ww = Math.max(u, Math.round((1 - k / (len * u * 2)) * bs * 0.5));
        px(b, i * bs + Math.floor((bs - ww) / 2), y + k, ww, 1, s.dripColor ?? '#7a6a5a', !!s.dripGlow && k > len * u * 1.5);
      }
    }
    if (s.lichen && hash(i, 5, s.seed) < s.lichen) {
      const y = rows * bs - bs / 2;
      px(b, i * bs + Math.floor(hash(i, 6, s.seed) * bs * 0.7), y, Math.max(2, bs / 4), Math.max(1, bs / 8), s.lichenColor ?? '#c8f0a0', true);
    }
  }
  // тень под сводом
  const ctx = b.ctx;
  ctx.save();
  ctx.globalCompositeOperation = 'source-atop';
  const gr = ctx.createLinearGradient(0, 0, 0, b.h * (s.base + s.amp));
  gr.addColorStop(0, 'rgba(0,0,0,0.6)');
  gr.addColorStop(1, 'rgba(0,0,0,0)');
  ctx.fillStyle = gr;
  ctx.fillRect(0, 0, b.w, b.h);
  ctx.restore();
}

function buildIslands(b: Built, s: IslandsSpec) {
  const bs = s.block;
  for (const [n, it] of s.items.entries()) {
    const top = Math.round((it.y * b.h) / bs) * bs;
    const x0 = Math.round((it.x * b.w - (it.w * bs) / 2) / bs) * bs;
    const mid = (it.w - 1) / 2;
    for (let c = 0; c < it.w; c++) {
      const t = Math.abs(c - mid) / (it.w / 2);
      const dy = c === 0 || c === it.w - 1 ? 1 : 0;
      const depth = Math.max(1, Math.round((1 - Math.pow(t, 1.5)) * it.w * 0.5 + (hash(c, n, s.seed) - 0.5) * 2.5));
      for (let r = 0; r < depth; r++) {
        const mat = r === 0 ? s.top : r < 3 ? s.sub : s.deep;
        block(b, mat, x0 + c * bs, top + (r + dy) * bs, bs, (c + r) & 3);
      }
      // снизу темнее — тень под островом
      b.ctx.fillStyle = 'rgba(0,0,0,0.28)';
      b.ctx.fillRect(x0 + c * bs, top + (dy + 1) * bs + Math.max(0, depth - 3) * bs, bs, Math.min(3, depth) * bs);
      if (!dy && hash(c, n + 7, s.seed) < 0.6) plant(b, hash(c, n + 9, s.seed) < 0.15 ? 'flower:' + ['red', 'yellow', 'white'][c % 3] : 'grass', x0 + c * bs, top, bs / 16, c + n * 31);
    }
    const nt = it.trees ?? 0;
    for (let k = 0; k < nt; k++) {
      const c = Math.round(((k + 1) * it.w) / (nt + 1)) + (hash(k, n, s.seed) < 0.5 ? -1 : 0);
      tree(b, it.tree ?? 'oak', x0 + c * bs, top, bs, s.seed + n * 13 + k);
    }
    if (it.fall) b.anims.push({ k: 'fall', x: x0 + (it.w - 1) * bs + bs, y: top + bs, w: Math.max(2, bs / 2), h: b.h - top, mat: 'water' });
  }
}

/* ===================================== сборка слоя ===================================== */

/**
 * Построить слой. view — размер кадра в текселях; margin — запас по краям для параллакса.
 */
export function buildLayer(spec: LayerSpec, view: { w: number; h: number }, fog: string, maxShift: number): Layer {
  const margin = Math.ceil(maxShift * spec.depth) + 4;
  const w = view.w + margin * 2;
  const h = view.h;
  const c = makeCanvas(w, h);
  const gc = makeCanvas(w, h);
  const b: Built = { w, h, ctx: c.getContext('2d')!, g: gc.getContext('2d')!, glowUsed: false, anims: [] };
  b.ctx.imageSmoothingEnabled = false;
  if (spec.k === 'ridge') buildRidge(b, spec, fog);
  else if (spec.k === 'terrain') buildTerrain(b, spec);
  else if (spec.k === 'city') buildCity(b, spec);
  else if (spec.k === 'cave') buildCave(b, spec);
  else if (spec.k === 'islands') buildIslands(b, spec);
  // дымка: дальние слои тонут в цвете тумана
  let foot = h;
  if (spec.k === 'terrain' || spec.k === 'ridge') foot = Math.round(h * (1 - spec.base - spec.amp));
  else if (spec.k === 'city') foot = Math.round(h * (1 - spec.maxH));
  else foot = -1;
  const haze = spec.haze ?? 0;
  if (haze > 0 && spec.k !== 'ridge') {
    b.ctx.save();
    b.ctx.globalCompositeOperation = 'source-atop';
    b.ctx.globalAlpha = haze;
    b.ctx.fillStyle = fog;
    b.ctx.fillRect(0, 0, w, h);
    b.ctx.restore();
  }
  // дальний план земли тонет в низовом тумане: срез земли под поверхностью не читается как обрыв
  if (spec.k === 'terrain' && spec.depth < 0.45) {
    const top = Math.round(h * (1 - spec.base - spec.amp));
    const bot = Math.round(h * (1 - Math.max(0, spec.base - spec.amp * 2)));
    b.ctx.save();
    b.ctx.globalCompositeOperation = 'source-atop';
    const g = b.ctx.createLinearGradient(0, top, 0, Math.max(top + 4, bot));
    g.addColorStop(0, rgba(fog, 0));
    g.addColorStop(1, rgba(fog, 0.8));
    b.ctx.fillStyle = g;
    b.ctx.fillRect(0, top, w, h - top);
    b.ctx.fillStyle = rgba(fog, 0.8);
    b.ctx.fillRect(0, Math.max(top + 4, bot), w, h);
    b.ctx.restore();
  }
  if (spec.tint) {
    b.ctx.save();
    b.ctx.globalCompositeOperation = 'source-atop';
    b.ctx.globalAlpha = spec.tint[1];
    b.ctx.fillStyle = spec.tint[0];
    b.ctx.fillRect(0, 0, w, h);
    b.ctx.restore();
  }
  // свечение: размытая копия светящихся клеток на половинном разрешении
  let glow: HTMLCanvasElement | null = null;
  if (b.glowUsed) {
    glow = makeCanvas(Math.ceil(w / 2), Math.ceil(h / 2));
    const g2 = glow.getContext('2d')!;
    g2.filter = `blur(${Math.max(2, Math.round(spec.glowBlur ?? 4))}px)`;
    g2.drawImage(gc, 0, 0, glow.width, glow.height);
    g2.filter = 'none';
    g2.globalAlpha = 0.6;
    g2.drawImage(gc, 0, 0, glow.width, glow.height);
  }
  gc.width = 0;
  // пустые строки сверху и пустые края свечения не переносим в каждом кадре
  const top = firstRow(c);
  let glowBox: Layer['glowBox'] = null;
  if (glow) {
    glowBox = alphaBox(glow);
    if (!glowBox) {
      glow.width = 0;
      glow = null;
    }
  }
  return { c, glow, depth: spec.depth, margin, anims: b.anims, foot, fogBase: fog, haze, top, glowBox };
}

function firstRow(c: HTMLCanvasElement): number {
  const d = c.getContext('2d')!.getImageData(0, 0, c.width, c.height).data;
  for (let y = 0; y < c.height; y++) for (let x = 0; x < c.width; x++) if (d[(y * c.width + x) * 4 + 3]) return y;
  return c.height;
}

function alphaBox(c: HTMLCanvasElement): [number, number, number, number] | null {
  const d = c.getContext('2d')!.getImageData(0, 0, c.width, c.height).data;
  let x0 = c.width;
  let y0 = c.height;
  let x1 = -1;
  let y1 = -1;
  for (let y = 0; y < c.height; y++)
    for (let x = 0; x < c.width; x++)
      if (d[(y * c.width + x) * 4 + 3] > 2) {
        if (x < x0) x0 = x;
        if (x > x1) x1 = x;
        if (y < y0) y0 = y;
        if (y > y1) y1 = y;
      }
  return x1 < 0 ? null : [x0, y0, x1 - x0 + 1, y1 - y0 + 1];
}

export { mix, noise1 };
