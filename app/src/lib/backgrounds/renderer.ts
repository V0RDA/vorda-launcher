// Рендерер живой сцены: один <canvas> в разрешении экрана (до 4K), пиксельные слои переносятся с целым масштабом
// без сглаживания, свет и туман — гладкие. Кадр не чаще 30 раз в секунду; стоит, когда окно скрыто или лаунчер спит.
import type { SceneSpec, PartType, CloudSpec } from './scenes';
import { buildLayer, makeCanvas, type Layer, type Anim } from './world';
import { blockTex } from './blocks';
import { hash, rgba, rng, mix, noise1 } from './util';

export type Quality = 'beauty' | 'balance' | 'low';

export interface RenderOptions {
  /** Живая сцена (иначе — один статичный кадр) */
  animate: boolean;
  quality: Quality;
  /** Параллакс от курсора */
  parallax?: boolean;
  /** Логическая высота кадра в текселях (для миниатюр — фиксированная) */
  texelsHigh?: number;
  /** Поднять землю и море на долю высоты (главная: внизу карточки, сцена должна читаться выше) */
  lift?: number;
}

interface Part {
  type: PartType | 'smoke' | 'soul';
  x: number;
  y: number;
  vx: number;
  vy: number;
  size: number;
  life: number;
  age: number;
  ph: number;
  color: string;
  depth: number;
  /** Из выброса (дым, искры): исчезает в конце жизни, а не возвращается */
  emitted?: boolean;
}

interface CloudBand {
  spec: CloudSpec;
  c: HTMLCanvasElement;
  w: number;
  y: number;
}

/** Максимальная ширина рендера по качеству (в пикселях устройства). */
const CAP: Record<Quality, number> = { beauty: 3840, balance: 2560, low: 1600 };
const FPS: Record<Quality, number> = { beauty: 30, balance: 30, low: 24 };
const PART_K: Record<Quality, number> = { beauty: 1, balance: 0.7, low: 0.4 };

export class SceneRenderer {
  readonly canvas: HTMLCanvasElement;
  private ctx: CanvasRenderingContext2D;
  private spec: SceneSpec;
  private opt: RenderOptions;
  /** Пикселей устройства на тексель */
  private s = 3;
  private W = 0;
  private H = 0;
  private vw = 0;
  private vh = 0;
  /** Холст рисуется меньше экрана и растягивается целым множителем (CSS pixelated) */
  pixelated = false;
  private layers: Layer[] = [];
  private sky: HTMLCanvasElement | null = null;
  private clouds: CloudBand[] = [];
  private aurora: HTMLCanvasElement | null = null;
  private shafts: HTMLCanvasElement | null = null;
  private seaTex: HTMLCanvasElement | null = null;
  private falls = new Map<Anim, HTMLCanvasElement>();
  private portalFrames: HTMLCanvasElement[] = [];
  private parts: Part[] = [];
  private stars: { x: number; y: number; b: number; ph: number }[] = [];
  private shoot: { x: number; y: number; vx: number; vy: number; age: number } | null = null;
  private nextShoot = 4;
  private raf = 0;
  private last = 0;
  private t = 12.5;
  private running = false;
  private mx = 0;
  private my = 0;
  private tx = 0;
  private ty = 0;
  private maxShift = 0;
  private rnd = rng(1);
  private emitAcc = new Map<Anim, number>();
  private glowSprites = new Map<string, HTMLCanvasElement>();
  /** Доп. делитель разрешения после авто-снижения (кадр не успевал) */
  private degrade = 0;
  private cssW = 0;
  private cssH = 0;
  private dpr = 1;
  private probe = { n: 0, ms: 0, t0: 0 };
  /** Вызывается после смены размера холста (компонент обновляет CSS pixelated) */
  onresize: (() => void) | null = null;
  /** Время отрисовки последних кадров, мс — для замера */
  stats = { frames: 0, drawMs: 0 };

  constructor(canvas: HTMLCanvasElement, spec: SceneSpec, opt: RenderOptions) {
    this.canvas = canvas;
    this.ctx = canvas.getContext('2d', { alpha: false })!;
    this.spec = spec;
    this.opt = opt;
  }

  /** Размер в CSS-пикселях и devicePixelRatio. Перестраивает слои. */
  resize(cssW: number, cssH: number, dpr = window.devicePixelRatio || 1) {
    this.cssW = cssW;
    this.cssH = cssH;
    this.dpr = dpr;
    const devW = Math.max(1, Math.round(cssW * dpr));
    const k = Math.max(1, Math.ceil(devW / CAP[this.opt.quality])) + this.degrade;
    const scale = dpr / k;
    this.pixelated = k > 1;
    const W = Math.max(1, Math.round(cssW * scale));
    const H = Math.max(1, Math.round(cssH * scale));
    if (W === this.W && H === this.H && this.layers.length) return;
    this.W = W;
    this.H = H;
    this.canvas.width = W;
    this.canvas.height = H;
    const th = this.opt.texelsHigh ?? 320;
    this.s = Math.max(1, Math.round(H / th));
    this.vw = Math.ceil(W / this.s);
    this.vh = Math.ceil(H / this.s);
    this.build();
    if (!this.running) this.draw();
    this.onresize?.();
  }

  /** Авто-качество: за ~3 с кадр не успевает (меньше 22 кадров/с или рисование дольше 14 мс) — рисуем вдвое крупнее пикселем. */
  private watch(now: number, ms: number) {
    const p = this.probe;
    if (!p.t0) p.t0 = now;
    p.n++;
    p.ms += ms;
    if (now - p.t0 < 3000) return;
    const fps = (p.n * 1000) / (now - p.t0);
    const avg = p.ms / p.n;
    this.probe = { n: 0, ms: 0, t0: 0 };
    if ((fps < 22 || avg > 14) && this.degrade < 2 && this.W > 640) {
      this.degrade++;
      this.W = 0;
      this.resize(this.cssW, this.cssH, this.dpr);
    }
  }

  setScene(spec: SceneSpec) {
    if (spec === this.spec) return;
    this.spec = spec;
    if (this.W) {
      this.build();
      if (!this.running) this.draw();
    }
  }

  setOptions(opt: Partial<RenderOptions>) {
    const q = opt.quality && opt.quality !== this.opt.quality;
    this.opt = { ...this.opt, ...opt };
    if (q && this.W) {
      const cssW = this.canvas.clientWidth || this.W;
      const cssH = this.canvas.clientHeight || this.H;
      this.W = 0;
      this.resize(cssW, cssH);
    }
    if (!this.opt.animate) {
      this.stop();
      this.draw();
    }
  }

  setPointer(mx: number, my: number) {
    this.tx = mx;
    this.ty = my;
    if (!this.running && this.opt.parallax && this.opt.animate) this.draw();
  }

