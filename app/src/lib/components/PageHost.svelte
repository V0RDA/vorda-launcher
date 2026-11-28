<script lang="ts">
  // Хост разделов с переходом «общая ось» (ТЗ §3): уходящий слой −16 px и в прозрачность,
  // входящий из +24 px. При возврате назад — зеркально.
  import type { Component } from 'svelte';
  import { router } from '../state/router.svelte';
  import { cached, loadPage } from '../pages';
  import { perf } from '../state/perf.svelte';

  let comp = $state<Component<Record<string, never>> | null>(cached(router.route.name));
  let shownKey = $state(router.key);
  let loading = $state(false);

  $effect(() => {
    const name = router.route.name;
    const key = router.key;
    const c = cached(name);
    if (c) {
      comp = c;
      shownKey = key;
      return;
    }
    loading = true;
    loadPage(name).then((m) => {
      if (router.key !== key) return;
      comp = m;
      shownKey = key;
      loading = false;
    });
  });

  function axisOut(_: Element) {
    const d = router.dir;
    return { duration: perf.motion ? 220 : 0, css: (t: number) => `opacity:${t};transform:translate3d(${(1 - t) * -16 * d}px,0,0)` };
  }
  function axisIn(_: Element) {
    const d = router.dir;
    const ease = (t: number) => 1 - Math.pow(1 - t, 4);
    return { duration: perf.motion ? 380 : 0, delay: perf.motion ? 60 : 0, easing: ease, css: (t: number) => `opacity:${t};transform:translate3d(${(1 - t) * 24 * d}px,0,0)` };
  }
</script>

<main class="host" aria-busy={loading}>
  {#key shownKey}
    <div class="page" in:axisIn out:axisOut>
      {#if comp}
        {@const C = comp}
        <C />
      {/if}
    </div>
  {/key}
  {#if loading}<div class="loading" aria-label="Загрузка раздела"><span class="spin"></span></div>{/if}
</main>

<style>
  .host {
    position: relative;
    flex: 1;
    min-height: 0;
    overflow: hidden;
  }
  .page {
    position: absolute;
    inset: 0;
    display: flex;
    flex-direction: column;
    overflow: hidden;
  }
  .loading {
    position: absolute;
    inset: 0;
    display: grid;
    place-items: center;
    animation: fadeIn 0.3s 0.2s both;
  }
  .spin {
    width: 28px;
    height: 28px;
    border-radius: 50%;
    border: 3px solid var(--fill-2);
    border-top-color: var(--ac);
    animation: spin 0.8s linear infinite;
  }
</style>
