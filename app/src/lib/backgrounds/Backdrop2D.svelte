<script lang="ts">
  // Живая сцена на весь родитель: размер — по ResizeObserver, кадр — renderer.ts.
  // Пауза: окно скрыто, лаунчер спит, «меньше движения» (тогда один статичный кадр).
  import { onDestroy, untrack } from 'svelte';
  import { SceneRenderer, type Quality } from './renderer';
  import { SCENE_BY_ID, type SceneSpec } from './scenes';
  import { perf } from '../state/perf.svelte';
  import { sleep } from '../state/sleep.svelte';
  import { pointer } from '../state/pointer.svelte';

  let {
    scene,
    still = false,
    parallax = true,
    texelsHigh,
    lift = 0,
  }: { scene: SceneSpec | string; still?: boolean; parallax?: boolean; texelsHigh?: number; lift?: number } = $props();

  const spec = $derived(typeof scene === 'string' ? (SCENE_BY_ID[scene] ?? SCENE_BY_ID.studio) : scene);
  const quality = $derived<Quality>(perf.level === 'low' ? 'low' : perf.level === 'beauty' ? 'beauty' : 'balance');
  const animate = $derived(!still && perf.motion);

  let host: HTMLDivElement;
  let cv: HTMLCanvasElement;
  let r: SceneRenderer | null = null;
  let pixelated = $state(false);
  let hidden = $state(typeof document !== 'undefined' && document.hidden);

  function size() {
    if (!r || !host) return;
    const b = host.getBoundingClientRect();
    if (b.width < 2 || b.height < 2) return;
    r.resize(b.width, b.height);
    pixelated = r.pixelated;
  }

  $effect(() => {
    // создать один раз; смена сцены/качества — без пересоздания холста
    const ren = untrack(() => new SceneRenderer(cv, spec, { animate, quality, parallax, texelsHigh, lift }));
    r = ren;
    ren.onresize = () => (pixelated = ren.pixelated);
    untrack(size);
    const ro = new ResizeObserver(() => size());
    ro.observe(host);
    const vis = () => (hidden = document.hidden);
    document.addEventListener('visibilitychange', vis);
    return () => {
      ro.disconnect();
      document.removeEventListener('visibilitychange', vis);
      ren.dispose();
      r = null;
    };
  });

  $effect(() => {
    const s = spec;
    r?.setScene(s);
  });
  $effect(() => {
    r?.setOptions({ animate, quality, parallax });
    pixelated = r?.pixelated ?? false;
  });
  // бег / пауза
  $effect(() => {
    if (!r) return;
    if (animate && !hidden && !sleep.asleep) r.start();
    else r.stop();
  });
  $effect(() => {
    if (parallax && animate) r?.setPointer(pointer.mx, pointer.my);
  });
  onDestroy(() => r?.dispose());
</script>

<div class="bd" bind:this={host} aria-hidden="true">
  <canvas bind:this={cv} class:px={pixelated}></canvas>
</div>

<style>
  .bd {
    position: absolute;
    inset: 0;
    overflow: hidden;
    background: #0b0c10;
  }
  canvas {
    display: block;
    width: 100%;
    height: 100%;
  }
  canvas.px {
    image-rendering: pixelated;
  }
</style>
