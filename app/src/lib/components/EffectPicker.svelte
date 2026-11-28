<script lang="ts">
  // Выбор эффекта карточки с живым предпросмотром (ТЗ §5). Предпросмотр — отдельный маленький canvas,
  // работает только пока открыт выбор; на «Для слабых ПК» показываем пояснение.
  import type { Effect } from '../bridge/types';
  import { EFFECTS, ParticleEngine } from '../fx/particles';
  import { perf } from '../state/perf.svelte';
  import { sleep } from '../state/sleep.svelte';
  import { sfx } from '../sound/audio';

  let { value = $bindable(), cover, name, onchange }: { value: Effect; cover: string | null; name: string; onchange?: (e: Effect) => void } = $props();

  let canvas: HTMLCanvasElement;
  let hover = $state<Effect | null>(null);
  const shown = $derived(hover ?? value);
  let engine: ParticleEngine | null = null;

  $effect(() => {
    engine ??= new ParticleEngine(canvas, false);
    if (!perf.particles || sleep.asleep || shown === 'none') engine.stop(true);
    else engine.start(shown);
  });
  $effect(() => () => engine?.stop(true));

  function pick(e: Effect) {
    value = e;
    sfx('select');
    onchange?.(e);
  }
</script>

<div class="ep">
  <div class="preview" aria-label="Предпросмотр эффекта «{EFFECTS.find((e) => e.id === shown)?.label}»">
    {#if cover}<img src={cover} alt="" width="640" height="360" />{/if}
    <div class="sh"></div>
    <canvas bind:this={canvas} aria-hidden="true"></canvas>
    <div class="cap"><b class="disp">{name}</b><span>{EFFECTS.find((e) => e.id === shown)?.label}</span></div>
    {#if !perf.particles}
      <div class="off">Эффекты выключены: {perf.level === 'low' ? 'включён режим «Для слабых ПК»' : 'включено «Уменьшить движение»'}</div>
    {/if}
  </div>
  <div class="opts" role="radiogroup" aria-label="Эффект карточки">
    {#each EFFECTS as e (e.id)}
      <button
        class="chip fx tight"
        role="radio"
        aria-checked={value === e.id}
        class:on={value === e.id}
        onclick={() => pick(e.id)}
        onpointerenter={() => (hover = e.id)}
        onpointerleave={() => (hover = null)}
        onfocus={() => (hover = e.id)}
        onblur={() => (hover = null)}>{e.label}</button
      >
    {/each}
  </div>
</div>

<style>
  .ep {
    display: grid;
    gap: 12px;
  }
  .preview {
    position: relative;
    aspect-ratio: 16/9;
    max-width: 420px;
    border-radius: var(--r2);
    overflow: hidden;
    background: var(--bg-3);
    border: 1px solid var(--line);
  }
  .preview img {
    width: 100%;
    height: 100%;
    object-fit: cover;
  }
  .sh {
    position: absolute;
    inset: 0;
    background: linear-gradient(180deg, transparent 40%, rgba(0, 0, 0, 0.7));
  }
  canvas {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
  }
  .cap {
    position: absolute;
    left: 14px;
    bottom: 12px;
    display: grid;
  }
  .cap span {
    font-size: 12px;
    color: var(--ac);
    font-weight: 700;
  }
  .off {
    position: absolute;
    top: 10px;
    left: 10px;
    right: 10px;
    padding: 8px 10px;
    border-radius: var(--r1);
    background: rgba(0, 0, 0, 0.7);
    font-size: 12px;
  }
  .opts {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
</style>
