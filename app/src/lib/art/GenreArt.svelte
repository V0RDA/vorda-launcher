<script lang="ts">
  // Иллюстрация жанра кодом (art/genres.ts): небо, солнце или луна, изометрический кусок мира, свет, туман и одна
  // живая деталь. Анимации — только transform/opacity; при «меньше движения» и на слабой графике — статичный кадр.
  import { bounds, faces } from './voxel';
  import { sceneOf, type GenreArtId } from './genres';

  let { id, active = false }: { id: GenreArtId; active?: boolean } = $props();

  const W = 200, H = 125;
  const uid = Math.random().toString(36).slice(2, 8);
  const view = $derived.by(() => {
    const s = sceneOf(id);
    const [x0, y0, w, h] = bounds([...s.vox, ...(s.float ?? [])]);
    const k = Math.min((W * 0.8) / w, (H * 0.96) / h);
    return { s, k, tx: (W - w * k) / 2 - x0 * k, ty: (H - h * k) / 2 + 2 - y0 * k, base: faces(s.vox), float: faces(s.float ?? []) };
  });
</script>

<svg class="ga" class:active viewBox="0 0 {W} {H}" preserveAspectRatio="xMidYMid slice" aria-hidden="true">
  <defs>
    <linearGradient id="sky-{uid}" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0" stop-color={view.s.sky[0]} />
      <stop offset="1" stop-color={view.s.sky[1]} />
    </linearGradient>
    <radialGradient id="vig-{uid}" cx="0.5" cy="0.45" r="0.75">
      <stop offset="0.55" stop-color="#000" stop-opacity="0" />
      <stop offset="1" stop-color="#000" stop-opacity="0.55" />
    </radialGradient>
    <linearGradient id="fog-{uid}" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0" stop-color={view.s.fog ?? 'transparent'} stop-opacity="0" />
      <stop offset="1" stop-color={view.s.fog ?? 'transparent'} />
    </linearGradient>
    {#each view.s.glows ?? [] as g, i (i)}
      <radialGradient id="g{i}-{uid}">
        <stop offset="0" stop-color={g.color} />
        <stop offset="1" stop-color={g.color} stop-opacity="0" />
      </radialGradient>
    {/each}
    {#if view.s.orb}
      <radialGradient id="orb-{uid}">
        <stop offset="0.45" stop-color={view.s.orb[3]} />
        <stop offset="0.6" stop-color={view.s.orb[3]} stop-opacity="0.35" />
        <stop offset="1" stop-color={view.s.orb[3]} stop-opacity="0" />
      </radialGradient>
    {/if}
  </defs>

  <rect width={W} height={H} fill="url(#sky-{uid})" />
  {#each view.s.stars ?? [] as [x, y], i (i)}<rect class="star" {x} {y} width="1.3" height="1.3" fill="#fff" style:animation-delay="{i * 0.7}s" />{/each}
  {#if view.s.orb}<circle cx={view.s.orb[0]} cy={view.s.orb[1]} r={view.s.orb[2] * 2.2} fill="url(#orb-{uid})" />{/if}

  <g transform="translate({view.tx.toFixed(1)} {view.ty.toFixed(1)}) scale({view.k.toFixed(3)})">
    {#each view.base as f, i (i)}<polygon points={f.points} fill={f.fill} stroke={f.fill} stroke-width="0.4" stroke-linejoin="round" />{/each}
    {#if view.float.length}
      <g class="float">
        {#each view.float as f, i (i)}<polygon points={f.points} fill={f.fill} stroke={f.fill} stroke-width="0.4" stroke-linejoin="round" />{/each}
      </g>
    {/if}
    {#each view.s.glows ?? [] as g, i (i)}<circle class="glow" cx={g.x} cy={g.y} r={g.r} fill="url(#g{i}-{uid})" />{/each}
    {#each view.s.sparks ?? [] as p, i (i)}<rect class="spark" x={p.x} y={p.y} width={p.size ?? 1.8} height={p.size ?? 1.8} fill={p.color} style:animation-delay="{i * 0.45}s" />{/each}
  </g>

  {#if view.s.fog}<rect y={H * 0.55} width={W} height={H * 0.45} fill="url(#fog-{uid})" />{/if}
  <rect width={W} height={H} fill="url(#vig-{uid})" />
</svg>

<style>
  .ga {
    display: block;
    width: 100%;
    height: 100%;
  }
  .float {
    transform-box: fill-box;
    animation: bob 3.4s ease-in-out infinite;
  }
  .glow {
    transform-box: fill-box;
    transform-origin: center;
    animation: breathe 3.4s ease-in-out infinite;
  }
  .spark {
    animation: twinkle 2.6s ease-in-out infinite;
  }
  .star {
    animation: twinkle 3.8s ease-in-out infinite;
  }
  .active .float {
    animation-duration: 2.2s;
  }
  @keyframes bob {
    50% {
      transform: translateY(-3px);
    }
  }
  @keyframes breathe {
    50% {
      opacity: 0.7;
      transform: scale(0.9);
    }
  }
  @keyframes twinkle {
    50% {
      opacity: 0.25;
    }
  }
  @media (prefers-reduced-motion: reduce) {
    .float,
    .glow,
    .spark,
    .star {
      animation: none;
    }
  }
  :global(:root[data-gfx='low']) .ga :is(.float, .glow, .spark, .star) {
    animation: none;
  }
</style>
