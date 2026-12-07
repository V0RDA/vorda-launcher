<!-- Студия: world — 3D-вид карты тем же рендером, что у Витрины Музея (viewer-web.ts). Тянуть — вращать, колесо — ближе. -->
<script lang="ts">
  import { attach } from '$lib/museum/viewer-web';
  import type { WorldPreview } from '$lib/museum/world';

  let { world }: { world: WorldPreview } = $props();
  let canvas = $state<HTMLCanvasElement>();
  let failed = $state('');

  $effect(() => {
    const c = canvas;
    const w = world;
    if (!c || !w) return;
    let view: Awaited<ReturnType<typeof attach>> = null;
    let gone = false;
    failed = '';
    void attach(c, w, { hour: 15 })
      .then((v) => {
        view = v;
        if (gone) v?.dispose();
        else if (!v) failed = 'Видеокарта не дала WebGL — 3D-вид недоступен, карта сверху работает.';
      })
      .catch((e) => (failed = e instanceof Error ? e.message : String(e)));
    return () => {
      gone = true;
      view?.dispose();
    };
  });
</script>

<div class="v3">
  <canvas bind:this={canvas} aria-label="Карта в 3D: тяни, чтобы вращать, колесо — приблизить"></canvas>
  {#if failed}<p class="f">{failed}</p>{/if}
</div>

<style>
  .v3 {
    position: absolute;
    inset: 0;
    background: radial-gradient(120% 90% at 50% 0%, #182031, #07080c 70%);
  }
  canvas {
    width: 100%;
    height: 100%;
    display: block;
  }
  .f {
    position: absolute;
    left: 12px;
    bottom: 12px;
    color: var(--ink-3);
    font-size: 13px;
  }
</style>
