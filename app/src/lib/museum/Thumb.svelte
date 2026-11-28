<script lang="ts">
  // Превью постройки: рисуется, когда карточка показалась на экране (одна очередь на всё приложение).
  import Icon from '../icons/Icon.svelte';
  import { thumbnail } from './thumbs';
  import type { Build } from './vmus';
  import type { Look } from './api';

  let { key, load, alt = '' }: { key: string; load: () => Promise<{ build: Build; look: Look }>; alt?: string } = $props();
  let src = $state<string | null>(null);
  let failed = $state(false);
  let el: HTMLElement;
  let shown = '';

  $effect(() => {
    const k = key;
    // Та же постройка (лента обновилась) — картинку не сбрасываем, чтобы не мигала.
    if (k !== shown) {
      src = null;
      failed = false;
      shown = k;
    }
    let alive = true;
    const io = new IntersectionObserver((list) => {
      if (!list.some((e) => e.isIntersecting)) return;
      io.disconnect();
      load()
        .then(({ build, look }) => thumbnail(k, build, look))
        .then((u) => alive && (src = u))
        .catch(() => alive && (failed = true));
    });
    io.observe(el);
    return () => {
      alive = false;
      io.disconnect();
    };
  });
</script>

<span class="th" bind:this={el}>
  {#if src}<img {src} {alt} width="320" height="200" />{:else if failed}<Icon name="alert" size={20} />{:else}<Icon name="cube" size={22} />{/if}
</span>

<style>
  .th {
    display: grid;
    place-items: center;
    width: 100%;
    aspect-ratio: 16 / 10;
    background: linear-gradient(180deg, #8ec8ff33, #3d7fd022);
    color: var(--ink-3);
    overflow: hidden;
  }
  img {
    width: 100%;
    height: 100%;
    object-fit: cover;
    display: block;
  }
</style>
