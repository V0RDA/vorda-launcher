// Эффекты карточек (ТЗ §5): один общий <canvas> поверх наведённой карточки,
// до 60 частиц, rAF крутится только пока карточка наведена (или открыт предпросмотр).
import type { Effect } from '../bridge/types';

export const EFFECTS: { id: Effect; label: string }[] = [
  { id: 'embers', label: 'Угли' },
  { id: 'snow', label: 'Снег' },
  { id: 'leaves', label: 'Листья' },
  { id: 'sparks', label: 'Искры' },
  { id: 'bubbles', label: 'Пузыри' },
  { id: 'stars', label: 'Звёзды' },
  { id: 'aurora', label: 'Сияние' },
  { id: 'none', label: 'Без эффекта' },
];

export const MAX_PARTICLES = 60;
const PAD = 28; // частицы чуть выходят за края карточки

interface P {
  x: number;
  y: number;
  vx: number;
  vy: number;
  life: number;
  max: number;
  s: number;
  r: number;
  vr: number;
  c: string;
  seed: number;
}

const rnd = (a: number, b: number) => a + Math.random() * (b - a);
const pick = <T>(a: T[]) => a[(Math.random() * a.length) | 0];

/** Сколько частиц держать и как часто рождать — у каждого эффекта свой характер. */
const SPEC: Record<Exclude<Effect, 'none'>, { n: number; rate: number }> = {
  embers: { n: 42, rate: 0.6 },
  snow: { n: 60, rate: 0.9 },
  leaves: { n: 22, rate: 0.25 },
  sparks: { n: 60, rate: 2.2 },
  bubbles: { n: 26, rate: 0.35 },
  stars: { n: 34, rate: 0.5 },
  aurora: { n: 14, rate: 0.2 },
};

function spawn(e: Exclude<Effect, 'none'>, w: number, h: number): P {
  const base: P = { x: rnd(PAD, w - PAD), y: h - PAD, vx: 0, vy: 0, life: 0, max: 2, s: 2, r: 0, vr: 0, c: '#fff', seed: Math.random() * 1000 };
  switch (e) {
    case 'embers':
      return { ...base, y: h - PAD + rnd(-10, 10), vx: rnd(-8, 8), vy: rnd(-55, -25), max: rnd(1.6, 3.2), s: rnd(1.4, 3), c: pick(['#ffb45e', '#ff8a4c', '#ffd27a', '#ff6a3d']) };
    case 'snow':
      return { ...base, y: rnd(0, PAD), vx: rnd(-6, 6), vy: rnd(14, 34), max: rnd(4, 7), s: rnd(1, 2.6), c: '#ffffff' };
    case 'leaves':
      return { ...base, y: rnd(0, PAD), vx: rnd(-10, 10), vy: rnd(18, 34), max: rnd(4, 6.5), s: rnd(3, 5), r: rnd(0, 6.28), vr: rnd(-2.5, 2.5), c: pick(['#8fc95a', '#c9a24a', '#e0874a', '#6fae4a']) };
    case 'sparks': {
      const a = rnd(-Math.PI * 0.85, -Math.PI * 0.15);
      const v = rnd(90, 180);
      return { ...base, x: rnd(w * 0.25, w * 0.75), y: h - PAD, vx: Math.cos(a) * v, vy: Math.sin(a) * v, max: rnd(0.5, 1), s: rnd(1, 1.8), c: pick(['#fff3c4', '#ffd36b', '#9cd3ff']) };
    }
    case 'bubbles':
      return { ...base, y: h - PAD + rnd(0, 12), vx: 0, vy: rnd(-34, -18), max: rnd(2.6, 4.2), s: rnd(3, 7), c: pick(['#9cd3ff', '#b8f2ff', '#6be0c4']) };
    case 'stars':
      return { ...base, x: rnd(PAD, w - PAD), y: rnd(PAD, h * 0.75), max: rnd(1.4, 2.8), s: rnd(1.5, 3.5), c: pick(['#ffffff', '#fff1c9', '#cfe3ff']) };
    case 'aurora':
      return { ...base, x: rnd(PAD, w - PAD), y: rnd(PAD, h * 0.45), vx: rnd(-6, 6), vy: rnd(-3, 3), max: rnd(3, 5), s: rnd(40, 80), c: pick(['107,224,196', '156,211,255', '183,156,255']) };
  }
}