  start() {
    if (this.running || !this.opt.animate) {
      if (!this.opt.animate) this.draw();
      return;
    }
    this.running = true;
    this.last = performance.now();
    this.probe = { n: 0, ms: 0, t0: 0 };
    const loop = (now: number) => {
      if (!this.running) return;
      this.raf = requestAnimationFrame(loop);
      const dt = now - this.last;
      if (dt < 1000 / FPS[this.opt.quality] - 3) return;
      this.last = now;
      this.step(Math.min(0.1, dt / 1000));
      const a = performance.now();
      this.draw();
      this.stats.frames++;
      const ms = performance.now() - a;
      this.stats.drawMs += ms;
      this.watch(now, ms);
    };
    this.raf = requestAnimationFrame(loop);
  }

  stop() {
    this.running = false;
    cancelAnimationFrame(this.raf);
    this.raf = 0;
  }

  dispose() {
    this.stop();
    this.free();
    this.canvas.width = 0;
    this.canvas.height = 0;
  }

  private free() {
    for (const l of this.layers) {
      l.c.width = 0;
      if (l.glow) l.glow.width = 0;
    }
    this.layers = [];
    for (const c of this.falls.values()) c.width = 0;
    this.falls.clear();
    for (const c of this.portalFrames) c.width = 0;
    this.portalFrames = [];
    for (const b of this.clouds) b.c.width = 0;
    this.clouds = [];
    for (const c of [this.sky, this.aurora, this.shafts, this.seaTex]) if (c) c.width = 0;
    for (const c of this.glowSprites.values()) c.width = 0;
    this.glowSprites.clear();
    this.sky = this.aurora = this.shafts = this.seaTex = null;
  }

  /* ================================= построение ================================= */

  private build() {
    this.free();
    const sp = this.spec;
    const { vw, vh, s } = this;
    this.rnd = rng(sp.id.length * 977 + 13);
    // параллакс: ближний слой сдвигается до ~2,2 % ширины
    this.maxShift = this.opt.parallax && this.opt.animate ? Math.ceil(vw * 0.022) : 0;
    this.layers = sp.layers.map((l) => buildLayer(l, { w: vw, h: vh }, sp.fog, this.maxShift));
    this.buildSky();
    this.clouds = (sp.clouds ?? []).map((c) => this.buildClouds(c));
    if (sp.aurora) this.buildAurora();
    if (sp.shafts || sp.sun?.rays) this.buildShafts();
    if (sp.sea?.lava) {
      const sh = Math.ceil(vh * sp.sea.top) + 2;
      this.seaTex = makeCanvas(vw + 32, sh);
      const c = this.seaTex.getContext('2d')!;
      for (let y = 0; y < sh; y += 16) for (let x = 0; x < vw + 32; x += 16) c.drawImage(blockTex('lava', 16, (x + y) & 3).img, x, y);
    }
    for (const l of this.layers)
      for (const a of l.anims) {
        if (a.k === 'fall') this.falls.set(a, this.buildFall(a));
        if (a.k === 'portal' && !this.portalFrames.length) this.buildPortal(a.w, a.h);
      }
    this.initParticles();
    void s;
  }

  private buildSky() {
    const { W, H, s } = this;
    const sp = this.spec;
    const c = makeCanvas(W, H);
    const x = c.getContext('2d')!;
    const hor = (sp.horizon ?? 0.7) * H;
    const g = x.createLinearGradient(0, 0, 0, hor);
    sp.sky.forEach((col, i) => g.addColorStop(i / Math.max(1, sp.sky.length - 1), col));
    x.fillStyle = g;
    x.fillRect(0, 0, W, H);
    // лёгкое зерно против полос в тёмных градиентах
    const n = makeCanvas(128, 128);
    const nx = n.getContext('2d')!;
    const id = nx.createImageData(128, 128);
    const r = rng(7);
    for (let i = 0; i < id.data.length; i += 4) {
      const v = r() * 255;
      id.data[i] = id.data[i + 1] = id.data[i + 2] = v;
      id.data[i + 3] = 10;
    }
    nx.putImageData(id, 0, 0);
    x.fillStyle = x.createPattern(n, 'repeat')!;
    x.globalCompositeOperation = 'overlay';
    x.fillRect(0, 0, W, H);
    x.globalCompositeOperation = 'source-over';
    n.width = 0;
    // звёзды
    this.stars = [];
    if (sp.stars) {
      const count = Math.round(((this.vw * this.vh) / 260) * sp.stars);
      for (let i = 0; i < count; i++) {
        const sx = Math.floor(this.rnd() * this.vw);
        const sy = Math.floor(Math.pow(this.rnd(), 1.4) * this.vh * 0.7);
        const b = this.rnd();
        const a = (b * 0.7 + 0.25) * (1 - sy / (this.vh * 0.75));
        x.fillStyle = `rgba(${b > 0.85 ? '255,240,220' : b > 0.7 ? '210,225,255' : '255,255,255'},${a.toFixed(2)})`;
        x.fillRect(sx * s, sy * s, s, s);
        if (b > 0.93) {
          x.fillStyle = `rgba(255,255,255,${(a * 0.4).toFixed(2)})`;
          x.fillRect((sx - 1) * s, sy * s, s, s);
          x.fillRect((sx + 1) * s, sy * s, s, s);
          x.fillRect(sx * s, (sy - 1) * s, s, s);
          x.fillRect(sx * s, (sy + 1) * s, s, s);
        }
        if (b > 0.6 && this.stars.length < 90) this.stars.push({ x: sx, y: sy, b, ph: this.rnd() * 6.28 });
      }
    }
    // солнце или луна: мягкое гало + чёткий квадрат
    const sun = sp.sun;
    if (sun) {
      const cx = sun.x * W;
      const cy = sun.y * H;
      const R = (sun.halo ?? 0.25) * Math.max(W, H);
      const gg = x.createRadialGradient(cx, cy, 0, cx, cy, R);
      gg.addColorStop(0, rgba(sun.glow, sun.moon ? 0.35 : 0.75));
      gg.addColorStop(0.25, rgba(sun.glow, sun.moon ? 0.12 : 0.3));
      gg.addColorStop(1, rgba(sun.glow, 0));
      x.fillStyle = gg;
      x.fillRect(0, 0, W, H);
      const sz = Math.round(sun.size * (this.opt.texelsHigh ? 1 : 1)) * s;
      const x0 = Math.round(cx / s - sun.size / 2) * s;
      const y0 = Math.round(cy / s - sun.size / 2) * s;
      if (sun.moon) {
        x.fillStyle = sun.color;
        x.fillRect(x0, y0, sz, sz);
        const r2 = rng(3);
        for (let i = 0; i < sun.size * 1.6; i++) {
          const mx = Math.floor(r2() * (sun.size - 2)) + 1;
          const my = Math.floor(r2() * (sun.size - 2)) + 1;
          x.fillStyle = rgba('#8090b0', 0.35 + r2() * 0.3);
          x.fillRect(x0 + mx * s, y0 + my * s, s * (1 + Math.floor(r2() * 2)), s);
        }
        // тень фазы
        x.fillStyle = 'rgba(10,16,40,0.55)';
        x.fillRect(x0, y0, Math.round(sun.size * 0.28) * s, sz);
      } else {
        x.fillStyle = mix(sun.color, sun.glow, 0.35);
        x.fillRect(x0 - 2 * s, y0 - 2 * s, sz + 4 * s, sz + 4 * s);
        x.fillStyle = sun.color;
        x.fillRect(x0, y0, sz, sz);
        x.fillStyle = 'rgba(255,255,255,0.65)';
        x.fillRect(x0 + 2 * s, y0 + 2 * s, sz - 4 * s, sz - 4 * s);
      }
    }
    this.sky = c;
  }

