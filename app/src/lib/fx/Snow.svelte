<script lang="ts">
  // Зимний снег (docs/ideas/winter-2026.md): один canvas на всё окно, без DOM-снежинок и фильтров.
  // Снежинка — заранее нарисованный мягкий спрайт; 30 кадров/с на «Баланс», 60 на «Красиво».
  // «Для слабых ПК» и «Меньше движения» — один неподвижный кадр; сон и скрытое окно — цикл стоит.
  import { perf } from '../state/perf.svelte';
  import { sleep } from '../state/sleep.svelte';

  /** density: 1 — главная, меньше — разделы с текстом (снег не мешает читать) */
  let { density = 1 }: { density?: number } = $props();

  const MAX = 130;
  let canvas = $state<HTMLCanvasElement>();
  const live = $derived(perf.rich && perf.motion);
  const running = $derived(live && !sleep.asleep);
  const base = $derived(perf.level === 'beauty' ? MAX : perf.level === 'balance' ? 80 : 36);
  const count = $derived(Math.max(8, Math.round(base * density)));
  const step = $derived(perf.level === 'beauty' ? 1000 / 60 : 1000 / 30);

  // x, y, радиус, скорость падения (px/с), фаза и размах раскачки, прозрачность
  const X = new Float32Array(MAX), Y = new Float32Array(MAX), R = new Float32Array(MAX), V = new Float32Array(MAX);
  const P = new Float32Array(MAX), A = new Float32Array(MAX), O = new Float32Array(MAX);
  let w = 0, h = 0, seeded = false;

  function seed(i: number, top: boolean) {
    const depth = Math.random(); // 0 — далеко, 1 — близко
    R[i] = 0.8 + depth * depth * 2.6;
    V[i] = 16 + depth * 46 + Math.random() * 10;
    P[i] = Math.random() * Math.PI * 2;
    A[i] = 8 + depth * 22;
    O[i] = 0.35 + depth * 0.5;
    X[i] = Math.random() * w;
    Y[i] = top ? -R[i] * 4 - Math.random() * 40 : Math.random() * h;
  }

  // мягкая снежинка: радиальный градиент, рисуется один раз
  const sprite = typeof document !== 'undefined' ? document.createElement('canvas') : null;
  if (sprite) {
    sprite.width = sprite.height = 32;
    const g = sprite.getContext('2d')!;
    const grad = g.createRadialGradient(16, 16, 0, 16, 16, 16);
    grad.addColorStop(0, 'rgba(255,255,255,1)');
    grad.addColorStop(0.35, 'rgba(240,248,255,0.85)');
    grad.addColorStop(1, 'rgba(220,236,255,0)');
    g.fillStyle = grad;
    g.fillRect(0, 0, 32, 32);
  }

  function draw(ctx: CanvasRenderingContext2D, n: number, t: number) {
    ctx.clearRect(0, 0, w, h);
    for (let i = 0; i < n; i++) {
      const sway = Math.sin(t * 0.0006 + P[i]) * A[i];
      const r = R[i] * 2.4;
      ctx.globalAlpha = O[i];
      ctx.drawImage(sprite!, X[i] + sway - r, Y[i] - r, r * 2, r * 2);
    }
    ctx.globalAlpha = 1;
  }

  $effect(() => {
    const el = canvas;
    const ctx = el?.getContext('2d');
    if (!el || !ctx || !sprite) return;
    const n = count;
    const dt = step;
    const anim = running;

    const fit = () => {
      // снег мягкий — плотность пикселей 1, так дешевле для видеокарты
      const nw = el.clientWidth, nh = el.clientHeight;
      if (nw === w && nh === h && seeded) return false;
      const sx = w ? nw / w : 1, sy = h ? nh / h : 1;
      w = el.width = nw;
      h = el.height = nh;
      if (!seeded) {
        for (let i = 0; i < MAX; i++) seed(i, false);
        seeded = true;
      } else for (let i = 0; i < MAX; i++) ((X[i] *= sx), (Y[i] *= sy));
      return true;
    };
    fit();
    const ro = new ResizeObserver(() => fit() && !anim && draw(ctx, n, performance.now()));
    ro.observe(el);

    let raf = 0, last = 0, acc = 0;
    const frame = (t: number) => {
      raf = requestAnimationFrame(frame);
      const gap = last ? t - last : dt;
      last = t;
      acc += gap;
      if (acc < dt - 1) return;
      // после паузы (скрытое окно, сон) не «телепортируем» снег
      const s = Math.min(acc, 100) / 1000;
      acc = 0;
      const wind = Math.sin(t * 0.00011) * 14;
      for (let i = 0; i < n; i++) {
        Y[i] += V[i] * s;
        X[i] += wind * s * (0.4 + R[i] / 3.4);
        if (Y[i] > h + 12) seed(i, true);
        if (X[i] < -40) X[i] += w + 80;
        else if (X[i] > w + 40) X[i] -= w + 80;
      }
      draw(ctx, n, t);
    };
    if (anim) raf = requestAnimationFrame(frame);
    else draw(ctx, n, 0);
    return () => {
      cancelAnimationFrame(raf);
      ro.disconnect();
    };
  });
</script>

<canvas bind:this={canvas} class="snow" aria-hidden="true"></canvas>

<style>
  .snow {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    pointer-events: none;
    z-index: 1;
  }
</style>
