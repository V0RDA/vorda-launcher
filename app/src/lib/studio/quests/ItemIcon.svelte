<!-- Иконка предмета из JAR мода или своя картинка (vorda_studio:textures/…). Пока грузится — серая клетка слота,
     иконки нет — та же клетка с буквой мода (или значок fallback). -->
<script lang="ts">
  import Icon from '$lib/icons/Icon.svelte';
  import type { IconName } from '$lib/icons/icons';
  import { iconOf, wantIcons } from './api';

  let {
    slug,
    id,
    size = 24,
    missing = false,
    fallback = '',
  }: { slug: string; id: string | null | undefined; size?: number; missing?: boolean; fallback?: IconName | '' } = $props();
  let tick = $state(0);

  $effect(() => {
    if (id) wantIcons(slug, [id], () => tick++);
  });

  const src = $derived.by(() => {
    void tick; // перечитать кэш, когда пришла пачка иконок
    return id ? iconOf(id) : null;
  });
  const letter = $derived(((id ?? '').replace(/^#/, '').split(':').pop() ?? '').charAt(0).toUpperCase());
</script>

{#if src}
  <img class="px" {src} width={size} height={size} alt="" draggable="false" />
{:else}
  <span class="slot" class:missing class:wait={src === undefined && !!id} style="width:{size}px;height:{size}px;font-size:{Math.round(size * 0.45)}px">
    {#if src === null || !id}
      {#if fallback}<Icon name={fallback} size={Math.round(size * 0.6)} />{:else}{letter}{/if}
    {/if}
  </span>
{/if}

<style>
  .px {
    image-rendering: pixelated;
    display: block;
    pointer-events: none;
  }
  /* клетка инвентаря Minecraft */
  .slot {
    display: grid;
    place-items: center;
    background: #8b8b8b;
    box-shadow:
      inset 2px 2px 0 #373737,
      inset -2px -2px 0 #fff;
    color: #3a3a3a;
    font-weight: 800;
    font-family: var(--f-mono);
    pointer-events: none;
    border-radius: 1px;
  }
  .slot.wait {
    animation: slot 1.2s ease-in-out infinite;
  }
  @keyframes slot {
    50% {
      background: #9a9a9a;
    }
  }
  @media (prefers-reduced-motion: reduce) {
    .slot.wait {
      animation: none;
    }
  }
  .slot.missing {
    background: #a06060;
    color: #fff;
  }
</style>