  private buildClouds(cs: CloudSpec): CloudBand {
    const { vw, vh } = this;
    const w = Math.max(vw + 64, Math.round(vw * 1.6));
    const bandH = Math.ceil(cs.h * vh) + cs.cell * 6;
    const c = makeCanvas(w, bandH);
    const x = c.getContext('2d')!;
    const r = rng(cs.seed * 101 + 7);
    const n = Math.round((cs.dens * w) / (cs.cell * 9));
    const cell = cs.cell;
    for (let i = 0; i < n; i++) {
      const cw = (5 + Math.floor(r() * 12)) * cell;
      const ch = (1 + Math.floor(r() * 2)) * cell;
      const cx = Math.floor((r() * w) / cell) * cell;
      const cy = Math.floor((r() * (bandH - ch * 3)) / cell) * cell + ch;
      const parts: [number, number, number, number][] = [[cx, cy, cw, ch]];
      if (r() < 0.8) {
        const tw = Math.max(2 * cell, Math.floor((cw * (0.3 + r() * 0.4)) / cell) * cell);
        parts.push([cx + Math.floor((r() * (cw - tw)) / cell) * cell, cy - cell, tw, cell]);
      }
      if (r() < 0.5) parts.push([cx - 2 * cell, cy + cell, Math.floor((cw * 0.5) / cell) * cell, ch]);
      for (const [px, py, pw, ph] of parts) {
        for (const ox of [0, -w]) {
          // нижний ряд клеток — в тени, верх — светлый
          x.fillStyle = cs.shade;
          x.fillRect(px + ox + (px + pw > w ? 0 : 0), py, pw, ph);
          x.fillStyle = cs.color;
          x.fillRect(px + ox, py, pw, Math.max(cell, ph - cell));
        }
      }
    }
    return { spec: cs, c, w, y: Math.round(cs.y * vh - bandH / 2) };
  }

  private buildAurora() {
    const a = this.spec.aurora!;
    const w = 512;
    const h = 160;
    const c = makeCanvas(w, h);
    const x = c.getContext('2d')!;
    for (let i = 0; i < w; i++) {
      const n = noise1(i * 0.06, 5) * 0.6 + noise1(i * 0.21, 9) * 0.4;
      const ray = 0.45 + 0.55 * n;
      const len = 0.45 + 0.55 * noise1(i * 0.04, 13);
      const g = x.createLinearGradient(0, h, 0, h * (1 - len));
      g.addColorStop(0, rgba(a.colors[0], 0));
      g.addColorStop(0.06, rgba(a.colors[0], 0.95 * ray));
      g.addColorStop(0.35, rgba(a.colors[0], 0.5 * ray));
      g.addColorStop(0.75, rgba(a.colors[1], 0.28 * ray));
      g.addColorStop(1, rgba(a.colors[1], 0));
      x.fillStyle = g;
      x.fillRect(i, 0, 1, h);
    }
    this.aurora = c;
  }

  private buildShafts() {
    const W = Math.ceil(this.W / 4);
    const H = Math.ceil(this.H / 4);
    const c = makeCanvas(W, H);
    const x = c.getContext('2d')!;
    const sp = this.spec;
    const col = sp.shafts?.color ?? sp.sun?.glow ?? '#ffffff';
    const r = rng(17);
    const fromSun = !sp.shafts && sp.sun;
    const ox = fromSun ? sp.sun!.x * W : W * 0.5;
    const oy = fromSun ? sp.sun!.y * H : -H * 0.2;
    x.globalCompositeOperation = 'lighter';
    for (let i = 0; i < 7; i++) {
      const ang = fromSun ? (i / 7) * Math.PI * 2 + r() * 0.6 : Math.PI * 0.5 + (r() - 0.5) * 0.9;
      const wid = fromSun ? 0.02 + r() * 0.03 : 0.04 + r() * 0.07;
      const len = Math.max(W, H) * (fromSun ? 0.45 : 1.4);
      x.save();
      x.translate(ox + (fromSun ? 0 : (r() - 0.5) * W * 1.2), oy);
      x.rotate(ang - Math.PI / 2);
      const g = x.createLinearGradient(0, 0, 0, len);
      g.addColorStop(0, rgba(col, 0.5));
      g.addColorStop(1, rgba(col, 0));
      x.fillStyle = g;
      x.beginPath();
      x.moveTo(-2, 0);
      x.lineTo(2, 0);
      x.lineTo(len * wid, len);
      x.lineTo(-len * wid, len);
      x.closePath();
      x.fill();
      x.restore();
    }
    // мягко размыть
    const c2 = makeCanvas(W, H);
    const x2 = c2.getContext('2d')!;
    x2.filter = 'blur(6px)';
    x2.drawImage(c, 0, 0);
    c.width = 0;
    this.shafts = c2;
  }

  private buildFall(a: Extract<Anim, { k: 'fall' }>): HTMLCanvasElement {
    const w = Math.max(1, Math.round(a.w));
    const h = Math.max(1, Math.round(a.h)) + 64;
    const c = makeCanvas(w, h);
    const x = c.getContext('2d')!;
    const tones = a.mat === 'lava' ? ['#d84a0c', '#f0701a', '#ffa030', '#ffd050'] : ['#3a6ee0', '#4a80ec', '#6a9af4', '#a8c8ff'];
    for (let yy = 0; yy < h; yy++)
      for (let xx = 0; xx < w; xx++) {
        const v = hash(xx, (yy % 64) >> 1, 3) * 0.6 + hash(xx >> 1, (yy % 64) >> 3, 4) * 0.4;
        x.fillStyle = tones[Math.min(3, Math.floor(v * 4))];
        x.fillRect(xx, yy, 1, 1);
      }
    return c;
  }

  private buildPortal(w: number, h: number) {
    for (let f = 0; f < 4; f++) {
      const c = makeCanvas(w, h);
      const x = c.getContext('2d')!;
      for (let yy = 0; yy < h; yy++)
        for (let xx = 0; xx < w; xx++) {
          const v = Math.sin((xx + yy * 0.7) * 0.5 + f * 1.57 + hash(xx >> 2, yy >> 2, 2) * 3) * 0.5 + 0.5;
          x.fillStyle = v > 0.8 ? '#d890ff' : v > 0.55 ? '#9a40f0' : v > 0.3 ? '#6a1ad0' : '#4a0aa0';
          x.fillRect(xx, yy, 1, 1);
        }
      this.portalFrames.push(c);
    }
  }

