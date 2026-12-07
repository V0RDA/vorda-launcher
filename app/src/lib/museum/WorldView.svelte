<!-- Мир Витрины в 3D (viewer-web.ts): пока грузится или без WebGL — обложка; тянуть — вращать, колесо — ближе. -->
<script lang="ts">
  import { attach } from './viewer-web';
  import { decodeVmuw } from './world';
  import { hall } from './hall';

  let { id, poster = null }: { id: string; poster?: string | null } = $props();
  let canvas = $state<HTMLCanvasElement>();
  let live = $state(false);
  let failed = $state('');

  $effect(() => {
    const c = canvas;
    if (!c) return;
    let view: Awaited<ReturnType<typeof attach>> = null;
    let gone = false;
    void (async () => {
      try {
        const w = await decodeVmuw(await hall.worldPreview(id));
        if (gone) return;
        view = await attach(c, w);
        if (gone) view?.dispose();
        else if (view) live = true;
        else failed = 'Видеокарта не дала WebGL — показываем обложку.';
      } catch (e) {
        failed = e instanceof Error ? e.message : String(e);
      }
    })();
    return () => {
      gone = true;
      view?.dispose();
    };
  });
</script>

<div class="wv" class:live>
  {#if poster}<img src={poster} alt="" />{/if}
  <canvas bind:this={canvas} aria-label="Мир в 3D: тяни, чтобы вращать, колесо — приблизить"></canvas>
  {#if live}<span class="hint">Тяни — вращать · колесо — ближе</span>{:else if failed}<span class="hint on">{failed}</span>{/if}
</div>

<style>
  .wv {
    position: relative;
    width: 100%;
    aspect-ratio: 1200 / 630;
    max-height: 62vh;
    background: #07080c;
  }
  img,
  canvas {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    display: block;
  }
  img {
    object-fit: cover;
    transition: opacity 0.5s;
  }
  canvas {
    cursor: grab;
  }
  canvas:active {
    cursor: grabbing;
  }
  .live img {
    opacity: 0;
    pointer-events: none;
  }
  .hint {
    position: absolute;
    left: 14px;
    bottom: 12px;
    padding: 5px 11px;
    border-radius: 999px;
    background: rgba(5, 7, 13, 0.62);
    color: var(--ink-2);
    font-size: 12.5px;
  }
  @media (prefers-reduced-motion: reduce) {
    img {
      transition: none;
    }
  }
</style>
