<script lang="ts">
  // Живая сцена (Patina OS → VORDA): обложка сборки, небо, солнце и лучи, дальний хребет,
  // холмы, пиксельный рельеф, туман и пылинки. Три слоя параллакса. Только transform/opacity.
  import type { Effect } from '../bridge/types';
  import { land, paletteFor, ridge, hash } from './palettes';
  import { perf } from '../state/perf.svelte';
  import { pointer } from '../state/pointer.svelte';

  // frozen — идёт игра: один статичный кадр, без анимаций и частиц (FPS игре)
  let { id, cover, effect = 'none', calm = false, frozen = false }: { id: string | null; cover: string | null; effect?: Effect; calm?: boolean; frozen?: boolean } = $props();

  const pal = $derived(paletteFor(id, effect));
  const L = $derived(land(pal));
  const far = $derived(ridge(pal.seed, 1600, 420, 32, 190, 360, 1));
  const hill = $derived(ridge(pal.seed + 4, 1600, 340, 24, 130, 320, 1.6));
  const live = $derived(perf.rich && perf.motion && !frozen);
  const par = $derived(perf.rich && perf.motion && !calm);
  const motes = $derived.by(() => {
    if (!live || calm) return [];
    const s = pal.seed;
    return Array.from({ length: perf.level === 'beauty' ? 28 : 16 }, (_, i) => ({
      left: hash(i, 11, s) % 100,
      bottom: 6 + (hash(i, 13, s) % 40),
      size: 2 + (hash(i, 17, s) % 3),
      dur: 8 + (hash(i, 19, s) % 9),
      delay: -((i * 1.7) % 9),
      dx: (hash(i, 23, s) % 90) - 45,
    }));
  });
  const stars = $derived.by(() => {
    if (!pal.sky.includes('#0') || pal.sunR > 80) return [];
    return Array.from({ length: 40 }, (_, i) => ({ l: hash(i, 7, pal.seed) % 100, t: hash(i, 9, pal.seed) % 50, d: 2 + (i % 5), dl: -(i % 7) }));
  });
  const tx = (k: number, ky: number) => (par ? `translate3d(${(-pointer.mx * k).toFixed(1)}px,${(-pointer.my * ky).toFixed(1)}px,0)` : 'none');
</script>

