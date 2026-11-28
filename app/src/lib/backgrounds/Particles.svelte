<script lang="ts">
  // Лёгкий слой частиц поверх запечённого кадра: до 70 штук, 30 кадров/с, холст в CSS-пикселях.
  // Стоит, когда окно скрыто, лаунчер спит или нет движения.
  import { onDestroy } from 'svelte';
  import type { Weather } from './baked';

  let { kind, color, run }: { kind: Weather; color: string; run: boolean } = $props();

  let cv: HTMLCanvasElement;
  let raf = 0;
  let last = 0;
  let W = 0;
  let H = 0;
  interface P {
    x: number;
    y: number;
    vx: number;
    vy: number;
    s: number;
    ph: number;
    z: number;
  }
  let ps: P[] = [];
  let glow: HTMLCanvasElement | null = null;

  const COUNT: Record<Weather, number> = { none: 0, snow: 70, petals: 46, embers: 40, motes: 34, rain: 80, fireflies: 26, portal: 40 };

  function spawn(top = false): P {
    const z = 0.4 + Math.random() * 0.6;
    const p: P = { x: Math.random() * W, y: top ? -10 : Math.random() * H, vx: 0, vy: 0, s: 1, ph: Math.random() * 6.28, z };
    switch (kind) {
      case 'snow':
        p.vy = 18 + 30 * z;
        p.vx = -6 - 6 * z;
        p.s = 1.5 + 2 * z;
        break;
      case 'petals':
        p.vy = 16 + 18 * z;
        p.vx = 14 + 20 * z;
        p.s = 2 + 2.5 * z;
        break;
      case 'embers':
        p.y = top ? H + 10 : p.y;
        p.vy = -(18 + 30 * z);
        p.s = 1.5 + 1.5 * z;
        break;
      case 'rain':
        p.vy = 520 + 260 * z;
        p.vx = -40;
        p.s = 1;
        break;
      default:
        p.vx = (Math.random() - 0.5) * 10;
        p.vy = (Math.random() - 0.6) * 8;
        p.s = 1.5 + 1.5 * z;
    }
    return p;
  }

  function size() {
    if (!cv) return;
    const b = cv.getBoundingClientRect();
    const k = Math.min(1.25, window.devicePixelRatio || 1);
    W = Math.max(1, Math.round(b.width));
    H = Math.max(1, Math.round(b.height));
    cv.width = Math.round(W * k);
    cv.height = Math.round(H * k);
    cv.getContext('2d')!.setTransform(k, 0, 0, k, 0, 0);
    ps = Array.from({ length: COUNT[kind] }, () => spawn());
  }

  function sprite(): HTMLCanvasElement {
    if (glow) return glow;
    const c = document.createElement('canvas');
    c.width = c.height = 32;
    const x = c.getContext('2d')!;
    const g = x.createRadialGradient(16, 16, 0, 16, 16, 16);
    g.addColorStop(0, color);
    g.addColorStop(0.3, color.replace('rgb', 'rgba').replace(')', ',0.35)'));
    g.addColorStop(1, 'rgba(0,0,0,0)');
    x.fillStyle = g;
    x.fillRect(0, 0, 32, 32);
    return (glow = c);
  }

  function frame(now: number) {
    raf = requestAnimationFrame(frame);
    const dt = now - last;
    if (dt < 1000 / 30 - 2) return;
    last = now;
    const d = Math.min(0.1, dt / 1000);
    const t = now / 1000;
    const x = cv.getContext('2d')!;
    x.clearRect(0, 0, W, H);
    const glowy = kind === 'fireflies' || kind === 'embers' || kind === 'portal' || kind === 'motes';
    for (const p of ps) {
      p.x += (p.vx + (kind === 'snow' || kind === 'petals' ? Math.sin(t * 1.3 + p.ph) * 12 : glowy ? Math.sin(t * 0.6 + p.ph) * 6 : 0)) * d;
      p.y += (p.vy + (glowy ? Math.cos(t * 0.5 + p.ph) * 5 : 0)) * d;
      if (p.y > H + 12 || p.y < -14 || p.x < -14 || p.x > W + 14) Object.assign(p, spawn(true), { x: kind === 'rain' ? Math.random() * (W + 200) : p.x < -14 ? W + 10 : p.x > W + 14 ? -10 : Math.random() * W });
      if (kind === 'rain') {
        x.globalAlpha = 0.28 * p.z;
        x.fillStyle = color;
        x.fillRect(p.x, p.y, 1, 14 * p.z);
      } else if (glowy) {
        const a = kind === 'motes' ? 0.5 + 0.5 * Math.sin(t + p.ph) : Math.max(0, Math.sin(t * 1.4 + p.ph * 2));
        if (a < 0.05) continue;
        x.globalAlpha = a * p.z;
        const r = p.s * 5;
        x.drawImage(sprite(), p.x - r, p.y - r, r * 2, r * 2);
      } else {
        x.globalAlpha = 0.85 * p.z;
        x.fillStyle = color;
        const flip = kind === 'petals' && Math.sin(t * 5 + p.ph) > 0;
        x.fillRect(p.x, p.y, flip ? p.s * 1.6 : p.s, flip ? p.s : p.s * 1.6);
      }
    }
    x.globalAlpha = 1;
  }

  $effect(() => {
    void kind;
    glow = null;
    size();
    const ro = new ResizeObserver(() => size());
    ro.observe(cv);
    return () => ro.disconnect();
  });
  $effect(() => {
    if (run && kind !== 'none') {
      last = 0;
      raf = requestAnimationFrame(frame);
    } else {
      cancelAnimationFrame(raf);
      cv?.getContext('2d')?.clearRect(0, 0, W, H);
    }
    return () => cancelAnimationFrame(raf);
  });
  onDestroy(() => {
    cancelAnimationFrame(raf);
    ps = [];
    if (cv) cv.width = 0;
    if (glow) glow.width = 0;
  });
</script>

<canvas bind:this={cv} aria-hidden="true"></canvas>

<style>
  canvas {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    pointer-events: none;
  }
</style>
