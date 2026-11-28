<script lang="ts">
  // Медаль-значок пиксель-артом (lib/profile/badges.ts): один <path> на цвет, без сглаживания.
  // Не полученный — серый и тусклый. Редкость: rare — мягкое свечение; epic — свечение и блик, пробегающий по медали;
  // legendary — то же чаще и с мерцающими искрами. Слабый ПК (perf.rich = false) — без анимации.
  import { badgePixels, type BadgeDef, type Rarity } from './badges';
  import { perf } from '../state/perf.svelte';

  let { def, got = true, size = 48, rarity = 'common' }: { def: BadgeDef; got?: boolean; size?: number; rarity?: Rarity } = $props();
  const uid = $props.id();

  const paths = $derived.by(() => {
    const by = new Map<string, string>();
    for (const [x, y, c] of badgePixels(def.art)) by.set(c, (by.get(c) ?? '') + `M${x} ${y}h1v1h-1z`);
    return [...by];
  });
  const shine = $derived(got && (rarity === 'epic' || rarity === 'legendary'));
</script>

<svg class="bd r-{rarity}" class:off={!got} class:live={perf.rich} width={size} height={size} viewBox="0 0 16 16" shape-rendering="crispEdges" style:--glow={def.art.frame[0]} aria-hidden="true">
  {#each paths as [fill, d] (fill)}<path {fill} {d} />{/each}
  {#if shine}
    <defs><clipPath id="oct-{uid}"><path d="M3 0H13L16 3V13L13 16H3L0 13V3Z" /></clipPath></defs>
    <g clip-path="url(#oct-{uid})"><rect class="shine" x="-6" y="-2" width="3" height="20" fill="#fff" opacity="0.35" /></g>
    {#if rarity === 'legendary'}
      <rect class="spark s1" x="2" y="4" width="1" height="1" fill="#fff" />
      <rect class="spark s2" x="13" y="11" width="1" height="1" fill="#fff" />
      <rect class="spark s3" x="12" y="2" width="1" height="1" fill="#fff" />
    {/if}
  {/if}
</svg>

<style>
  .bd {
    display: block;
    flex: none;
    overflow: visible;
  }
  .r-rare {
    filter: drop-shadow(0 0 4px color-mix(in srgb, var(--glow) 30%, transparent));
  }
  .r-epic,
  .r-legendary {
    filter: drop-shadow(0 0 7px color-mix(in srgb, var(--glow) 45%, transparent));
  }
  .bd.off {
    filter: grayscale(1) brightness(0.55);
    opacity: 0.55;
  }
  .shine {
    transform: translateX(0) skewX(-20deg);
  }
  .spark {
    opacity: 0;
  }
  .live .shine {
    animation: sweep 4.2s ease-in-out infinite;
  }
  .live.r-legendary .shine {
    animation-duration: 2.8s;
  }
  .live .spark {
    animation: twinkle 2.4s ease-in-out infinite;
  }
  .live .s2 {
    animation-delay: 0.8s;
  }
  .live .s3 {
    animation-delay: 1.6s;
  }
  @keyframes sweep {
    0%,
    55% {
      transform: translateX(0) skewX(-20deg);
    }
    100% {
      transform: translateX(28px) skewX(-20deg);
    }
  }
  @keyframes twinkle {
    0%,
    100% {
      opacity: 0;
    }
    50% {
      opacity: 0.9;
    }
  }
  /* «Уменьшить движение» — спокойнее, но не выключено */
  @media (prefers-reduced-motion: reduce) {
    .live .shine {
      animation-duration: 7s;
    }
    .live .spark {
      animation-duration: 4s;
    }
  }
</style>