<div class="scene" class:calm class:still={!live} aria-hidden="true">
  {#key id}
    <div class="layer">
      <div class="sky" style:background={pal.sky}></div>
      {#if cover}
        <img class="cover" src={cover.replace('/thumb/', '/')} alt="" decoding="async" fetchpriority="high" />
      {/if}
      {#each stars as s, i (i)}
        <span class="star" style:left="{s.l}%" style:top="{s.t}%" style:animation-duration="{s.d}s" style:animation-delay="{s.dl}s"></span>
      {/each}
      <div class="p p1" style:transform={tx(12, 6)}>
        {#if pal.sunR && live}
          {#each [0, 1, 2] as k (k)}
            <span
              class="ray"
              style:left="{pal.sunX}%"
              style:top="{pal.sunY}%"
              style:width="{160 + k * 70}px"
              style:margin-left="-{80 + k * 35}px"
              style:transform="rotate({-22 + k * 20}deg)"
              style:background="linear-gradient(180deg,{pal.sun}{['30', '22', '18'][k]} 0%,transparent 65%)"
              style:animation-duration="{7 + k * 2}s"
              style:animation-delay="{-k * 2}s"
            ></span>
          {/each}
        {/if}
        {#if pal.sunR}
          <span class="sun" style:left="{pal.sunX}%" style:top="{pal.sunY}%" style:width="{pal.sunR}px" style:height="{pal.sunR}px" style:background={pal.sun} style:box-shadow="0 0 80px 26px {pal.sun}88, 0 0 240px 90px {pal.sun}2e"></span>
        {/if}
        <svg class="far" viewBox="0 0 1600 420" preserveAspectRatio="xMidYMax slice"><path d={far} fill={pal.far} /></svg>
      </div>
      <div class="fog back" style:--fog={pal.fog}></div>
      <div class="p p2" style:transform={tx(26, 10)}>
        <svg class="hill" viewBox="0 0 1600 340" preserveAspectRatio="xMidYMax slice"><path d={hill} fill={pal.hill} /></svg>
      </div>
      <div class="p p3" style:transform={tx(44, 14)}>
        <svg class="land" viewBox={L.vb} preserveAspectRatio="xMidYMax slice" shape-rendering="crispEdges">
          {#each L.paths as p (p.fill + p.d.length)}
            <path d={p.d} fill={p.fill} class:glow={p.glow} style:--g={p.fill} />
          {/each}
        </svg>
        {#each motes as m, i (i)}
          <span class="mote" style:left="{m.left}%" style:bottom="{m.bottom}%" style:width="{m.size}px" style:height="{m.size}px" style:background={pal.mote} style:box-shadow="0 0 8px {pal.mote}" style:--dx="{m.dx}px" style:animation-duration="{m.dur}s" style:animation-delay="{m.delay}s"></span>
        {/each}
      </div>
      <div class="fog front" style:--fog={pal.fog}></div>
    </div>
  {/key}
  <div class="vignette"></div>
</div>

<style>
  .scene {
    position: absolute;
    inset: 0;
    overflow: hidden;
    background: var(--bg);
    z-index: var(--z-scene);
  }
  .layer {
    position: absolute;
    inset: 0;
    animation: fadeIn 0.9s ease both;
  }
  .sky {
    position: absolute;
    inset: 0;
  }
  .cover {
    position: absolute;
    inset: -4%;
    width: 108%;
    height: 108%;
    object-fit: cover;
    opacity: 0.55;
    mix-blend-mode: luminosity;
    animation: ken 40s ease-in-out infinite alternate;
  }
  .still .cover {
    animation: none;
  }
  .p {
    position: absolute;
    inset: 0;
    transition: transform 1.2s var(--ease);
    will-change: transform;
  }
  .still .p {
    will-change: auto;
  }
  .star {
    position: absolute;
    width: 2px;
    height: 2px;
    background: #fff;
    opacity: 0.6;
    animation: tw 3s ease-in-out infinite;
  }
  .still .star {
    animation: none;
  }
  .ray {
    position: absolute;
    height: 150%;
    transform-origin: 50% 0;
    mix-blend-mode: screen;
    animation: ray 8s ease-in-out infinite;
  }
  .sun {
    position: absolute;
    border-radius: 50%;
    transform: translate(-50%, -50%);
  }
  .far,
  .hill,
  .land {
    position: absolute;
    left: -4%;
    width: 108%;
    bottom: 0;
  }
  .far {
    height: 430px;
    opacity: 0.85;
  }
  .hill {
    height: 330px;
  }
  .land {
    height: 230px;
  }
  .land .glow {
    filter: drop-shadow(0 0 5px var(--g));
  }
  .fog {
    position: absolute;
    left: 0;
    width: 200%;
    background:
      radial-gradient(ellipse 22% 55% at 15% 50%, var(--fog), transparent 70%),
      radial-gradient(ellipse 18% 45% at 45% 60%, var(--fog), transparent 70%),
      radial-gradient(ellipse 24% 50% at 78% 45%, var(--fog), transparent 70%);
    animation: fogm 90s linear infinite;
  }
  .fog.back {
    bottom: 150px;
    height: 200px;
  }
  .fog.front {
    bottom: -30px;
    height: 170px;
    opacity: 0.75;
    animation-duration: 60s;
    animation-direction: reverse;
  }
  .still .fog {
    animation: none;
  }
  .mote {
    position: absolute;
    opacity: 0;
    animation: mote 10s linear infinite;
  }
  .vignette {
    position: absolute;
    inset: 0;
    background:
      linear-gradient(90deg, rgba(6, 7, 10, 0.78) 0%, rgba(6, 7, 10, 0.25) 46%, rgba(6, 7, 10, 0) 70%),
      linear-gradient(180deg, rgba(6, 7, 10, 0.55) 0%, rgba(6, 7, 10, 0) 22%, rgba(6, 7, 10, 0) 58%, rgba(6, 7, 10, 0.88) 100%);
    transition: opacity var(--t-page) var(--ease);
  }
  .calm .vignette {
    background: rgba(6, 7, 10, 0.82);
  }
  @keyframes ken {
    from {
      transform: scale(1);
    }
    to {
      transform: scale(1.06) translate3d(-1%, 0, 0);
    }
  }
  @keyframes ray {
    0%,
    100% {
      opacity: 0.5;
    }
    50% {
      opacity: 1;
    }
  }
  @keyframes tw {
    0%,
    100% {
      opacity: 0.15;
    }
    50% {
      opacity: 1;
    }
  }
  @keyframes fogm {
    from {
      transform: translateX(0);
    }
    to {
      transform: translateX(-50%);
    }
  }
  @keyframes mote {
    0% {
      transform: translate(0, 0);
      opacity: 0;
    }
    15% {
      opacity: 1;
    }
    85% {
      opacity: 0.8;
    }
    100% {
      transform: translate(var(--dx), -380px);
      opacity: 0;
    }
  }
</style>
