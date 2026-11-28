<script lang="ts">
  // «Кузня идей» — первый экран раздела «Создать»: портал из меди и патины, вокруг по орбите в перспективе плывут
  // объёмные предметы Genesis (рисуются кодом), снизу поднимаются искры. В хорроре — пепел, красный свет и дрожь.
  import { onMount } from 'svelte';
  import Item3D from './Item3D.svelte';
  import { perf } from '../state/perf.svelte';
  import type { Tex } from './types';

  let { horror = false, height = 360, items }: { horror?: boolean; height?: number; items?: { tex: Tex; kind: string; tier: number }[] } = $props();

  const DEFAULT: { tex: Tex; kind: string; tier: number }[] = [
    { tex: { shape: 'sword', color: '#5a6aa0', glow: true }, kind: 'sword', tier: 5 },
    { tex: { shape: 'potion', color: '#c8d8e8', liquid: '#6be0c4', glow: true }, kind: 'potion', tier: 3 },
    { tex: { shape: 'pickaxe', color: '#7fc8e8' }, kind: 'pickaxe', tier: 3 },
    { tex: { shape: 'egg', color: '#d0603a' }, kind: 'egg', tier: 2 },
    { tex: { shape: 'staff', color: '#7a5bd0', glow: true }, kind: 'staff', tier: 5 },
    { tex: { shape: 'chestplate', color: '#f2a36c' }, kind: 'chestplate', tier: 2 },
    { tex: { shape: 'skull', color: '#d8d2c8' }, kind: 'skull', tier: 4 },
    { tex: { shape: 'gem', color: '#6be0c4' }, kind: 'gem', tier: 4 },
  ];
  const HORROR: { tex: Tex; kind: string; tier: number }[] = [
    { tex: { shape: 'eye', color: '#e8e2d8', glow: true }, kind: 'eye', tier: 4 },
    { tex: { shape: 'skull', color: '#d8d2c8' }, kind: 'skull', tier: 4 },
    { tex: { shape: 'scythe', color: '#c8ccd6' }, kind: 'scythe', tier: 3 },
    { tex: { shape: 'staff', color: '#f0e0b0', glow: true }, kind: 'staff', tier: 2 },
    { tex: { shape: 'totem', color: '#5a2a2e' }, kind: 'totem', tier: 4 },
    { tex: { shape: 'potion', color: '#c8b8b8', liquid: '#8a1a2a', glow: true }, kind: 'potion', tier: 3 },
  ];
  const list = $derived(items ?? (horror ? HORROR : DEFAULT));

  let wrap: HTMLElement;
  let embers: HTMLCanvasElement;
  const slots: HTMLElement[] = [];

  onMount(() => {
    let raf = 0;
    const t0 = performance.now();
    type P = { x: number; y: number; vx: number; vy: number; life: number; max: number; s: number; hue: number };
    const ps: P[] = [];
    const frame = (now: number) => {
      const t = (now - t0) / 1000, k = perf.motion ? 1 : 0.4;
      const W = wrap.clientWidth, H = wrap.clientHeight;
      // орбита: эллипс в перспективе, дальние предметы меньше и тусклее
      const n = slots.length, R = Math.min(W * 0.34, 400), ry = H * 0.13;
      for (let i = 0; i < n; i++) {
        const el = slots[i];
        if (!el) continue;
        const a = (i / n) * Math.PI * 2 + t * 0.16 * k;
        const z = Math.sin(a), x = Math.cos(a) * R, y = z * ry - 10 + Math.sin(t * 0.9 + i) * 6;
        const sc = 0.6 + (z + 1) * 0.32;
        el.style.transform = `translate3d(${x}px, ${y}px, 0) scale(${sc})`;
        el.style.zIndex = String(z > 0 ? 3 : 1);
        el.style.opacity = String(0.35 + (z + 1) * 0.33);
        el.style.filter = z < 0 ? `blur(${(-z * 1.6).toFixed(1)}px) saturate(.7)` : '';
      }
      // искры / пепел
      const c = embers.getContext('2d');
      if (c) {
        const dpr = Math.min(2, devicePixelRatio || 1);
        if (embers.width !== W * dpr) { embers.width = W * dpr; embers.height = H * dpr; }
        c.setTransform(dpr, 0, 0, dpr, 0, 0);
        c.clearRect(0, 0, W, H);
        const want = perf.particles ? 70 : 26;
        while (ps.length < want) ps.push({ x: W / 2 + (Math.random() - 0.5) * W * 0.7, y: H + Math.random() * 40, vx: (Math.random() - 0.5) * 12, vy: -(18 + Math.random() * 46), life: 0, max: 3 + Math.random() * 5, s: 1 + Math.random() * 2.2, hue: Math.random() });
        c.globalCompositeOperation = 'lighter';
        for (let i = ps.length - 1; i >= 0; i--) {
          const p = ps[i];
          p.life += 0.016 * k;
          p.x += (p.vx + Math.sin(t * 1.3 + i) * 8) * 0.016 * k;
          p.y += p.vy * 0.016 * k * (horror ? 0.55 : 1);
          const f = 1 - p.life / p.max;
          if (f <= 0 || p.y < -10) { ps.splice(i, 1); continue; }
          const col = horror ? (p.hue < 0.75 ? `rgba(160,150,150,${0.5 * f})` : `rgba(255,40,50,${0.8 * f})`) : p.hue < 0.55 ? `rgba(242,163,108,${0.9 * f})` : p.hue < 0.85 ? `rgba(107,224,196,${0.8 * f})` : `rgba(183,156,255,${0.8 * f})`;
          c.fillStyle = col;
          c.fillRect(p.x, p.y, p.s, p.s);
        }
        c.globalCompositeOperation = 'source-over';
      }
      raf = requestAnimationFrame(frame);
    };
    raf = requestAnimationFrame(frame);
    return () => cancelAnimationFrame(raf);
  });