function draw(ctx: CanvasRenderingContext2D, e: Exclude<Effect, 'none'>, p: P, t: number) {
  const k = p.life / p.max;
  const fade = k < 0.15 ? k / 0.15 : k > 0.75 ? (1 - k) / 0.25 : 1;
  ctx.globalAlpha = Math.max(0, fade);
  switch (e) {
    case 'embers': {
      ctx.globalAlpha *= 0.65 + 0.35 * Math.sin(t * 14 + p.seed);
      ctx.fillStyle = p.c;
      ctx.shadowColor = p.c;
      ctx.shadowBlur = 8;
      ctx.fillRect(p.x, p.y, p.s, p.s);
      ctx.shadowBlur = 0;
      break;
    }
    case 'snow':
      ctx.fillStyle = p.c;
      ctx.globalAlpha *= 0.85;
      ctx.beginPath();
      ctx.arc(p.x, p.y, p.s, 0, 6.283);
      ctx.fill();
      break;
    case 'leaves':
      ctx.save();
      ctx.translate(p.x, p.y);
      ctx.rotate(p.r);
      ctx.scale(1, 0.55 + 0.45 * Math.sin(t * 3 + p.seed));
      ctx.fillStyle = p.c;
      ctx.fillRect(-p.s, -p.s / 2, p.s * 2, p.s);
      ctx.restore();
      break;
    case 'sparks':
      ctx.strokeStyle = p.c;
      ctx.lineWidth = p.s;
      ctx.lineCap = 'round';
      ctx.beginPath();
      ctx.moveTo(p.x, p.y);
      ctx.lineTo(p.x - p.vx * 0.045, p.y - p.vy * 0.045);
      ctx.stroke();
      break;
    case 'bubbles':
      ctx.strokeStyle = p.c;
      ctx.lineWidth = 1.2;
      ctx.beginPath();
      ctx.arc(p.x, p.y, p.s, 0, 6.283);
      ctx.stroke();
      ctx.fillStyle = 'rgba(255,255,255,.7)';
      ctx.fillRect(p.x - p.s * 0.45, p.y - p.s * 0.45, 1.5, 1.5);
      break;
    case 'stars': {
      const tw = 0.5 + 0.5 * Math.sin(t * 5 + p.seed);
      const s = p.s * (0.6 + tw * 0.6);
      ctx.globalAlpha *= 0.4 + tw * 0.6;
      ctx.fillStyle = p.c;
      ctx.beginPath();
      ctx.moveTo(p.x, p.y - s * 2);
      ctx.lineTo(p.x + s * 0.4, p.y - s * 0.4);
      ctx.lineTo(p.x + s * 2, p.y);
      ctx.lineTo(p.x + s * 0.4, p.y + s * 0.4);
      ctx.lineTo(p.x, p.y + s * 2);
      ctx.lineTo(p.x - s * 0.4, p.y + s * 0.4);
      ctx.lineTo(p.x - s * 2, p.y);
      ctx.lineTo(p.x - s * 0.4, p.y - s * 0.4);
      ctx.fill();
      break;
    }
    case 'aurora': {
      const g = ctx.createRadialGradient(p.x, p.y, 0, p.x, p.y, p.s);
      g.addColorStop(0, `rgba(${p.c},0.22)`);
      g.addColorStop(1, `rgba(${p.c},0)`);
      ctx.fillStyle = g;
      ctx.save();
      ctx.translate(p.x, p.y);
      ctx.scale(2.2, 0.5 + 0.15 * Math.sin(t * 1.5 + p.seed));
      ctx.translate(-p.x, -p.y);
      ctx.fillRect(p.x - p.s, p.y - p.s, p.s * 2, p.s * 2);
      ctx.restore();
      break;
    }
  }
}

function step(e: Exclude<Effect, 'none'>, p: P, dt: number, t: number) {
  p.life += dt;
  switch (e) {
    case 'snow':
      p.x += (p.vx + Math.sin(t * 1.3 + p.seed) * 10) * dt;
      break;
    case 'leaves':
      p.x += (p.vx + Math.sin(t * 2 + p.seed) * 22) * dt;
      p.r += p.vr * dt;
      break;
    case 'sparks':
      p.vy += 260 * dt;
      p.x += p.vx * dt;
      break;
    case 'bubbles':
      p.x += Math.sin(t * 3 + p.seed) * 14 * dt;
      break;
    case 'embers':
      p.x += (p.vx + Math.sin(t * 2.4 + p.seed) * 12) * dt;
      break;
    default:
      p.x += p.vx * dt;
  }
  p.y += p.vy * dt;
}

export class ParticleEngine {
  #cv: HTMLCanvasElement;
  #ctx: CanvasRenderingContext2D;
  #ps: P[] = [];
  #effect: Exclude<Effect, 'none'> | null = null;
  #raf = 0;
  #last = 0;
  #acc = 0;
  #w = 0;
  #h = 0;
  #dpr = Math.min(1.5, window.devicePixelRatio || 1);
  #target: HTMLElement | null = null;
  #stopping = false;
  /** Для общего canvas: следовать за элементом; для предпросмотра — нет. */
  #follow: boolean;