  /* ================================= частицы ================================= */

  private initParticles() {
    this.parts = [];
    const k = PART_K[this.opt.quality] * Math.min(1.4, Math.max(0.5, (this.vw * this.vh) / (600 * 330)));
    for (const p of this.spec.particles ?? []) {
      const n = Math.round(p.n * k);
      for (let i = 0; i < n; i++) this.parts.push(this.spawn(p.type, p.color, true));
    }
  }

  private spawn(type: Part["type"], color: string | undefined, anywhere: boolean, x?: number, y?: number): Part {
    const r = this.rnd;
    const { vw, vh } = this;
    const near = r();
    const p: Part = { type, x: x ?? r() * vw, y: y ?? (anywhere ? r() * vh : -4), vx: 0, vy: 0, size: 1, life: 1e9, age: 0, ph: r() * 6.28, color: color ?? '#ffffff', depth: 0.15 + near * 0.45 };
    if (x === undefined && y !== undefined) p.x = r() * vw;
    switch (type) {
      case 'snow':
        p.size = near > 0.75 ? 2 : 1;
        p.vy = 7 + near * 14;
        p.vx = -2 - r() * 3;
        p.color = near > 0.5 ? '#ffffff' : '#e4eef6';
        break;
      case 'petal':
      case 'leaf':
        p.size = near > 0.7 ? 2 : 1;
        p.vy = 6 + near * 8;
        p.vx = 6 + r() * 10;
        break;
      case 'butterfly':
        p.y = vh * (0.55 + r() * 0.3);
        p.vx = (r() < 0.5 ? -1 : 1) * (6 + r() * 6);
        p.color = ['#f0a030', '#f4f4f4', '#5a8af0', '#f0e050', '#e86ab0'][Math.floor(r() * 5)];
        p.depth = 0.35 + near * 0.2;
        break;
      case 'firefly':
        p.y = vh * (0.45 + r() * 0.45);
        p.color = color ?? '#e8ff80';
        break;
      case 'ember':
        p.y = anywhere ? r() * vh : vh + 2;
        p.vy = -(10 + r() * 18);
        p.life = 3 + r() * 4;
        p.age = anywhere ? r() * p.life : 0;
        p.color = '#ffb040';
        break;
      case 'ash':
        p.vy = 3 + r() * 5;
        p.vx = 2 + r() * 4;
        p.color = r() < 0.5 ? '#8a8080' : '#c8b8b0';
        break;
      case 'spore':
      case 'sculk':
      case 'soul':
        p.vy = -(2 + r() * 5);
        p.color = color ?? (type === 'spore' ? '#ffffff' : '#4af0f0');
        break;
      case 'portal':
        p.vx = (r() - 0.5) * 6;
        p.vy = -(1 + r() * 4);
        p.color = ['#b070ff', '#d8a0ff', '#7a3ae0', '#e8c8ff'][Math.floor(r() * 4)];
        break;
      case 'bubble':
        p.vy = -(8 + r() * 14);
        p.y = anywhere ? r() * vh : vh + 2;
        p.size = near > 0.6 ? 2 : 1;
        break;
      case 'fish':
        p.y = vh * (0.3 + r() * 0.45);
        p.vx = (r() < 0.5 ? -1 : 1) * (8 + r() * 12);
        p.color = ['#f08a30', '#f0d040', '#50a8f0', '#e85a8a', '#f4f4f4'][Math.floor(r() * 5)];
        p.depth = 0.2 + near * 0.3;
        break;
      case 'dust':
      case 'sparkle':
        p.vx = (r() - 0.5) * 2;
        p.vy = (r() - 0.6) * 2;
        p.color = color ?? '#ffffff';
        break;
      case 'rain':
        p.vy = 150 + r() * 70;
        p.vx = -18;
        p.color = near > 0.5 ? '#a8c8ff' : '#8090c8';
        break;
      case 'bird':
        p.y = vh * (0.12 + r() * 0.25);
        p.vx = (r() < 0.5 ? -1 : 1) * (10 + r() * 8);
        p.color = '#2a2a3a';
        p.depth = 0.08;
        break;
      case 'smoke':
        p.vy = -(5 + r() * 4);
        p.vx = 2 + r() * 3;
        p.life = 4 + r() * 3;
        p.color = '#b8b0b0';
        break;
    }
    return p;
  }

  private stepParticles(dt: number) {
    const { vw, vh } = this;
    const t = this.t;
    for (let i = 0; i < this.parts.length; i++) {
      const p = this.parts[i];
      p.age += dt;
      switch (p.type) {
        case 'snow':
        case 'ash':
          p.x += (p.vx + Math.sin(t * 0.8 + p.ph) * 3) * dt;
          p.y += p.vy * dt;
          break;
        case 'petal':
        case 'leaf':
          p.x += (p.vx + Math.sin(t * 1.3 + p.ph) * 6) * dt;
          p.y += (p.vy + Math.cos(t * 1.7 + p.ph) * 4) * dt;
          break;
        case 'butterfly':
        case 'fish':
          p.x += p.vx * dt;
          p.y += Math.sin(t * (p.type === 'fish' ? 0.8 : 2.2) + p.ph) * (p.type === 'fish' ? 3 : 10) * dt;
          if (p.x < -10 || p.x > vw + 10) {
            p.vx = -p.vx;
            p.x = Math.max(-9, Math.min(vw + 9, p.x));
          }
          break;
        case 'firefly':
          p.x += Math.sin(t * 0.4 + p.ph) * 4 * dt;
          p.y += Math.cos(t * 0.5 + p.ph * 1.3) * 3 * dt;
          break;
        case 'dust':
        case 'sparkle':
        case 'portal':
          p.x += (p.vx + Math.sin(t * 0.3 + p.ph) * 1.5) * dt;
          p.y += (p.vy + Math.cos(t * 0.35 + p.ph) * 1.2) * dt;
          break;
        case 'bird':
          p.x += p.vx * dt;
          p.y += Math.sin(t * 0.6 + p.ph) * 2 * dt;
          if (p.x < -20 || p.x > vw + 20) {
            p.x = p.vx > 0 ? -18 : vw + 18;
            p.y = vh * (0.12 + this.rnd() * 0.25);
          }
          break;
        default:
          p.x += (p.vx + Math.sin(t * 1.1 + p.ph) * 2) * dt;
          p.y += p.vy * dt;
      }
      // по кругу: вышла за край — заходит с другой стороны
      if (p.life < 1e8 && p.age > p.life) {
        if (p.emitted) {
          this.parts.splice(i--, 1);
          continue;
        }
        Object.assign(p, this.spawn(p.type, p.color, false, undefined, vh + 2));
        continue;
      }
      if (p.y > vh + 6 && p.vy > 0) {
        p.y = -4;
        p.x = this.rnd() * vw;
      } else if (p.y < -8 && p.vy < 0) {
        p.y = vh + 4;
        p.x = this.rnd() * vw;
      }
      if (p.x > vw + 8) p.x = -6;
      else if (p.x < -8) p.x = vw + 6;
    }
  }

