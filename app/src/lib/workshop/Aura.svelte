<script lang="ts" module>
  // Атлас частиц (/nexus/aura-fx.png, нарисован кодом mod/tools/art/aura-fx.cjs) — один на все ауры,
  // окрашенные клетки кэшируются по «клетка|цвет».
  import { CELLS, SOFT } from './auraFx';

  let atlas: HTMLImageElement | null = null;
  let atlasReady: Promise<HTMLImageElement> | null = null;
  export function loadAtlas(): Promise<HTMLImageElement> {
    atlasReady ??= new Promise((ok, fail) => {
      const img = new Image();
      img.onload = () => ok((atlas = img));
      img.onerror = fail;
      img.src = '/nexus/aura-fx.png';
    });
    return atlasReady;
  }
  const tinted = new Map<string, HTMLCanvasElement>();
  /** Клетка атласа в цвете: серый × цвет, альфа клетки сохраняется */
  export function tint(cell: number, color: number): HTMLCanvasElement | null {
    if (!atlas) return null;
    const key = cell + '|' + color;
    let c = tinted.get(key);
    if (c) return c;
    if (tinted.size > 600) tinted.clear();
    c = document.createElement('canvas');
    c.width = c.height = 16;
    const x = c.getContext('2d')!;
    const sx = (cell % 8) * 16, sy = Math.floor(cell / 8) * 16;
    x.drawImage(atlas, sx, sy, 16, 16, 0, 0, 16, 16);
    x.globalCompositeOperation = 'multiply';
    x.fillStyle = '#' + color.toString(16).padStart(6, '0');
    x.fillRect(0, 0, 16, 16);
    x.globalCompositeOperation = 'destination-in';
    x.drawImage(atlas, sx, sy, 16, 16, 0, 0, 16, 16);
    tinted.set(key, c);
    return c;
  }
  void CELLS;
</script>

