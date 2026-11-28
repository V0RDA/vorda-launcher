<script lang="ts">
  // Гибкое тело манекена (риг мода Nexus 1.3+): живот, грудь, голова; плечо, предплечье, кисть-варежка ×2;
  // бедро, голень, стопа ×2. Позы ставит Mannequin через data-fb (poseCss из flex.ts) — здесь только разметка.
  // Вещи едут на костях, как в игре: шапки на голове, плащ и крылья на груди, наручи на плечах, штаны на бёдрах.
  import type { Snippet } from 'svelte';
  import { BONES, pieceView, pieces, poseCss, type FB } from './flex';

  let {
    skin,
    slim = false,
    px,
    hideHat = false,
    head,
    chest,
    limb,
    grip,
  }: {
    skin: string;
    slim?: boolean;
    px: number;
    /** объёмная причёска Skin+: второй слой головы («шапка» скина) не рисуется */
    hideHat?: boolean;
    /** вещи головы — в системе ванильной головы (от шеи) */
    head?: Snippet;
    /** вещи туловища — в системе ванильного тела (от шеи) */
    chest?: Snippet;
    /** вещи руки или ноги — в системе ванильной части (от плеча или таза) */
    limb?: Snippet<['armR' | 'armL' | 'legR' | 'legL']>;
    /** предмет в кисти (танцы с предметом) — в системе кисти */
    grip?: Snippet<['armR' | 'armL']>;
  } = $props();

  const views = $derived(
    Object.fromEntries(
      BONES.map((b) => [
        b,
        pieces(b, slim).map((pc) => ({ pc, base: pieceView(pc, px), over: pc.over ? pieceView(pc, px, true) : null })),
      ]),
    ) as Record<FB, { pc: ReturnType<typeof pieces>[number]; base: ReturnType<typeof pieceView>; over: ReturnType<typeof pieceView> | null }[]>,
  );
  // поза покоя — до первого кадра клипа тело стоит ровно, а не схлопнуто в точку
  const rest = $derived(poseCss({}, px, slim));
</script>

{#snippet blocks(b: FB)}
  {#each views[b] as v, i (i)}
    {#if v.pc.fb}
      <span class="fb-b" data-fb={v.pc.fb} style:transform={rest[v.pc.fb]}>
        <span class="fb-p" style={v.base.style}>
          {#each v.base.faces as f (f.name)}<span class="fb-f" style={f.style}></span>{/each}
        </span>
      </span>
    {:else}
      <span class="fb-p" style={v.base.style}>
        {#each v.base.faces as f (f.name)}<span class="fb-f" style={f.style}></span>{/each}
      </span>
      {#if v.over && !(hideHat && b === 'head')}
        <span class="fb-p" style={v.over.style}>
          {#each v.over.faces as f (f.name)}<span class="fb-f" style={f.style}></span>{/each}
        </span>
      {/if}
    {/if}
  {/each}
{/snippet}

{#snippet bone(b: FB, children?: Snippet)}
  <span class="fb-b" data-fb={b} style:transform={rest[b]}>
    {@render blocks(b)}
    {@render children?.()}
  </span>
{/snippet}

{#snippet arm(side: 'right' | 'left')}
  {#snippet held()}{@render grip?.(side === 'right' ? 'armR' : 'armL')}{/snippet}
  {#snippet hand()}{@render bone(`${side}Hand` as FB, held)}{/snippet}
  {#snippet fore()}{@render bone(`${side}Forearm` as FB, hand)}{/snippet}
  {#snippet upper()}
    {@render fore()}
    <!-- ванильная рука висит от той же точки, что и плечо гибкой -->
    {@render limb?.(side === 'right' ? 'armR' : 'armL')}
  {/snippet}
  {@render bone(`${side}Arm` as FB, upper)}
{/snippet}

{#snippet leg(side: 'right' | 'left')}
  {#snippet foot()}{@render bone(`${side}Foot` as FB)}{/snippet}
  {#snippet shin()}{@render bone(`${side}Shin` as FB, foot)}{/snippet}
  {#snippet thigh()}
    {@render shin()}
    {@render limb?.(side === 'right' ? 'legR' : 'legL')}
  {/snippet}
  {@render bone(`${side}Leg` as FB, thigh)}
{/snippet}

{#snippet headKids()}{@render head?.()}{/snippet}
{#snippet chestKids()}
  <!-- система ванильного тела: от шеи, на 6 px выше точки поворота груди -->
  <span class="fb-b" style:transform="translate3d(0,{-6 * px}px,0)">{@render chest?.()}</span>
  {@render bone('head', headKids)}
  {@render arm('right')}
  {@render arm('left')}
{/snippet}
{#snippet bellyKids()}{@render bone('chest', chestKids)}{/snippet}

<span class="fb-root" data-fb="root" style:--skin={`url("${skin}")`} style:top="{8 * px}px" style:transform={rest.root}>
  {@render bone('belly', bellyKids)}
  {@render leg('right')}
  {@render leg('left')}
</span>

<style>
  .fb-root {
    left: 50%;
  }
  .fb-root,
  .fb-b,
  .fb-p {
    position: absolute;
    transform-style: preserve-3d;
  }
  .fb-b {
    left: 0;
    top: 0;
  }
  .fb-p {
    left: 0;
    top: 0;
  }
  .fb-f {
    position: absolute;
    background-image: var(--skin);
    image-rendering: pixelated;
    background-repeat: no-repeat;
    backface-visibility: hidden;
  }
</style>