  /* ================================= кадр ================================= */

  private step(dt: number) {
    this.t += dt;
    // курсор — плавно
    this.mx += (this.tx - this.mx) * Math.min(1, dt * 4);
    this.my += (this.ty - this.my) * Math.min(1, dt * 4);
    this.stepParticles(dt);
    // выбросы (дым из труб, искры костра)
    const limit = 260 * PART_K[this.opt.quality];
    for (const l of this.layers)
      for (const a of l.anims) {
        if (a.k !== 'emit') continue;
        const acc = (this.emitAcc.get(a) ?? 0) + dt * a.rate * PART_K[this.opt.quality];
        let n = Math.floor(acc);
        this.emitAcc.set(a, acc - n);
        while (n-- > 0 && this.parts.length < limit) {
          const p = this.spawn(a.type === 'spark' ? 'ember' : a.type, undefined, false, a.x - l.margin + (this.rnd() - 0.5) * 3, a.y);
          p.depth = l.depth;
          p.emitted = true;
          if (a.type === 'ember') {
            p.life = 1.2 + this.rnd() * 1.6;
            p.vy = -(14 + this.rnd() * 14);
          }
          if (a.type === 'smoke') p.age = 0;
          this.parts.push(p);
        }
      }
    if (this.spec.shooting) {
      this.nextShoot -= dt;
      if (!this.shoot && this.nextShoot < 0) {
        this.shoot = { x: this.vw * (0.3 + this.rnd() * 0.6), y: this.vh * (0.05 + this.rnd() * 0.2), vx: -(120 + this.rnd() * 60), vy: 40 + this.rnd() * 30, age: 0 };
        this.nextShoot = 7 + this.rnd() * 9;
      }
      if (this.shoot) {
        this.shoot.age += dt;
        this.shoot.x += this.shoot.vx * dt;
        this.shoot.y += this.shoot.vy * dt;
        if (this.shoot.age > 0.9) this.shoot = null;
      }
    }
  }

  private liftPx(): number {
    return Math.round(this.vh * (this.opt.lift ?? 0)) * this.s;
  }

  /** Сдвиг слоя по глубине (в пикселях устройства, целый). */
  private shift(depth: number): [number, number] {
    if (!this.maxShift) return [0, 0];
    const k = depth / 0.5;
    return [Math.round(-this.mx * this.maxShift * k) * this.s, Math.round(((this.my + 1) / 2) * this.maxShift * 0.35 * k) * this.s];
  }

  draw() {
    const { ctx, W, H, s, spec: sp } = this;
    if (!this.sky) return;
    const t = this.t;
    const animate = this.opt.animate;
    ctx.imageSmoothingEnabled = false;
    ctx.globalAlpha = 1;
    ctx.globalCompositeOperation = 'source-over';
    ctx.drawImage(this.sky, 0, 0);

    // мерцание звёзд и падающая звезда
    if (this.stars.length && animate) {
      for (const st of this.stars) {
        const a = Math.max(0, Math.sin(t * (0.7 + st.b) + st.ph)) * 0.6 * st.b;
        if (a < 0.05) continue;
        ctx.fillStyle = `rgba(255,255,255,${a.toFixed(2)})`;
        ctx.fillRect(st.x * s, st.y * s, s, s);
      }
    }
    if (this.shoot) {
      const sh = this.shoot;
      const a = Math.min(1, (0.9 - sh.age) * 2);
      for (let i = 0; i < 14; i++) {
        ctx.fillStyle = `rgba(255,255,255,${((a * (14 - i)) / 14).toFixed(2)})`;
        ctx.fillRect(Math.round(sh.x - (sh.vx * i) / 90) * s, Math.round(sh.y - (sh.vy * i) / 90) * s, s, s);
      }
    }

    // лучи солнца
    if (this.shafts && sp.sun?.rays) {
      ctx.save();
      ctx.globalCompositeOperation = 'lighter';
      ctx.globalAlpha = 0.16 + 0.06 * Math.sin(t * 0.4);
      ctx.imageSmoothingEnabled = true;
      ctx.drawImage(this.shafts, 0, 0, W, H);
      ctx.restore();
    }
    if (this.aurora) this.drawAurora(t, false);

    const nl = this.layers.length;
    for (let i = 0; i <= nl; i++) {
      for (const cb of this.clouds) if (cb.spec.at === i) this.drawClouds(cb, t, i < nl ? this.layers[i].depth : 0.6);
      if (sp.sea && sp.sea.at === i) this.drawSea(t, i);
      if (i === nl) break;
      const l = this.layers[i];
      const [dx, dy0] = this.shift(l.depth);
      const dy = dy0 - this.liftPx();
      ctx.imageSmoothingEnabled = false;
      if (l.top < l.c.height) ctx.drawImage(l.c, 0, l.top, l.c.width, l.c.height - l.top, -l.margin * s + dx, dy + l.top * s, l.c.width * s, (l.c.height - l.top) * s);
      // земля поднята: низ кадра достраивается нижним рядом блоков ближнего плана (блоки повторяются без шва)
      if (i === nl - 1 && this.liftPx() > 0) {
        const band = Math.min(16, l.c.height);
        for (let y = dy + l.c.height * s; y < H; y += band * s) ctx.drawImage(l.c, 0, l.c.height - band, l.c.width, band, -l.margin * s + dx, y, l.c.width * s, band * s);
      }
      this.drawAnims(l, t, dx, dy);
      if (l.glow && l.glowBox) {
        ctx.save();
        ctx.imageSmoothingEnabled = true;
        ctx.globalCompositeOperation = 'lighter';
        ctx.globalAlpha = 0.75 + (animate ? 0.12 * Math.sin(t * 1.3 + i) : 0);
        const [gx, gy, gw, gh] = l.glowBox;
        const kx = (l.c.width * s) / l.glow.width;
        const ky = (l.c.height * s) / l.glow.height;
        ctx.drawImage(l.glow, gx, gy, gw, gh, -l.margin * s + dx + gx * kx, dy + gy * ky, gw * kx, gh * ky);
        ctx.restore();
      }
      // туман между планами: полоса цвета дымки у подножия следующего слоя
      if (i < nl - 1 && this.layers[i + 1].foot > 0) {
        const next = this.layers[i + 1];
        const fy = Math.min(H, next.foot * s) - this.liftPx();
        const g = ctx.createLinearGradient(0, fy - 70 * s, 0, fy + 20 * s);
        g.addColorStop(0, rgba(sp.fog, 0));
        g.addColorStop(1, rgba(sp.fog, 0.32));
        ctx.fillStyle = g;
        ctx.fillRect(0, fy - 70 * s, W, 90 * s);
      }
    }

    this.drawParticles(t);

    if (this.shafts && sp.shafts) {
      ctx.save();
      ctx.globalCompositeOperation = 'lighter';
      ctx.globalAlpha = sp.shafts.alpha * (0.8 + 0.2 * Math.sin(t * 0.5));
      ctx.imageSmoothingEnabled = true;
      ctx.drawImage(this.shafts, 0, 0, W, H);
      ctx.restore();
    }
    if (sp.grade) {
      ctx.save();
      ctx.globalCompositeOperation = sp.grade.mode ?? 'source-over';
      ctx.globalAlpha = sp.grade.alpha;
      ctx.fillStyle = sp.grade.color;
      ctx.fillRect(0, 0, W, H);
      ctx.restore();
    }
  }

