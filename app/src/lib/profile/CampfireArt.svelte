<script lang="ts">
  // Костёр «Костра» — рисунок кодом (SVG): каменное кольцо, два скрещённых полена с корой и тлеющими срезами,
  // пламя из трёх слоёв языков (жар → оранжевый → красный край), свечение на земле и искры.
  // Состояние меняет картинку: lit — полный огонь; waiting — огонь пониже; smolder — низкие языки и угли;
  // out — обугленные поленья и дымок; new — поленья сложены, огня ещё нет. still (слабый ПК) — без анимации.
  import type { FireState } from './campfire';

  let { state, still = false, size = 120 }: { state: FireState; still?: boolean; size?: number } = $props();
  const uid = $props.id();
  const H: Record<FireState, number> = { lit: 1, waiting: 0.78, smolder: 0.42, out: 0, new: 0 };
  const h = $derived(H[state]);
  const burning = $derived(h > 0);
  // Язык пламени: основание в (0,0), вершина вверх, чуть изогнут — у каждого слоя свой масштаб и ритм
  const TONGUE = 'M-13 0C-18-12-10-22-6-32C-3-40 1-45-1-58C8-48 16-36 16-20C16-8 10 0 1 2C-5 2-11 1-13 0Z';
  const SIDE = 'M-7 0C-10-8-5-15-2-22C0-27 2-30 1-38C6-31 10-22 9-12C9-5 5 0 0 1C-3 1-6 1-7 0Z';
  const sparks = [
    { x: -6, d: 0, t: 1.9, dx: -8 },
    { x: 4, d: 0.5, t: 2.3, dx: 6 },
    { x: -2, d: 1.1, t: 1.7, dx: -3 },
    { x: 8, d: 1.6, t: 2.6, dx: 10 },
    { x: -10, d: 2.1, t: 2.1, dx: -12 },
    { x: 1, d: 0.9, t: 2.8, dx: 2 },
  ];
  // Камни кольца: задние (за поленьями) и передние
  const BACK = [
    [-36, -4, 7, 4.5],
    [-22, -10, 8, 4.5],
    [-6, -13, 7, 4],
    [9, -13, 8, 4.5],
    [24, -10, 7, 4.5],
    [37, -4, 6.5, 4.5],
  ];
  const FRONT = [
    [-42, 3, 7, 5],
    [-29, 8, 8.5, 5.5],
    [-13, 11, 8, 5],
    [3, 12, 9, 5.5],
    [19, 11, 8, 5],
    [33, 7, 8.5, 5.5],
    [43, 1, 6, 4.5],
  ];
</script>