</script>

<div class="forge" class:horror bind:this={wrap} style:height="{height}px" aria-hidden="true">
  <div class="rays"></div>
  <div class="beam"></div>
  <div class="portal"><span class="ring r1"></span><span class="ring r2"></span><span class="core"></span></div>
  <canvas class="embers" bind:this={embers}></canvas>
  <div class="orbit">
    {#each list as it, i (i)}
      <div class="slot" bind:this={slots[i]}>
        <Item3D tex={it.tex} kind={it.kind} tier={it.tier} size={150} speed={0.6 + (i % 3) * 0.25} tilt={0.3} />
      </div>
    {/each}
  </div>
</div>

<style>
  .forge {
    position: relative;
    overflow: hidden;
    pointer-events: none;
    -webkit-mask-image: linear-gradient(180deg, transparent, #000 14%, #000 80%, transparent);
    mask-image: linear-gradient(180deg, transparent, #000 14%, #000 80%, transparent);
  }
  .rays {
    position: absolute;
    inset: -20% -10%;
    background:
      conic-gradient(from 200deg at 50% 62%, transparent 0deg, rgba(242, 163, 108, 0.1) 14deg, transparent 30deg, rgba(107, 224, 196, 0.08) 52deg, transparent 70deg, rgba(183, 156, 255, 0.08) 96deg, transparent 120deg, transparent 360deg);
    filter: blur(6px);
    animation: sway 18s ease-in-out infinite alternate;
  }
  .beam {
    position: absolute;
    left: 50%;
    bottom: 40%;
    width: 220px;
    height: 70%;
    transform: translateX(-50%);
    background: linear-gradient(0deg, rgba(255, 210, 173, 0.32), rgba(107, 224, 196, 0.12) 45%, transparent);
    -webkit-mask-image: radial-gradient(ellipse 50% 100% at 50% 100%, #000 30%, transparent 75%);
    mask-image: radial-gradient(ellipse 50% 100% at 50% 100%, #000 30%, transparent 75%);
    filter: blur(8px);
    animation: beamPulse 3.2s ease-in-out infinite;
  }
  .horror .beam {
    background: linear-gradient(0deg, rgba(255, 30, 50, 0.3), rgba(60, 0, 8, 0.2) 50%, transparent);
  }
  .portal {
    position: absolute;
    left: 50%;
    top: 58%;
    width: 320px;
    height: 320px;
    transform: translate(-50%, -50%) rotateX(68deg);
  }
  .ring {
    position: absolute;
    inset: 0;
    border-radius: 50%;
    background: conic-gradient(#f2a36c, #ffd2ad, #6be0c4, #b79cff, #f2a36c);
    -webkit-mask: radial-gradient(closest-side, transparent 78%, #000 80%, #000 88%, transparent 90%);
    mask: radial-gradient(closest-side, transparent 78%, #000 80%, #000 88%, transparent 90%);
    animation: spin 9s linear infinite;
    filter: drop-shadow(0 0 14px rgba(242, 163, 108, 0.6));
  }
  .r2 {
    inset: 22%;
    animation-duration: 6s;
    animation-direction: reverse;
    opacity: 0.7;
  }
  .core {
    position: absolute;
    inset: 10%;
    border-radius: 50%;
    background: radial-gradient(closest-side, rgba(255, 210, 173, 0.55), rgba(107, 224, 196, 0.2) 55%, transparent);
    animation: pulse 3.2s ease-in-out infinite;
  }
  .embers {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
  }
  .orbit {
    position: absolute;
    left: 50%;
    top: 50%;
  }
  .slot {
    position: absolute;
    left: -75px;
    top: -75px;
    will-change: transform;
  }
  /* хоррор: красная тьма, кольцо тлеет, всё чуть дрожит */
  .horror .rays {
    background: conic-gradient(from 200deg at 50% 62%, transparent 0deg, rgba(200, 20, 40, 0.14) 18deg, transparent 40deg, rgba(120, 10, 20, 0.12) 70deg, transparent 100deg, transparent 360deg);
  }
  .horror .ring {
    background: conic-gradient(#3a0a10, #ff2a3a, #2a0508, #8a1a2a, #3a0a10);
    filter: drop-shadow(0 0 18px rgba(255, 30, 50, 0.7));
    animation-duration: 16s;
  }
  .horror .core {
    background: radial-gradient(closest-side, rgba(255, 40, 50, 0.4), rgba(40, 0, 6, 0.5) 60%, transparent);
    animation: flick 4.7s steps(1) infinite;
  }
  @keyframes spin {
    to {
      transform: rotate(360deg);
    }
  }
  @keyframes pulse {
    50% {
      transform: scale(1.08);
      opacity: 0.75;
    }
  }
  @keyframes beamPulse {
    50% {
      opacity: 0.6;
    }
  }
  @keyframes sway {
    to {
      transform: rotate(8deg) scale(1.05);
    }
  }
  @keyframes flick {
    0%, 100% { opacity: 1; }
    41% { opacity: 0.35; }
    43% { opacity: 1; }
    77% { opacity: 0.55; }
    78% { opacity: 1; }
  }
</style>