  private drawAurora(t: number, mirror: boolean, top = 0, height = 0) {
    const { ctx, W, H, s } = this;
    const a = this.spec.aurora!;
    const tex = this.aurora!;
    const slice = Math.max(1, (this.opt.quality === 'low' ? 4 : 2) * s);
    const n = Math.ceil(W / slice);
    const baseY = (a.y + a.h) * H;
    const hh = a.h * H;
    ctx.save();
    ctx.imageSmoothingEnabled = true;
    ctx.globalCompositeOperation = 'lighter';
    if (mirror) {
      ctx.beginPath();
      ctx.rect(0, top, W, height);
      ctx.clip();
      ctx.translate(0, top * 2);
      ctx.scale(1, -1);
    }
    for (let curtain = 0; curtain < 2; curtain++) {
      const amp = H * (curtain ? 0.05 : 0.08);
      const sh = curtain ? 1.7 : 0;
      for (let i = 0; i < n; i++) {
        const xx = i * slice;
        const u = i / n;
        const wave = Math.sin(u * 7 + t * 0.25 + sh) * amp + Math.sin(u * 17 - t * 0.4 + sh) * amp * 0.35;
        const env = Math.sin(Math.PI * Math.min(1, Math.max(0, (u - (curtain ? 0.15 : 0.0)) / 0.85)));
        const alpha = env * (curtain ? 0.45 : 0.75) * (0.75 + 0.25 * Math.sin(u * 23 + t * 0.9 + sh));
        if (alpha < 0.03) continue;
        ctx.globalAlpha = alpha * (mirror ? 0.4 : 1);
        const sx = Math.floor((u * 380 + t * 6 + curtain * 140) % 511);
        const dh = hh * (curtain ? 0.8 : 1);
        const y = baseY + wave - (curtain ? H * 0.08 : 0);
        ctx.drawImage(tex, sx, 0, 1, tex.height, xx, y - dh, slice, dh);
      }
    }
    ctx.restore();
  }

  private drawClouds(cb: CloudBand, t: number, depth: number) {
    const { ctx, s, W } = this;
    const [dx, dy] = this.shift(depth * 0.6);
    const off = (t * cb.spec.speed) % cb.w;
    const x0 = Math.round(-off * s) + dx;
    ctx.save();
    ctx.imageSmoothingEnabled = false;
    ctx.globalAlpha = cb.spec.alpha;
    for (let x = x0; x < W; x += cb.w * s) ctx.drawImage(cb.c, x, cb.y * s + dy, cb.w * s, cb.c.height * s);
    ctx.restore();
  }

  private drawSea(t: number, at: number) {
    const { ctx, W, H, s, vw, vh } = this;
    const sea = this.spec.sea!;
    const top = Math.round(vh * (1 - sea.top)) * s - this.liftPx();
    const h = H - top;
    // отражение неба (перевёрнутое), потом цвет воды
    if (sea.reflect && this.sky) {
      ctx.save();
      ctx.globalAlpha = 0.55;
      ctx.translate(0, top * 2);
      ctx.scale(1, -1);
      ctx.drawImage(this.sky, 0, top - h, W, h, 0, top - h, W, h);
      ctx.restore();
      // отражение ближайшего хребта у горизонта
      const prev = this.layers[at - 1];
      if (prev) {
        const [dx] = this.shift(prev.depth);
        const rh = Math.min(h, Math.round(h * 0.6));
        ctx.save();
        ctx.globalAlpha = 0.45;
        ctx.translate(0, top * 2);
        ctx.scale(1, -1);
        ctx.drawImage(prev.c, 0, top / s - rh / s, prev.c.width, rh / s, -prev.margin * s + dx, top - rh, prev.c.width * s, rh);
        ctx.restore();
      }
    }
    if (sea.lava && this.seaTex) {
      ctx.imageSmoothingEnabled = false;
      const off = Math.floor(t * 2) % 16;
      ctx.drawImage(this.seaTex, off, 0, vw, this.seaTex.height, 0, top, vw * s, this.seaTex.height * s);
      const gl = ctx.createLinearGradient(0, top - 120 * s, 0, top);
      gl.addColorStop(0, rgba(sea.colors[0], 0));
      gl.addColorStop(1, rgba(sea.colors[0], 0.35));
      ctx.fillStyle = gl;
      ctx.fillRect(0, top - 120 * s, W, 120 * s);
    } else {
      const g = ctx.createLinearGradient(0, top, 0, H);
      g.addColorStop(0, rgba(sea.colors[0], sea.reflect ? 0.55 : 1));
      g.addColorStop(1, rgba(sea.colors[1], sea.reflect ? 0.85 : 1));
      ctx.fillStyle = g;
      ctx.fillRect(0, top, W, h);
    }
    if (this.aurora && sea.reflect) this.drawAurora(t, true, top, h);
    // волны: тонкие светлые и тёмные штрихи, гуще у горизонта
    const rows = Math.floor(h / s);
    const sunX = this.spec.sun ? this.spec.sun.x * vw : -999;
    const tq = Math.floor(t * 4);
    for (let r = 1; r < rows; r += 1 + Math.floor(r / 9)) {
      const depthK = r / rows;
      const nDash = 2 + Math.floor(depthK * 5);
      for (let j = 0; j < nDash; j++) {
        const hx = hash(r, j, 7);
        const x = ((hx * vw + t * (3 + depthK * 6) * (j % 2 ? 1 : -1)) % (vw + 20) + vw + 20) % (vw + 20) - 10;
        const len = 2 + Math.floor(hash(r, j, 8) * (4 + depthK * 14));
        ctx.fillStyle = j % 3 === 0 ? 'rgba(0,0,0,0.18)' : rgba(sea.glint ?? '#ffffff', 0.12 + depthK * 0.1);
        ctx.fillRect(Math.round(x) * s, top + r * s, len * s, s);
      }
      // солнечная дорожка
      if (sea.glint && sunX > -100) {
        const spread = 4 + depthK * vw * 0.12;
        for (let j = 0; j < 5; j++) {
          const v = hash(r, j + tq * 3, 9);
          if (v > 0.75) continue;
          const x = sunX + (hash(r, j + tq, 10) - 0.5) * 2 * spread;
          const len = 1 + Math.floor(hash(r, j, 11) * (2 + depthK * 8));
          ctx.fillStyle = rgba(sea.glint, (1 - depthK * 0.5) * (0.55 + 0.45 * v));
          ctx.fillRect(Math.round(x) * s, top + r * s, len * s, s);
        }
      }
    }
    // линия горизонта
    ctx.fillStyle = rgba(sea.glint ?? '#ffffff', 0.25);
    ctx.fillRect(0, top, W, s);
  }