<script lang="ts">
  // Аура VORDA 2.0: слои частиц из auraFx.ts — души-полумесяцы со следом, огонь, снег, руны, молнии…
  // Два холста: что за спиной — под фигурой, что перед ней — поверх, так орбиты обходят героя.
  // Проекция — как у манекена: поворот yaw и лёгкий взгляд сверху (кольца на земле — эллипсы).
  // Спит вместе с лаунчером. «Меньше движения» и слабый ПК — один красивый кадр (кроме танца, который включили сами);
  // при просадке FPS частиц и следов становится меньше.
  import type { AuraSpec } from './catalog';
  import { sleep } from '../state/sleep.svelte';
  import { perf } from '../state/perf.svelte';
  import { F_ADD, F_FLAT, F_VEL, STRIDE, capacity, emit, layersOf, type AuraLayer } from './auraFx';

  let {
    spec,
    extra = [],
    width,
    height,
    still = false,
    unit = 0,
    yaw = 0,
    energy = 0,
  }: {
    spec: AuraSpec | null;
    /** лёгкие эффекты надетых вещей (wearFx.ts) — рисуются тем же движком */
    extra?: AuraLayer[];
    width: number;
    height: number;
    still?: boolean;
    unit?: number;
    /** поворот манекена, градусы (как rotateY фигуры) */
    yaw?: number;
    /** 0..1 — идёт танец: аура ярче и быстрее */
    energy?: number;
  } = $props();
  let back: HTMLCanvasElement;
  let front: HTMLCanvasElement;

  const TILT = 0.2; // взгляд чуть сверху: точка ближе к зрителю — ниже на экране

  $effect(() => {
    // холст шире и выше места манекена: облака над головой и широкие орбиты не обрезаются
    const W = Math.round(width * 1.3), H = Math.round(height * 1.26);
    // после сна лаунчера эффект перезапускается и аура оживает
    if (sleep.asleep) return;
    const u = unit || height / 38;
    const layers = [...(spec ? layersOf(spec) : []), ...extra];
    if (!layers.length) return;
    const dpr = Math.min(2, window.devicePixelRatio || 1);
    const ctxs = [back, front].map((cv) => {
      cv.width = Math.round(W * dpr);
      cv.height = Math.round(H * dpr);
      const x = cv.getContext('2d')!;
      x.setTransform(dpr, 0, 0, dpr, 0, 0);
      return x;
    });
    const buf = new Float32Array(capacity(layers) * STRIDE);
    const yr = (yaw * Math.PI) / 180, cy = Math.cos(yr), sy = Math.sin(yr);
    const cx = W / 2, feet = H - u * 0.6;
    const live = !still && (perf.motion || energy > 0);
    let raf = 0, q = perf.rich ? 1 : 0.6;
    let tAura = 2.3, last = 0, slow = 0, frames = 0;
    let gone = false;

    const draw = () => {
      for (const x of ctxs) {
        x.setTransform(dpr, 0, 0, dpr, 0, 0);
        x.globalAlpha = 1;
        x.globalCompositeOperation = 'source-over';
        x.clearRect(0, 0, W, H);
      }
      const n = emit(layers, { t: tAura, q, e: energy }, buf);
      for (let i = 0; i < n; i++) {
        const o = i * STRIDE;
        const X = buf[o], Y = buf[o + 1], Z = buf[o + 2];
        const sxp = X * cy + Z * sy, dep = -X * sy + Z * cy;
        const px = cx + sxp * u, py = feet - Y * u + dep * u * TILT;
        const flags = buf[o + 11];
        const img = tint(buf[o + 9], buf[o + 8]);
        if (!img) return;
        const persp = 1 + dep * 0.012;
        const size = buf[o + 6] * u * persp;
        const w = size * buf[o + 12], h = size * buf[o + 13];
        const flat = (flags & F_FLAT) !== 0;
        const x = ctxs[flat || dep < 0 ? 0 : 1];
        x.globalAlpha = buf[o + 7] * (flat ? 1 : 0.7 + 0.3 * Math.min(1, Math.max(0, (dep + 14) / 20)));
        x.globalCompositeOperation = flags & F_ADD ? 'lighter' : 'source-over';
        x.imageSmoothingEnabled = flat || SOFT.has(buf[o + 9]);
        let ang = buf[o + 10];
        if (flags & F_VEL) {
          const dx = buf[o + 3] * cy + buf[o + 5] * sy, dz = -buf[o + 3] * sy + buf[o + 5] * cy;
          if (dx || buf[o + 4] || dz) ang = Math.atan2(-buf[o + 4] + dz * TILT, dx);
        }
        x.save();
        x.translate(px, py);
        if (flat) {
          x.scale(1, TILT * 1.6);
          x.rotate(ang + yr);
        } else if (ang) x.rotate(ang);
        x.drawImage(img, -w / 2, -h / 2, w, h);
        x.restore();
      }
    };

    const tick = (now: number) => {
      if (gone) return;
      const dt = last ? Math.min(0.1, (now - last) / 1000) : 0;
      last = now;
      tAura += dt * (1 + 0.6 * energy);
      // бережём FPS: долгие кадры подряд — меньше частиц (до 35 %), следы и ореолы уходят первыми
      if (dt > 0.03) slow++;
      if (++frames % 60 === 0) {
        if (slow > 20) q = Math.max(0.35, q * 0.7);
        slow = 0;
      }
      draw();
      if (!sleep.asleep) raf = requestAnimationFrame(tick);
    };

    void loadAtlas().then(() => {
      if (gone) return;
      if (live) raf = requestAnimationFrame(tick);
      else draw();
    });
    return () => {
      gone = true;
      cancelAnimationFrame(raf);
    };
  });
</script>

<canvas bind:this={back} class="aura" style:width="{Math.round(width * 1.3)}px" style:height="{Math.round(height * 1.26)}px" aria-hidden="true"></canvas>
<canvas bind:this={front} class="aura front" style:width="{Math.round(width * 1.3)}px" style:height="{Math.round(height * 1.26)}px" aria-hidden="true"></canvas>

<style>
  .aura {
    position: absolute;
    left: 50%;
    bottom: 0;
    transform: translateX(-50%);
    pointer-events: none;
  }
  /* передняя половина частиц — поверх персонажа */
  .front {
    z-index: 2;
  }
</style>
