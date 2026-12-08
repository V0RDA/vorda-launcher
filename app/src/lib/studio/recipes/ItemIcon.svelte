<script lang="ts">
  // Студия: recipes — значок предмета: текстура из JAR (блоки — кубиком, как в инвентаре). Пока грузится — серая
  // клетка слота с лёгкой пульсацией; иконки у предмета правда нет — силуэт по виду (кирка, броня, блок) или буква.
  // Тег помечен решёткой.
  import Icon from '$lib/icons/Icon.svelte';
  import { useCtx } from './ctx.svelte';
  import { silhouette } from './logic';

  let { id, size = 32, count = 0, title = '' }: { id: string; size?: number; count?: number; title?: string } = $props();
  const c = useCtx();
  const src = $derived(c.icons[id]);
  const none = $derived(!src && !!c.missing[id]);
  const tag = $derived(id.startsWith('#'));
  const sil = $derived(tag ? '' : silhouette(id));
  const letter = $derived((c.name(id).replace(/^любой\s+/, '').split(/[:/]/).pop() ?? '?').charAt(0).toUpperCase());
  let shown = $state(false);
  let el: HTMLSpanElement | undefined = $state();

  // значок попал на экран — спросить иконку первой очередью
  $effect(() => {
    if (!el || !id || src || none) return;
    return c.watch(el, id);
  });
  $effect(() => {
    void src;
    shown = false;
  });
</script>

<span bind:this={el} class="item" class:istag={tag} style:--sz="{size}px" title={title || c.name(id)}>
  {#if src}
    {#if !shown}<i class="slot"></i>{/if}
    <img {src} alt="" draggable="false" class:on={shown} onload={() => (shown = true)} />
  {:else if none}
    <b>{#if sil}<Icon name={sil} size={Math.round(size * 0.58)} />{:else}{letter}{/if}</b>
  {:else}
    <i class="slot wait"></i>
  {/if}
  {#if tag}<i class="hash">#</i>{/if}
  {#if count > 1}<em>{count}</em>{/if}
</span>

<style>
  .item {
    position: relative;
    width: var(--sz);
    height: var(--sz);
    display: inline-grid;
    place-items: center;
    flex: none;
  }
  img {
    grid-area: 1 / 1;
    width: 100%;
    height: 100%;
    image-rendering: pixelated;
    object-fit: contain;
    opacity: 0;
  }
  img.on {
    opacity: 1;
  }
  .slot {
    grid-area: 1 / 1;
    width: 82%;
    height: 82%;
    border-radius: 3px;
    background: rgba(139, 139, 139, 0.32);
    box-shadow:
      inset 1px 1px 0 rgba(0, 0, 0, 0.18),
      inset -1px -1px 0 rgba(255, 255, 255, 0.12);
  }
  .slot.wait {
    animation: slot-pulse 1.4s ease-in-out infinite;
  }
  @keyframes slot-pulse {
    50% {
      opacity: 0.55;
    }
  }
  @media (prefers-reduced-motion: reduce) {
    .slot.wait {
      animation: none;
    }
  }
  b {
    grid-area: 1 / 1;
    width: 100%;
    height: 100%;
    display: grid;
    place-items: center;
    border-radius: 6px;
    background: var(--fill-2);
    color: var(--ink-3);
    font-size: calc(var(--sz) * 0.45);
    font-weight: 800;
  }
  .hash {
    position: absolute;
    left: -3px;
    top: -4px;
    font-style: normal;
    font-size: 11px;
    font-weight: 900;
    color: var(--ac);
  }
  em {
    position: absolute;
    right: -2px;
    bottom: -3px;
    font-style: normal;
    font-family: var(--f-game, var(--f-mono));
    font-size: calc(var(--sz) * 0.36);
    font-weight: 700;
    color: #fff;
    text-shadow: 1px 1px 0 #3f3f3f;
  }
</style>