  /** Мягкое свечение: готовый спрайт на цвет (градиент не создаётся каждый кадр). */
  private glowAt(x: number, y: number, r: number, color: string, a: number) {
    if (a <= 0.01 || r < 1) return;
    let spr = this.glowSprites.get(color);
    if (!spr) {
      spr = makeCanvas(64, 64);
      const g = spr.getContext('2d')!;
      const gr = g.createRadialGradient(32, 32, 0, 32, 32, 32);
      gr.addColorStop(0, rgba(color, 1));
      gr.addColorStop(0.35, rgba(color, 0.42));
      gr.addColorStop(1, rgba(color, 0));
      g.fillStyle = gr;
      g.fillRect(0, 0, 64, 64);
      this.glowSprites.set(color, spr);
    }
    const ctx = this.ctx;
    const prevA = ctx.globalAlpha;
    const prevS = ctx.imageSmoothingEnabled;
    ctx.globalAlpha = Math.min(1, a);
    ctx.imageSmoothingEnabled = true;
    ctx.drawImage(spr, x - r, y - r, r * 2, r * 2);
    ctx.globalAlpha = prevA;
    ctx.imageSmoothingEnabled = prevS;
  }

  private drawAnims(l: Layer, t: number, dx: number, dy: number) {
    const { ctx, s } = this;
    const ox = -l.margin * s + dx;
    const fi = Math.floor(t * 10);
    for (const a of l.anims) {
      switch (a.k) {
        case 'flame': {
          const w = Math.max(2, Math.round(a.w));
          const hgt = Math.round(w * 1.5) + 1;
          for (let c = 0; c < w; c++) {
            const edge = 1 - Math.abs(c - (w - 1) / 2) / (w / 2 + 0.5);
            const hh = Math.max(1, Math.round(hgt * Math.sqrt(edge) * (0.55 + 0.45 * hash(c, fi, 3))));
            for (let r = 0; r < hh; r++) {
              const f = r / hgt;
              ctx.fillStyle = a.soul ? (f < 0.35 ? '#e0ffff' : f < 0.7 ? '#40e8f0' : '#1890a8') : f < 0.25 ? '#fff4c0' : f < 0.55 ? '#ffc440' : f < 0.8 ? '#ff7a1a' : '#d0380a';
              ctx.fillRect(ox + Math.round(a.x - w / 2 + c) * s, dy + Math.round(a.y - r) * s, s, s);
            }
          }
          ctx.save();
          ctx.globalCompositeOperation = 'lighter';
          this.glowAt(ox + a.x * s, dy + (a.y - hgt * 0.4) * s, (w * 7 + 10) * s, a.soul ? '#40d0f0' : '#ff8a30', 0.38 + 0.1 * Math.sin(t * 9 + a.x) + 0.05 * hash(fi, 1, 1));
          ctx.restore();
          break;
        }
        case 'glint': {
          ctx.save();
          ctx.globalCompositeOperation = 'lighter';
          this.glowAt(ox + a.x * s, dy + a.y * s, 14 * s, a.color, 0.28 + 0.06 * Math.sin(t * 2 + a.x));
          ctx.restore();
          break;
        }
        case 'fall': {
          const tex = this.falls.get(a);
          if (!tex) break;
          const off = 64 - (Math.floor(t * 40) % 64);
          ctx.imageSmoothingEnabled = false;
          ctx.drawImage(tex, 0, off, tex.width, Math.round(a.h), ox + Math.round(a.x) * s, dy + Math.round(a.y) * s, tex.width * s, Math.round(a.h) * s);
          // пена у подножия
          const by = a.y + a.h;
          for (let k = 0; k < tex.width + 4; k++) if (hash(k, fi, 5) < 0.5) {
            ctx.fillStyle = a.mat === 'lava' ? '#ffe070' : 'rgba(255,255,255,0.85)';
            ctx.fillRect(ox + Math.round(a.x - 2 + k) * s, dy + Math.round(by - 1 - hash(k, fi, 6) * 3) * s, s, s);
          }
          if (a.mat === 'lava') {
            ctx.save();
            ctx.globalCompositeOperation = 'lighter';
            ctx.globalAlpha = 0.5;
            const g = ctx.createLinearGradient(ox + (a.x - 20) * s, 0, ox + (a.x + a.w + 20) * s, 0);
            g.addColorStop(0, 'rgba(255,100,20,0)');
            g.addColorStop(0.5, 'rgba(255,100,20,0.35)');
            g.addColorStop(1, 'rgba(255,100,20,0)');
            ctx.fillStyle = g;
            ctx.fillRect(ox + (a.x - 20) * s, dy + a.y * s, (a.w + 40) * s, a.h * s);
            ctx.restore();
          }
          break;
        }
        case 'surface': {
          const tq = Math.floor(t * 3);
          for (let j = 0; j < a.w / 5; j++) {
            if (hash(j, tq + Math.floor(a.x), 4) > 0.45) continue;
            const x = a.x + j * 5 + Math.floor(hash(j, tq, 5) * 3);
            const len = 2 + Math.floor(hash(j, tq, 6) * 4);
            ctx.fillStyle = a.mat === 'lava' ? '#ffe890' : 'rgba(220,240,255,0.75)';
            ctx.fillRect(ox + Math.round(x) * s, dy + Math.round(a.y) * s, Math.min(len, a.x + a.w - x) * s, s);
          }
          break;
        }
        case 'portal': {
          const fr = this.portalFrames[Math.floor(t * 5) % 4];
          if (!fr) break;
          ctx.save();
          ctx.globalAlpha = 0.9;
          ctx.drawImage(fr, ox + Math.round(a.x) * s, dy + Math.round(a.y) * s, a.w * s, a.h * s);
          ctx.globalCompositeOperation = 'lighter';
          this.glowAt(ox + (a.x + a.w / 2) * s, dy + (a.y + a.h / 2) * s, a.h * 1.6 * s, '#a040ff', 0.35 + 0.08 * Math.sin(t * 2));
          ctx.restore();
          break;
        }
        case 'crystal': {
          const bob = Math.sin(t * 1.6 + a.x) * 2;
          const fr = Math.floor(t * 4 + a.x) % 2;
          const cx = Math.round(a.x);
          const cy = Math.round(a.y + bob);
          const pts = fr ? [[0, -3], [-2, -1], [0, -1], [2, -1], [-3, 0], [-1, 0], [1, 0], [3, 0], [-2, 1], [0, 1], [2, 1], [0, 3]] : [[-2, -2], [0, -2], [2, -2], [-1, -1], [1, -1], [-2, 0], [0, 0], [2, 0], [-1, 1], [1, 1], [-2, 2], [0, 2], [2, 2]];
          for (const [px, py] of pts) {
            ctx.fillStyle = (px + py) % 2 ? '#f0c8ff' : '#c070ff';
            ctx.fillRect(ox + (cx + px) * s, dy + (cy + py) * s, s, s);
          }
          ctx.save();
          ctx.globalCompositeOperation = 'lighter';
          this.glowAt(ox + cx * s, dy + cy * s, 16 * s, '#d080ff', 0.45);
          ctx.restore();
          break;
        }
        case 'beam': {
          const ang = t * 0.7;
          const c = Math.cos(ang);
          const len = a.len * Math.abs(c) * s;
          const dir = Math.sign(c) || 1;
          const x0 = ox + a.x * s;
          const y0 = dy + a.y * s;
          ctx.save();
          ctx.globalCompositeOperation = 'lighter';
          const g = ctx.createLinearGradient(x0, 0, x0 + dir * len, 0);
          g.addColorStop(0, rgba(a.color, 0.45));
          g.addColorStop(1, rgba(a.color, 0));
          ctx.fillStyle = g;
          ctx.beginPath();
          ctx.moveTo(x0, y0 - 2 * s);
          ctx.lineTo(x0 + dir * len, y0 - (10 + Math.abs(c) * 22) * s);
          ctx.lineTo(x0 + dir * len, y0 + (10 + Math.abs(c) * 22) * s);
          ctx.lineTo(x0, y0 + 2 * s);
          ctx.closePath();
          ctx.fill();
          this.glowAt(x0, y0, 18 * s, a.color, 0.5 + 0.3 * (1 - Math.abs(c)));
          ctx.restore();
          break;
        }
      }
    }
  }

