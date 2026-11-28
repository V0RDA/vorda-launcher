<script lang="ts">
  // Голова скина: лицо (8,8) и второй слой (40,8) из развёртки 64×64 — пиксели без сглаживания.
  // Без скина — плитка с первой буквой ника.
  import { headLayer } from '../logic/gameAuth';

  let { url = null, name, size = 36, ring = null }: { url?: string | null; name: string; size?: number; ring?: 'ok' | 'warn' | null } = $props();

  let broken = $state(false);
  $effect(() => {
    void url;
    broken = false;
  });
  const hue = $derived([...name].reduce((h, c) => (h * 31 + c.charCodeAt(0)) % 360, 7));
</script>

<span class="head {ring ?? ''}" style:width="{size}px" style:height="{size}px" aria-hidden="true">
  {#if url && !broken}
    <span class="layer" style="background-image:url('{url}');{headLayer(size, 'face')}"></span>
    <span class="layer hat" style="background-image:url('{url}');{headLayer(size, 'hat')}"></span>
    <img src={url} alt="" class="probe" onerror={() => (broken = true)} />
  {:else}
    <span class="letter" style:--h={hue} style:font-size="{Math.round(size * 0.46)}px">{name.slice(0, 1).toUpperCase()}</span>
  {/if}
</span>

<style>
  .head {
    position: relative;
    display: inline-block;
    flex: none;
    border-radius: 18%;
    overflow: hidden;
    background: var(--bg-3);
    box-shadow:
      0 0 0 1px rgba(255, 255, 255, 0.12),
      0 6px 16px rgba(0, 0, 0, 0.35);
  }
  .head.ok {
    box-shadow: 0 0 0 2px var(--ok);
  }
  .head.warn {
    box-shadow: 0 0 0 2px var(--warn);
  }
  .layer {
    position: absolute;
    inset: 0;
    background-repeat: no-repeat;
    image-rendering: pixelated;
  }
  .hat {
    transform: scale(1.0625);
  }
  .probe {
    display: none;
  }
  .letter {
    display: grid;
    place-items: center;
    width: 100%;
    height: 100%;
    font-family: 'Unbounded', system-ui, sans-serif;
    font-weight: 800;
    color: #fff;
    background: linear-gradient(135deg, hsl(var(--h) 45% 38%), hsl(calc(var(--h) + 40) 50% 22%));
  }
</style>
