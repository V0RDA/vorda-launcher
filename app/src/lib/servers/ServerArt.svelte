<script lang="ts">
  // Обложка сервера VORDA без картинок: три слоя пиксельного рельефа из id сервера (logic.skyline), небо в цвет
  // сервера и искры. Слои сдвигаются при наведении на карточку (параллакс), искры летят вверх; при «уменьшить
  // движение» всё стоит. Рельеф детерминированный: одна и та же обложка у всех игроков.
  import { skyline } from './logic';

  let { seed, accent, embers = true, still = false }: { seed: string; accent: string; embers?: boolean; still?: boolean } = $props();

  const W = 64,
    H = 24;
  const layers = $derived(
    [0.9, 0.62, 0.35].map((rough, i) => {
      const cols = skyline(seed + ':' + i, W + 8, rough);
      const lift = [0.18, 0.36, 0.55][i];
      let d = `M0 ${H}`;
      cols.forEach((v, x) => {
        const y = Math.round(H - (v * (1 - lift) + lift * 0.35) * H * (0.55 + i * 0.12));
        d += ` V${y} H${x + 1}`;
      });
      return { d: d + ` V${H} Z`, i };
    }),
  );
  const sparks = $derived(
    skyline(seed + ':sparks', 14, 1).map((v, i) => ({ x: (i * 7.3 + v * 40) % 100, delay: (v * 9 + i * 1.7) % 9, dur: 6 + v * 5, size: v > 0.5 ? 3 : 2 })),
  );
</script>

<div class="art" class:still style="--a:{accent}" aria-hidden="true">
  <div class="sky"></div>
  <div class="sun"></div>
  {#each layers as l (l.i)}
    <svg class="layer l{l.i}" viewBox="0 0 {W} {H}" preserveAspectRatio="none" shape-rendering="crispEdges">
      <path d={l.d} />
    </svg>
  {/each}
  {#if embers && !still}
    <div class="sparks">
      {#each sparks as s, i (i)}
        <span style="left:{s.x}%;animation-delay:-{s.delay}s;animation-duration:{s.dur}s;width:{s.size}px;height:{s.size}px"></span>
      {/each}
    </div>
  {/if}
  <div class="shade"></div>
</div>

<style>
  .art {
    position: absolute;
    inset: 0;
    overflow: hidden;
    background: var(--bg-2);
    contain: paint;
  }
  .sky {
    position: absolute;
    inset: 0;
    background:
      radial-gradient(120% 90% at 78% 8%, color-mix(in srgb, var(--a) 46%, transparent), transparent 62%),
      linear-gradient(180deg, color-mix(in srgb, var(--a) 18%, var(--bg-2)) 0%, var(--bg-2) 78%);
  }
  .sun {
    position: absolute;
    right: 16%;
    top: 14%;
    width: 46px;
    height: 46px;
    background: color-mix(in srgb, var(--a) 70%, #fff 30%);
    box-shadow: 0 0 60px 18px color-mix(in srgb, var(--a) 40%, transparent);
    opacity: 0.85;
    image-rendering: pixelated;
  }
  .layer {
    position: absolute;
    left: -6%;
    width: 112%;
    bottom: 0;
    height: 100%;
    transition: transform 900ms var(--ease);
    will-change: transform;
  }
  .l0 path {
    fill: color-mix(in srgb, var(--a) 22%, #1b1d26);
  }
  .l1 path {
    fill: color-mix(in srgb, var(--a) 12%, #111219);
  }
  .l2 path {
    fill: #07080b;
  }
  :global(.hover-parallax:hover) .l0 {
    transform: translateX(-1.2%);
  }
  :global(.hover-parallax:hover) .l1 {
    transform: translateX(-2.4%);
  }
  :global(.hover-parallax:hover) .l2 {
    transform: translateX(-4%);
  }
  .sparks span {
    position: absolute;
    bottom: -4px;
    background: color-mix(in srgb, var(--a) 70%, #fff 30%);
    box-shadow: 0 0 6px color-mix(in srgb, var(--a) 80%, transparent);
    animation: rise linear infinite;
    opacity: 0;
  }
  @keyframes rise {
    0% {
      transform: translate(0, 0);
      opacity: 0;
    }
    12% {
      opacity: 0.9;
    }
    100% {
      transform: translate(18px, -240px);
      opacity: 0;
    }
  }
  .shade {
    position: absolute;
    inset: 0;
    background: linear-gradient(90deg, rgba(6, 7, 10, 0.94) 0%, rgba(6, 7, 10, 0.7) 38%, rgba(6, 7, 10, 0.08) 75%);
  }
  .still .layer {
    transition: none;
  }
  @media (prefers-reduced-motion: reduce) {
    .sparks {
      display: none;
    }
    .layer {
      transition: none;
    }
  }
</style>
