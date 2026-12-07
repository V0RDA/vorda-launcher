<script lang="ts">
  // Студия: recipes — значок предмета: текстура из JAR (как в инвентаре), иначе первая буква. Тег помечен решёткой.
  import { useCtx } from './ctx.svelte';

  let { id, size = 32, count = 0, title = '' }: { id: string; size?: number; count?: number; title?: string } = $props();
  const c = useCtx();
  const src = $derived(c.icons[id]);
  const tag = $derived(id.startsWith('#'));
  const letter = $derived((c.name(id).replace(/^любой\s+/, '').split(/[:/]/).pop() ?? '?').charAt(0).toUpperCase());
</script>

<span class="item" class:istag={tag} style:--sz="{size}px" title={title || c.name(id)}>
  {#if src}
    <img {src} alt="" draggable="false" />
  {:else}
    <b>{letter}</b>
  {/if}
  {#if tag}<i>#</i>{/if}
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
    width: 100%;
    height: 100%;
    image-rendering: pixelated;
    object-fit: contain;
  }
  b {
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
  i {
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
