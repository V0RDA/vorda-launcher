<!-- Иконка предмета из JAR мода (через ядро «Рецептов»); пока нет — плитка с буквой мода. -->
<script lang="ts">
  import { iconOf, wantIcons } from './api';

  let { slug, id, size = 24, missing = false }: { slug: string; id: string | null | undefined; size?: number; missing?: boolean } = $props();
  let tick = $state(0);

  $effect(() => {
    if (id) wantIcons(slug, [id], () => tick++);
  });

  const src = $derived.by(() => {
    void tick; // перечитать кэш, когда пришла пачка иконок
    return id ? iconOf(id) : null;
  });
  const letter = $derived(((id ?? '?').replace(/^#/, '').split(':').pop() ?? '?').charAt(0).toUpperCase());
  const hue = $derived([...(id ?? '').split(':')[0]].reduce((a, c) => (a * 31 + c.charCodeAt(0)) % 360, 7));
</script>

{#if src}
  <img class="px" {src} width={size} height={size} alt="" draggable="false" />
{:else}
  <span class="tile" class:missing style="width:{size}px;height:{size}px;font-size:{Math.round(size * 0.5)}px;--h:{hue}">{id ? letter : ''}</span>
{/if}

<style>
  .px {
    image-rendering: pixelated;
    display: block;
    pointer-events: none;
  }
  .tile {
    display: grid;
    place-items: center;
    border-radius: 5px;
    background: hsl(var(--h) 30% 24%);
    color: hsl(var(--h) 60% 80%);
    font-weight: 800;
    font-family: var(--f-mono);
    pointer-events: none;
  }
  .tile.missing {
    background: rgba(255, 107, 107, 0.18);
    color: #ff9b9b;
  }
</style>