<svg class="cf s-{state}" class:still width={size} height={size} viewBox="0 0 120 120" aria-hidden="true">
  <defs>
    <radialGradient id="glow-{uid}" cx="50%" cy="50%" r="50%">
      <stop offset="0" stop-color="#ffb347" stop-opacity="0.75" />
      <stop offset="0.45" stop-color="#ff6a2b" stop-opacity="0.28" />
      <stop offset="1" stop-color="#ff4b2e" stop-opacity="0" />
    </radialGradient>
    <linearGradient id="outer-{uid}" x1="0" y1="1" x2="0" y2="0">
      <stop offset="0" stop-color="#ff3d1f" />
      <stop offset="0.55" stop-color="#ff6a1f" />
      <stop offset="1" stop-color="#ff9a3c" stop-opacity="0.85" />
    </linearGradient>
    <linearGradient id="mid-{uid}" x1="0" y1="1" x2="0" y2="0">
      <stop offset="0" stop-color="#ff8a2a" />
      <stop offset="0.6" stop-color="#ffb347" />
      <stop offset="1" stop-color="#ffd36b" />
    </linearGradient>
    <linearGradient id="core-{uid}" x1="0" y1="1" x2="0" y2="0">
      <stop offset="0" stop-color="#ffe9a8" />
      <stop offset="1" stop-color="#fffbe8" />
    </linearGradient>
    <linearGradient id="bark-{uid}" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0" stop-color="#8a5a36" />
      <stop offset="0.5" stop-color="#5e3a22" />
      <stop offset="1" stop-color="#3a2314" />
    </linearGradient>
    <radialGradient id="cut-{uid}" cx="50%" cy="50%" r="50%">
      <stop offset="0" stop-color="#e8b878" />
      <stop offset="0.55" stop-color="#b9824a" />
      <stop offset="1" stop-color="#7a4f2c" />
    </radialGradient>
    <radialGradient id="stone-{uid}" cx="38%" cy="28%" r="75%">
      <stop offset="0" stop-color="#6f747d" />
      <stop offset="0.6" stop-color="#43474f" />
      <stop offset="1" stop-color="#25272d" />
    </radialGradient>
    <filter id="soft-{uid}" x="-50%" y="-50%" width="200%" height="200%"><feGaussianBlur stdDeviation="3" /></filter>
    <filter id="smoke-{uid}" x="-100%" y="-100%" width="300%" height="300%"><feGaussianBlur stdDeviation="2.4" /></filter>
  </defs>

  <!-- свет на земле -->
  <ellipse class="ground" cx="60" cy="98" rx="52" ry="12" fill="url(#glow-{uid})" opacity={burning ? 0.55 + h * 0.45 : 0} />
  <ellipse cx="60" cy="99" rx="38" ry="6" fill="#000" opacity="0.35" />

  <g transform="translate(60 96)">
    <!-- задние камни -->
    {#each BACK as [x, y, rx, ry], k (k)}
      <ellipse cx={x} cy={y} {rx} {ry} fill="url(#stone-{uid})" />
      <ellipse cx={x - rx * 0.2} cy={y - ry * 0.45} rx={rx * 0.55} ry={ry * 0.28} fill={burning ? '#ffb36b' : '#a7adb8'} opacity={burning ? 0.35 * h + 0.1 : 0.25} />
    {/each}

    <!-- поленья крест-накрест -->
    <g class="logs">
      <g transform="rotate(-16)">
        <rect x="-38" y="-14" width="76" height="13" rx="6" fill="url(#bark-{uid})" />
        <path d="M-30 -11h14M-6 -10h18M20 -11h10M-24 -5h12M6 -4h16" stroke="#2c1a0f" stroke-width="1.2" stroke-linecap="round" opacity="0.7" />
        <ellipse cx="38" cy="-7.5" rx="3.4" ry="6.5" fill="url(#cut-{uid})" />
        <ellipse class="ember" cx="38" cy="-7.5" rx="3.4" ry="6.5" fill="none" stroke="#ff7a2e" stroke-width="1.2" opacity={burning ? 0.9 : state === 'out' ? 0.25 : 0} />
      </g>
      <g transform="rotate(16)">
        <rect x="-38" y="-14" width="76" height="13" rx="6" fill="url(#bark-{uid})" />
        <path d="M-28 -11h12M-4 -10h16M18 -11h12M-20 -5h14M8 -4h12" stroke="#2c1a0f" stroke-width="1.2" stroke-linecap="round" opacity="0.7" />
        <ellipse cx="-38" cy="-7.5" rx="3.4" ry="6.5" fill="url(#cut-{uid})" />
        <ellipse class="ember" cx="-38" cy="-7.5" rx="3.4" ry="6.5" fill="none" stroke="#ff7a2e" stroke-width="1.2" opacity={burning ? 0.9 : state === 'out' ? 0.25 : 0} />
      </g>
      <!-- угли в середине -->
      <ellipse class="coals" cx="0" cy="-8" rx="14" ry="4.5" fill={burning ? '#ff5a1f' : state === 'out' ? '#4a2a1a' : '#2a1a10'} />
      {#if burning}<ellipse class="coals hot" cx="0" cy="-9" rx="8" ry="2.4" fill="#ffd36b" />{/if}
    </g>

    {#if burning}
      <!-- пламя -->
      <g transform="translate(0 -10) scale({h})">
        <circle class="halo" cx="0" cy="-26" r="26" fill="#ff7a2e" opacity="0.35" filter="url(#soft-{uid})" />
        <!-- мягкое свечение вокруг языков -->
        <g class="t t3 bloom" filter="url(#soft-{uid})" opacity="0.7"><path d={TONGUE} fill="#ff6a1f" /></g>
        <g class="t t1" transform="translate(-11 0) scale(-0.95 0.95)"><path d={SIDE} fill="url(#outer-{uid})" /></g>
        <g class="t t2" transform="translate(12 0) scale(1 0.9)"><path d={SIDE} fill="url(#outer-{uid})" /></g>
        <g class="t t3"><path d={TONGUE} fill="url(#outer-{uid})" /></g>
        <g class="t t4 lum" transform="translate(1 0) scale(0.72)"><path d={TONGUE} fill="url(#mid-{uid})" /></g>
        <g class="t t5 lum" transform="translate(-6 0) scale(-0.5 0.62)"><path d={SIDE} fill="url(#mid-{uid})" /></g>
        <g class="t t6 lum" transform="translate(1 1) scale(0.42 0.46)"><path d={TONGUE} fill="url(#core-{uid})" /></g>
      </g>
      <!-- искры -->
      {#if state !== 'smolder'}
        {#each sparks as p, k (k)}
          <circle class="spark" cx={p.x} cy="-30" r="1.1" fill="#ffd36b" style:--d="{p.d}s" style:--t="{p.t}s" style:--dx="{p.dx}px" />
        {/each}
      {/if}
    {:else if state === 'out'}
      <!-- дымок над погасшим костром -->
      {#each [0, 1, 2] as k (k)}
        <circle class="smoke" cx={-4 + k * 4} cy="-16" r={4 + k} fill="#9aa1ad" filter="url(#smoke-{uid})" style:--d="{k * 1.1}s" />
      {/each}
    {/if}

    <!-- передние камни -->
    {#each FRONT as [x, y, rx, ry], k (k)}
      <ellipse cx={x} cy={y} {rx} {ry} fill="url(#stone-{uid})" />
      <ellipse cx={x - rx * 0.2} cy={y - ry * 0.45} rx={rx * 0.55} ry={ry * 0.28} fill={burning ? '#ffc58a' : '#a7adb8'} opacity={burning ? 0.45 * h + 0.1 : 0.25} />
    {/each}
  </g>
</svg>

<style>
  .cf {
    display: block;
    overflow: visible;
  }
  .s-lit {
    filter: drop-shadow(0 0 14px rgba(255, 120, 40, 0.45));
  }
  .s-waiting {
    filter: drop-shadow(0 0 10px rgba(255, 120, 40, 0.3));
  }
  .s-out .logs,
  .s-new .logs {
    filter: saturate(0.5) brightness(0.75);
  }
  .s-out .logs {
    filter: grayscale(0.6) brightness(0.55);
  }
  .t {
    transform-box: fill-box;
  }
  /* светящиеся середины пламени складываются с краем, как свет */
  .lum {
    mix-blend-mode: screen;
  }
  .bloom path {
    animation-duration: 1.1s;
  }
  .t path {
    transform-box: fill-box;
    transform-origin: 50% 100%;
    animation: lick 1.1s ease-in-out infinite;
  }
  .t2 path {
    animation-duration: 0.95s;
    animation-delay: -0.3s;
  }
  .t1 path {
    animation-duration: 1.25s;
    animation-delay: -0.6s;
  }
  .t4 path {
    animation-duration: 0.8s;
    animation-delay: -0.2s;
  }
  .t5 path {
    animation-duration: 0.9s;
    animation-delay: -0.45s;
  }
  .t6 path {
    animation: core 0.6s ease-in-out infinite;
  }
  @keyframes lick {
    0%,
    100% {
      transform: scale(1, 1) skewX(0deg);
    }
    25% {
      transform: scale(0.93, 1.09) skewX(-5deg);
    }
    50% {
      transform: scale(1.05, 0.9) skewX(3deg);
    }
    75% {
      transform: scale(0.96, 1.06) skewX(-2deg);
    }
  }
  @keyframes core {
    0%,
    100% {
      transform: scale(1, 1);
    }
    50% {
      transform: scale(0.9, 1.12);
    }
  }
  .halo,
  .ground {
    animation: breathe 2.2s ease-in-out infinite;
  }
  @keyframes breathe {
    50% {
      opacity: 0.55;
    }
  }
  .hot,
  .ember {
    animation: glow 1.6s ease-in-out infinite;
  }
  @keyframes glow {
    50% {
      opacity: 0.45;
    }
  }
  .spark {
    opacity: 0;
    animation: rise var(--t) ease-out infinite;
    animation-delay: var(--d);
  }
  @keyframes rise {
    0% {
      opacity: 0;
      transform: translate(0, 0);
    }
    12% {
      opacity: 1;
    }
    100% {
      opacity: 0;
      transform: translate(var(--dx), -46px);
    }
  }
  .smoke {
    opacity: 0;
    animation: smoke 3.3s ease-out infinite;
    animation-delay: var(--d);
  }
  @keyframes smoke {
    0% {
      opacity: 0;
      transform: translate(0, 0) scale(0.6);
    }
    25% {
      opacity: 0.45;
    }
    100% {
      opacity: 0;
      transform: translate(6px, -40px) scale(1.8);
    }
  }
  /* слабый ПК — картинка без движения */
  .still :is(.t path, .halo, .ground, .hot, .ember, .spark, .smoke) {
    animation: none;
  }
  .still .spark,
  .still .smoke {
    opacity: 0;
  }
  /* «Уменьшить движение» — спокойнее, но огонь живой */
  @media (prefers-reduced-motion: reduce) {
    .t path {
      animation-duration: 2.4s;
    }
    .t6 path {
      animation-duration: 1.8s;
    }
    .spark {
      animation-duration: 4s;
    }
  }
</style>
