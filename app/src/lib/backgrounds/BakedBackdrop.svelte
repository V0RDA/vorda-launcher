<script lang="ts">
  // Запечённая кинематографичная сцена: готовая картинка + медленный наезд (CSS, считает видеокарта)
  // + параллакс от курсора + лёгкие частицы. Процессор почти не занят; «меньше движения» — просто картинка.
  import Particles from './Particles.svelte';
  import { bakedSrcset, bakedUrl, weatherOf } from './baked';
  import { perf } from '../state/perf.svelte';
  import { sleep } from '../state/sleep.svelte';
  import { pointer } from '../state/pointer.svelte';

  let { id, still = false, parallax = true }: { id: string; still?: boolean; parallax?: boolean } = $props();

  let hidden = $state(typeof document !== 'undefined' && document.hidden);
  let ready = $state(false);
  const moving = $derived(!still && perf.motion);
  const run = $derived(moving && perf.rich && !hidden && !sleep.asleep);
  const w = $derived(weatherOf(id));
  const shift = $derived(parallax && moving && perf.rich ? `translate3d(${(-pointer.mx * 14).toFixed(1)}px,${(-pointer.my * 8).toFixed(1)}px,0)` : 'none');

  $effect(() => {
    const vis = () => (hidden = document.hidden);
    document.addEventListener('visibilitychange', vis);
    return () => document.removeEventListener('visibilitychange', vis);
  });
  $effect(() => {
    void id;
    ready = false;
  });
</script>

<div class="bk" aria-hidden="true">
  <div class="par" style:transform={shift}>
    {#key id}
      <img class="img" class:drift={moving && !hidden && !sleep.asleep} class:on={ready} src={bakedUrl(id)} srcset={bakedSrcset(id)} sizes="calc(100vw + 48px)" alt="" decoding="async" fetchpriority="high" onload={() => (ready = true)} />
    {/key}
  </div>
  {#if w.kind !== 'none' && moving && perf.rich}
    <Particles kind={w.kind} color={w.color} {run} />
  {/if}
</div>

<style>
  .bk {
    position: absolute;
    inset: 0;
    overflow: hidden;
    background: #07080b;
  }
  .par {
    position: absolute;
    inset: -24px;
    transition: transform 1.2s cubic-bezier(0.2, 0.7, 0.2, 1);
  }
  .img {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    object-fit: cover;
    opacity: 0;
    transition: opacity 0.6s ease;
  }
  .img.on {
    opacity: 1;
  }
  /* медленный «пролёт» камеры: только transform — композитор, без перерисовки */
  .img.drift {
    animation: drift 70s ease-in-out infinite alternate;
    will-change: transform;
  }
  @keyframes drift {
    from {
      transform: scale(1.02) translate3d(0, 0, 0);
    }
    to {
      transform: scale(1.08) translate3d(-1.4%, -0.6%, 0);
    }
  }
</style>
