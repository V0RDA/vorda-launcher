<!-- Слот инвентаря с иконкой предмета. Пока иконка грузится или её нет — пустая серая клетка, как в игре. -->
<script lang="ts">
  import { iconOf, wantItems } from './api';

  let { slug, id, size = 32, ontick }: { slug: string; id: string; size?: number; ontick?: () => void } = $props();
  let tick = $state(0);

  $effect(() => {
    wantItems(slug, [id], () => {
      tick++;
      ontick?.();
    });
  });

  const src = $derived.by(() => {
    void tick; // перечитать кэш, когда пришла пачка
    return iconOf(id);
  });
</script>

<span class="slot" class:wait={src === undefined} style="width:{size}px;height:{size}px">
  {#if src}<img src={src} width={size - 8} height={size - 8} alt="" draggable="false" />{/if}
</span>

<style>
  .slot {
    display: grid;
    place-items: center;
    flex: none;
    background: #8b8b8b;
    border: 2px solid;
    border-color: #373737 #fff #fff #373737;
    box-sizing: border-box;
  }
  img {
    image-rendering: pixelated;
    display: block;
    pointer-events: none;
  }
  .wait {
    animation: pulse 1.2s ease-in-out infinite;
  }
  @keyframes pulse {
    50% {
      background: #9a9a9a;
    }
  }
  @media (prefers-reduced-motion: reduce) {
    .wait {
      animation: none;
    }
  }
</style>
