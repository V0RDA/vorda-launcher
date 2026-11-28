<script lang="ts">
  // Звук проекта: форма волны синтеза (те же отсчёты, что прозвучат в игре) и кнопка «Слушать».
  import { synth, SOUND_PRESETS } from './sound.mjs';
  import { playSound } from './sfx';
  import type { GSound } from './types';

  let { s }: { s: GSound } = $props();
  let canvas: HTMLCanvasElement;
  let playing = $state(false);
  const recipe = $derived(s.recipe ?? (s.preset ? SOUND_PRESETS[s.preset] : undefined));

  $effect(() => {
    const c = canvas.getContext('2d');
    if (!c || !recipe) return;
    const data = synth(recipe, { rate: 6000 });
    const W = canvas.width, H = canvas.height, step = Math.max(1, Math.floor(data.length / W));
    c.clearRect(0, 0, W, H);
    const g = c.createLinearGradient(0, 0, W, 0);
    g.addColorStop(0, '#f2a36c');
    g.addColorStop(0.6, '#6be0c4');
    g.addColorStop(1, '#b79cff');
    c.fillStyle = g;
    for (let x = 0; x < W; x++) {
      let mn = 0, mx = 0;
      for (let i = x * step; i < Math.min(data.length, (x + 1) * step); i++) { mn = Math.min(mn, data[i]); mx = Math.max(mx, data[i]); }
      const y0 = H / 2 - mx * H * 0.48, y1 = H / 2 - mn * H * 0.48;
      c.fillRect(x, y0, 1, Math.max(1, y1 - y0));
    }
  });

  function listen() {
    const d = playSound(s.id, recipe, { force: true });
    if (!d) return;
    playing = true;
    setTimeout(() => (playing = false), d * 1000);
  }
</script>

<button class="sc" class:playing onclick={listen} title={s.use ?? s.name.ru}>
  <span class="pl">{playing ? '❚❚' : '▶'}</span>
  <span class="tx"><b>{s.name.ru}</b>{#if s.use}<em>{s.use}</em>{/if}</span>
  <canvas bind:this={canvas} width="96" height="28" aria-hidden="true"></canvas>
</button>

<style>
  .sc {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 8px 12px 8px 8px;
    border-radius: 14px;
    background: rgba(255, 255, 255, 0.045);
    border: 1px solid var(--line);
    transition: border-color var(--t-el), transform var(--t-el) var(--ease);
  }
  .sc:hover {
    border-color: var(--ac-line);
    transform: translateY(-2px);
  }
  .pl {
    display: grid;
    place-items: center;
    width: 32px;
    height: 32px;
    border-radius: 50%;
    font-size: 11px;
    color: var(--ac-ink);
    background: var(--ac);
  }
  .tx {
    display: grid;
    text-align: left;
  }
  .tx b {
    font-size: 13px;
  }
  .tx em {
    font-style: normal;
    font-size: 11.5px;
    color: var(--ink-4);
  }
  canvas {
    width: 96px;
    height: 28px;
    opacity: 0.8;
  }
  .playing canvas {
    animation: glow 0.6s ease-in-out infinite alternate;
  }
  @keyframes glow {
    to {
      opacity: 1;
      filter: drop-shadow(0 0 6px var(--ac));
    }
  }
</style>
