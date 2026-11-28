<script lang="ts">
  // Иконка 16×16 Genesis крупно, без сглаживания: силуэт и палитра — art.mjs (те же, что в моде).
  // Светящиеся клетки дают мягкий ореол (drop-shadow цвета свечения).
  import { renderIcon, renderBlock, hashSeed } from './art.mjs';
  import type { Tex } from './types';

  let { tex, kind, tier = 2, size = 64, block = null, glow = true }: { tex?: Tex; kind?: string; tier?: number; size?: number; block?: { kind?: string; color?: string; accent?: string; id?: string } | null; glow?: boolean } = $props();

  let canvas: HTMLCanvasElement;
  const px = $derived(
    block
      ? renderBlock({ kind: block.kind, color: block.color, accent: block.accent, seed: hashSeed(block.id ?? block.kind ?? 'b') })
      : renderIcon({ shape: tex?.shape, kind, color: tex?.color, secondary: tex?.secondary, liquid: tex?.liquid, tier, glow: tex?.glow }),
  );
  const glowing = $derived(glow && px.glow.some((v) => v));
  const glowColor = $derived.by(() => {
    for (let i = 0; i < px.glow.length; i++) if (px.glow[i]) return `rgb(${px.rgba[i * 4]}, ${px.rgba[i * 4 + 1]}, ${px.rgba[i * 4 + 2]})`;
    return 'transparent';
  });

  $effect(() => {
    const c = canvas.getContext('2d');
    if (!c) return;
    const img = new ImageData(new Uint8ClampedArray(px.rgba), px.size, px.size);
    c.putImageData(img, 0, 0);
  });
</script>

<canvas bind:this={canvas} width="16" height="16" class:glowing style:width="{size}px" style:height="{size}px" style:--glow={glowColor} aria-hidden="true"></canvas>

<style>
  canvas {
    image-rendering: pixelated;
    display: block;
    flex: none;
  }
  .glowing {
    filter: drop-shadow(0 0 6px color-mix(in srgb, var(--glow) 70%, transparent));
  }
</style>