  private drawParticles(t: number) {
    const { ctx, s } = this;
    ctx.imageSmoothingEnabled = false;
    const glows: [number, number, number, string, number][] = [];
    for (const p of this.parts) {
      const [dx, dy] = this.shift(p.depth);
      const X = Math.round(p.x) * s + dx;
      const Y = Math.round(p.y) * s + dy;
      const z = p.size * s;
      switch (p.type) {
        case 'snow':
        case 'ash':
        case 'dust':
          ctx.globalAlpha = p.type === 'dust' ? 0.35 + 0.35 * Math.sin(t * 1.2 + p.ph) : p.type === 'ash' ? 0.7 : 0.9;
          ctx.fillStyle = p.color;
          ctx.fillRect(X, Y, z, z);
          break;
        case 'petal':
        case 'leaf': {
          const flip = Math.sin(t * 4 + p.ph) > 0;
          ctx.globalAlpha = 0.95;
          ctx.fillStyle = flip ? p.color : mix(p.color, '#ffffff', 0.35);
          ctx.fillRect(X, Y, flip ? z * 2 : z, flip ? z : z * 2);
          break;
        }
        case 'butterfly': {
          const open = Math.sin(t * 14 + p.ph) > 0;
          ctx.globalAlpha = 1;
          ctx.fillStyle = '#2a2020';
          ctx.fillRect(X, Y, s, 2 * s);
          ctx.fillStyle = p.color;
          if (open) {
            ctx.fillRect(X - 2 * s, Y - s, 2 * s, 2 * s);
            ctx.fillRect(X + s, Y - s, 2 * s, 2 * s);
          } else {
            ctx.fillRect(X - s, Y - s, s, 2 * s);
            ctx.fillRect(X + s, Y - s, s, 2 * s);
          }
          break;
        }
        case 'firefly': {
          const a = Math.max(0, Math.sin(t * 1.4 + p.ph * 2));
          if (a < 0.05) break;
          ctx.globalAlpha = a;
          ctx.fillStyle = p.color;
          ctx.fillRect(X, Y, s, s);
          glows.push([X + s / 2, Y + s / 2, 7 * s, p.color, 0.45 * a]);
          break;
        }
        case 'ember': {
          const k = p.life < 1e8 ? 1 - p.age / p.life : 1;
          ctx.globalAlpha = Math.max(0, k);
          ctx.fillStyle = k > 0.6 ? '#ffe080' : k > 0.3 ? '#ff9a30' : '#e0401a';
          ctx.fillRect(X, Y, s, s);
          if (k > 0.4) glows.push([X, Y, 5 * s, '#ff8020', 0.3 * k]);
          break;
        }
        case 'smoke': {
          const k = p.age / p.life;
          const sz = Math.round(2 + k * 5) * s;
          ctx.globalAlpha = Math.max(0, 0.3 * (1 - k));
          ctx.fillStyle = p.color;
          ctx.fillRect(X - sz / 2, Y - sz / 2, sz, sz);
          break;
        }
        case 'spore':
        case 'sculk':
        case 'soul':
        case 'portal':
        case 'sparkle': {
          const a = 0.4 + 0.6 * Math.max(0, Math.sin(t * 2 + p.ph));
          ctx.globalAlpha = a;
          ctx.fillStyle = p.color;
          ctx.fillRect(X, Y, s, s);
          if (p.type === 'sparkle' && a > 0.85) {
            ctx.globalAlpha = (a - 0.85) * 4;
            ctx.fillRect(X - s, Y, s, s);
            ctx.fillRect(X + s, Y, s, s);
            ctx.fillRect(X, Y - s, s, s);
            ctx.fillRect(X, Y + s, s, s);
          }
          if (p.type !== 'spore') glows.push([X, Y, 6 * s, p.color, 0.25 * a]);
          break;
        }
        case 'bubble':
          ctx.globalAlpha = 0.7;
          ctx.strokeStyle = '#d8f8ff';
          ctx.lineWidth = Math.max(1, s * 0.6);
          ctx.strokeRect(X + 0.5, Y + 0.5, z + s, z + s);
          break;
        case 'fish': {
          const d = p.vx > 0 ? 1 : -1;
          const tail = Math.sin(t * 10 + p.ph) > 0 ? 0 : s;
          ctx.globalAlpha = 0.95;
          ctx.fillStyle = p.color;
          ctx.fillRect(X - 2 * s, Y, 4 * s, 2 * s);
          ctx.fillRect(X - d * 3 * s - (d > 0 ? 0 : 0), Y - s + tail, s, 2 * s);
          ctx.fillStyle = '#101010';
          ctx.fillRect(X + d * s, Y, s, s);
          break;
        }
        case 'rain':
          ctx.globalAlpha = 0.35;
          ctx.fillStyle = p.color;
          ctx.fillRect(X, Y, s, 5 * s);
          break;
        case 'bird': {
          const up = Math.sin(t * 6 + p.ph) > 0;
          ctx.globalAlpha = 0.85;
          ctx.fillStyle = p.color;
          ctx.fillRect(X, Y, s, s);
          ctx.fillRect(X - 2 * s, Y + (up ? -s : 0), 2 * s, s);
          ctx.fillRect(X + s, Y + (up ? -s : 0), 2 * s, s);
          break;
        }
      }
    }
    ctx.globalAlpha = 1;
    if (glows.length) {
      ctx.save();
      ctx.globalCompositeOperation = 'lighter';
      for (const [x, y, r, c, a] of glows) this.glowAt(x, y, r, c, a);
      ctx.restore();
    }
  }
}
