<script lang="ts">
  // Зимняя гирлянда под шапкой лаунчера (docs/ideas/winter-2026.md).
  // Огоньки мигают ступеньками (steps) — перерисовка пару раз в секунду, а не каждый кадр;
  // «Меньше движения», «Для слабых ПК» и сон гасят анимации глобально (base.css).
  let width = $state(typeof window !== 'undefined' ? window.innerWidth : 1390);
  const GAP = 46;
  const COLORS = ['#ff5d5d', '#ffd166', '#6be0a0', '#6cc4ff', '#ff8ad8'];
  const bulbs = $derived.by(() => {
    const n = Math.ceil(width / GAP) + 1;
    return Array.from({ length: n }, (_, i) => ({ x: i * GAP + GAP / 2, ci: i % COLORS.length, g: i % 3 }));
  });
  // провод провисает между крючками каждые два огонька
  const wire = $derived.by(() => {
    let d = 'M0 3';
    for (let x = 0; x < width + GAP * 2; x += GAP * 2) d += ` Q${x + GAP} 22 ${x + GAP * 2} 3`;
    return d;
  });
  // высота провода в точке x: квадратичная дуга 3 → 22 → 3 по каждому пролёту
  const sag = (x: number) => {
    const k = (x % (GAP * 2)) / (GAP * 2);
    return 3 + 38 * k * (1 - k);
  };
</script>

<svelte:window bind:innerWidth={width} />

<svg class="garland" width={width} height="30" viewBox="0 0 {width} 30" aria-hidden="true">
  <defs>
    {#each COLORS as c, i (c)}
      <radialGradient id="wg{i}">
        <stop offset="0" stop-color={c} stop-opacity="0.75" />
        <stop offset="1" stop-color={c} stop-opacity="0" />
      </radialGradient>
    {/each}
  </defs>
  <path d={wire} fill="none" stroke="rgba(20,28,24,0.85)" stroke-width="1.4" />
  {#each bulbs as b, i (i)}
    {@const y = sag(b.x) + 1}
    <g class="b g{b.g}">
      <circle cx={b.x} cy={y + 3} r="9" fill="url(#wg{b.ci})" />
      <rect x={b.x - 1.6} y={y - 2.5} width="3.2" height="2.6" rx="0.6" fill="#2a3330" />
      <ellipse cx={b.x} cy={y + 3} rx="2.6" ry="3.4" fill={COLORS[b.ci]} />
      <ellipse cx={b.x - 0.8} cy={y + 2} rx="0.8" ry="1.2" fill="#fff" opacity="0.7" />
    </g>
  {/each}
</svg>

<style>
  .garland {
    position: absolute;
    left: 0;
    top: calc(var(--top-h) - 12px);
    z-index: calc(var(--z-top) - 1);
    pointer-events: none;
    overflow: visible;
  }
  .b {
    animation: tw 2.4s steps(1, end) infinite;
  }
  .g1 {
    animation-delay: -0.8s;
  }
  .g2 {
    animation-delay: -1.6s;
  }
  @keyframes tw {
    0%,
    66% {
      opacity: 1;
    }
    67%,
    100% {
      opacity: 0.35;
    }
  }
</style>