  constructor(canvas: HTMLCanvasElement, follow: boolean) {
    this.#cv = canvas;
    this.#ctx = canvas.getContext('2d')!;
    this.#follow = follow;
  }

  get running() {
    return this.#raf !== 0;
  }
  get count() {
    return this.#ps.length;
  }

  start(effect: Effect, target: HTMLElement | null = null) {
    if (effect === 'none') return this.stop(true);
    if (this.#effect !== effect) this.#ps = [];
    this.#effect = effect;
    this.#target = target;
    this.#stopping = false;
    this.#cv.style.opacity = '1';
    if (!this.#raf) {
      this.#last = performance.now();
      this.#raf = requestAnimationFrame(this.#tick);
    }
  }

  /** Плавная остановка: новые частицы не рождаются, старые догорают. hard — сразу. */
  stop(hard = false) {
    this.#stopping = true;
    if (hard) {
      this.#ps = [];
      cancelAnimationFrame(this.#raf);
      this.#raf = 0;
      this.#effect = null;
      this.#target = null;
      this.#ctx.clearRect(0, 0, this.#cv.width, this.#cv.height);
      this.#cv.style.opacity = '0';
    }
  }

  #size(w: number, h: number) {
    if (w === this.#w && h === this.#h) return;
    this.#w = w;
    this.#h = h;
    this.#cv.width = Math.round(w * this.#dpr);
    this.#cv.height = Math.round(h * this.#dpr);
    this.#cv.style.width = w + 'px';
    this.#cv.style.height = h + 'px';
  }

  #tick = (now: number) => {
    const dt = Math.min(0.05, (now - this.#last) / 1000);
    this.#last = now;
    const e = this.#effect;
    if (!e) return this.stop(true);

    if (this.#follow && this.#target) {
      if (!this.#target.isConnected) return this.stop(true);
      const r = this.#target.getBoundingClientRect();
      this.#size(Math.round(r.width + PAD * 2), Math.round(r.height + PAD * 2));
      this.#cv.style.transform = `translate3d(${r.left - PAD}px,${r.top - PAD}px,0)`;
    } else if (!this.#follow) {
      const r = this.#cv.parentElement!.getBoundingClientRect();
      this.#size(Math.round(r.width), Math.round(r.height));
    }

    const spec = SPEC[e];
    if (!this.#stopping) {
      this.#acc += spec.rate * spec.n * dt * 0.5;
      while (this.#acc >= 1 && this.#ps.length < Math.min(spec.n, MAX_PARTICLES)) {
        this.#ps.push(spawn(e, this.#w, this.#h));
        this.#acc -= 1;
      }
      if (this.#acc > 4) this.#acc = 0;
    }

    const ctx = this.#ctx;
    ctx.setTransform(this.#dpr, 0, 0, this.#dpr, 0, 0);
    ctx.clearRect(0, 0, this.#w, this.#h);
    if (e === 'aurora' || e === 'embers' || e === 'sparks') ctx.globalCompositeOperation = 'lighter';
    const t = now / 1000;
    const keep: P[] = [];
    for (const p of this.#ps) {
      step(e, p, dt, t);
      if (p.life < p.max && p.y > -20 && p.y < this.#h + 20) {
        draw(ctx, e, p, t);
        keep.push(p);
      }
    }
    ctx.globalAlpha = 1;
    ctx.globalCompositeOperation = 'source-over';
    this.#ps = keep;

    if (this.#stopping && keep.length === 0) return this.stop(true);
    this.#raf = requestAnimationFrame(this.#tick);
  };
}

/* ---------- Общий canvas для карточек ---------- */
let shared: ParticleEngine | null = null;
let enabled = true;
let current: HTMLElement | null = null;

function ensure(): ParticleEngine {
  if (shared) return shared;
  const cv = document.createElement('canvas');
  cv.setAttribute('aria-hidden', 'true');
  cv.className = 'fx-canvas';
  Object.assign(cv.style, { position: 'fixed', left: '0', top: '0', pointerEvents: 'none', zIndex: '25', opacity: '0', transition: 'opacity .2s', willChange: 'transform' });
  document.body.appendChild(cv);
  shared = new ParticleEngine(cv, true);
  return shared;
}

export const cardFx = {
  /** Наведение/фокус на карточку. Вызывать с эффектом карточки. */
  enter(el: HTMLElement, effect: Effect) {
    if (!enabled || effect === 'none') return;
    current = el;
    ensure().start(effect, el);
  },
  leave(el: HTMLElement) {
    if (current !== el) return;
    current = null;
    shared?.stop();
  },
  /** Слабый ПК, «Уменьшить движение» или сон — всё выключено. */
  setEnabled(v: boolean) {
    enabled = v;
    if (!v) shared?.stop(true);
  },
  get active() {
    return shared?.running ?? false;
  },
};
