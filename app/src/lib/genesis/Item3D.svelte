<script lang="ts">
  // Предмет «в руке» объёмом: иконка 16×16 выдавлена на глубину 1 пиксель, как выброшенный предмет в Minecraft.
  // Кадр: столбцы пикселей сжимаются по cos(угла), боковые грани — по sin(угла) и темнее. Один canvas, без WebGL.
  import { onMount } from 'svelte';
  import { renderIcon } from './art.mjs';
  import { perf } from '../state/perf.svelte';
  import type { Tex } from './types';

  let { tex, kind, tier = 2, size = 220, speed = 1, tilt = 0.18, still = false, spin = false }: { tex?: Tex; kind?: string; tier?: number; size?: number; speed?: number; tilt?: number; still?: boolean; spin?: boolean } = $props();

  let canvas: HTMLCanvasElement;
  const px = $derived(renderIcon({ shape: tex?.shape, kind, color: tex?.color, secondary: tex?.secondary, liquid: tex?.liquid, tier, glow: tex?.glow }));

  function draw(a: number, bob: number) {
    const c = canvas?.getContext('2d');
    if (!c) return;
    const dpr = Math.min(2, devicePixelRatio || 1), W = size * dpr;
    if (canvas.width !== W) { canvas.width = W; canvas.height = W; }
    c.setTransform(1, 0, 0, 1, 0, 0);
    c.clearRect(0, 0, W, W);
    const s = (W * 0.62) / 16, cos = Math.cos(a), sin = Math.sin(a), depth = s * 1.1;
    const cx = W / 2, cy = W / 2 + bob * dpr;
    const rgba = px.rgba;
    const at = (x: number, y: number) => (x < 0 || y < 0 || x > 15 || y > 15 ? 0 : rgba[(y * 16 + x) * 4 + 3]);
    const col = (x: number, y: number, k: number) => { const i = (y * 16 + x) * 4; return `rgb(${rgba[i] * k | 0},${rgba[i + 1] * k | 0},${rgba[i + 2] * k | 0})`; };
    // наклон: верх чуть дальше (перспектива сверху)
    const yk = 1 - tilt * 0.25;
    // тень на «полу»
    const g = c.createRadialGradient(cx, cy + s * 9.5, 0, cx, cy + s * 9.5, s * 7 * Math.max(0.35, Math.abs(cos)));
    g.addColorStop(0, 'rgba(0,0,0,0.38)');
    g.addColorStop(1, 'rgba(0,0,0,0)');
    c.fillStyle = g;
    c.fillRect(cx - s * 8, cy + s * 7, s * 16, s * 5);
    const back = cos < 0;
    const order = [...Array(16).keys()];
    if ((sin > 0) !== back) order.reverse();
    for (const x of order) {
      for (let y = 0; y < 16; y++) {
        if (!at(x, y)) continue;
        const x0 = cx + (x - 8) * s * cos, x1 = cx + (x - 7) * s * cos;
        const ry = cy + (y - 8) * s * yk;
        // боковая грань: видна, если сосед по направлению взгляда пуст
        const nx = x + (sin > 0 ? 1 : -1);
        if (!at(nx, y)) {
          const ex = sin > 0 ? Math.max(x0, x1) : Math.min(x0, x1);
          c.fillStyle = col(x, y, 0.55);
          c.fillRect(Math.min(ex, ex + sin * depth * (back ? -1 : 1)), ry, Math.abs(sin * depth) + 0.6, s * yk + 0.6);
        }
        // верхняя грань
        if (!at(x, y - 1)) {
          c.fillStyle = col(x, y, 1.15);
          c.fillRect(Math.min(x0, x1), ry - tilt * s * 0.6, Math.abs(x1 - x0) + 0.6, tilt * s * 0.6 + 0.6);
        }
        c.fillStyle = col(x, y, back ? 0.78 : 1);
        c.fillRect(Math.min(x0, x1), ry, Math.abs(x1 - x0) + 0.6, s * yk + 0.6);
      }
    }
    // свечение
    if (px.glow.some((v) => v)) {
      c.globalCompositeOperation = 'lighter';
      for (let i = 0; i < 256; i++) {
        if (!px.glow[i]) continue;
        const x = i % 16, y = (i / 16) | 0;
        const gx = cx + (x - 7.5) * s * cos, gy = cy + (y - 7.5) * s * yk;
        const gg = c.createRadialGradient(gx, gy, 0, gx, gy, s * 2.2);
        gg.addColorStop(0, `rgba(${rgba[i * 4]},${rgba[i * 4 + 1]},${rgba[i * 4 + 2]},0.35)`);
        gg.addColorStop(1, 'rgba(0,0,0,0)');
        c.fillStyle = gg;
        c.fillRect(gx - s * 2.2, gy - s * 2.2, s * 4.4, s * 4.4);
      }
      c.globalCompositeOperation = 'source-over';
    }
  }

  onMount(() => {
    let raf = 0, t0 = performance.now();
    const loop = (t: number) => {
      const k = perf.motion ? 1 : 0.45;
      // по умолчанию предмет покачивается (лицом к зрителю, читается всегда); spin — полный оборот
      const sec = ((t - t0) / 1000) * speed * k;
      const a = still ? -0.5 : spin ? sec * 0.9 : Math.sin(sec * 0.9) * 0.95;
      draw(a, still ? 0 : Math.sin((t - t0) / 700) * 5);
      raf = requestAnimationFrame(loop);
    };
    raf = requestAnimationFrame(loop);
    return () => cancelAnimationFrame(raf);
  });
</script>

<canvas bind:this={canvas} style:width="{size}px" style:height="{size}px" aria-hidden="true"></canvas>

<style>
  canvas {
    display: block;
    image-rendering: pixelated;
  }
</style>
