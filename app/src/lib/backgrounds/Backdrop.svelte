<script lang="ts" module>
  let gpu: 'hw' | 'sw' | null | undefined;
  /** Один раз за сеанс и только если игрок включил «Живой фон»: есть ли настоящая видеокарта */
  async function gpuOnce() {
    if (gpu === undefined) gpu = typeof document === 'undefined' ? null : (await import('./vox3d/gl')).gpuKind();
    return gpu;
  }
</script>

<script lang="ts">
  // Фон-сцена на весь родитель.
  // По умолчанию — запечённый кадр (BakedBackdrop): у игрока ничего не считается, фон не грузит ни процессор, ни видеокарту.
  // «Живой фон (для мощных ПК)» — трассировка в реальном времени (Backdrop3D), только на настоящей видеокарте.
  // Сцены без готового кадра — прежний 2D (Backdrop2D).
  import Backdrop2D from './Backdrop2D.svelte';
  import BakedBackdrop from './BakedBackdrop.svelte';
  import { BAKED } from './baked';
  import type { SceneSpec } from './scenes';
  import { perf } from '../state/perf.svelte';

  let {
    scene,
    still = false,
    parallax = true,
    texelsHigh,
    lift = 0,
    live = false,
  }: { scene: SceneSpec | string; still?: boolean; parallax?: boolean; texelsHigh?: number; lift?: number; live?: boolean } = $props();

  const id = $derived(typeof scene === 'string' ? scene : scene.id);
  let failed = $state<string | null>(null);
  let hw = $state(false);
  $effect(() => {
    if (live && !still) void gpuOnce().then((k) => (hw = k === 'hw'));
  });
  const use3d = $derived(live && !still && hw && perf.motion && failed !== id);
</script>

{#if use3d}
  {#await import('./Backdrop3D.svelte') then M}
    {#key id}
      <M.default {id} live {parallax} {lift} onfail={() => (failed = id)} />
    {/key}
  {/await}
{:else if BAKED.has(id)}
  <BakedBackdrop {id} {still} {parallax} />
{:else}
  <Backdrop2D {scene} {still} {parallax} {texelsHigh} {lift} />
{/if}
