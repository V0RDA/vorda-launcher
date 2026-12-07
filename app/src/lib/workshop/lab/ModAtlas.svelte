<script lang="ts">
  // Атлас миниатюр для Мастерской в игре (правка владельца 07.12: «миниатюры размытые»), только dev: ?row=atlas&cell=128.
  // Те же картинки, что в карточках лаунчера (ItemThumb), разложены по номерам миниатюр мода (window.__atlas =
  // [[номер, слот, id], …] из mod/tools/art/hd-thumbs.mjs) — снимок страницы и есть атлас. Фон прозрачный.
  // window.__shot — { ready, missing }: каких вещей нет в каталоге лаунчера (их дорисовывает сам скрипт).
  import ItemThumb from '../ItemThumb.svelte';
  import GlThumb from '../gl/GlThumb.svelte';
  import { buildItems, type CatalogFile, type WItem } from '../catalog';
  import { skinUrl } from '../skins';

  const q = new URLSearchParams(location.search);
  const cell = Number(q.get('cell')) || 128;
  const cols = Number(q.get('cols')) || 32;
  const wait = Number(q.get('wait')) || 9000;
  // список — из скрипта (window.__atlas) или, для проверки руками, из sessionStorage 'vorda.atlas'
  // скины мода (textures/cosmetics/skins/*.png, data URL от скрипта): сгенерированные скины в игре свои, не как в лаунчере
  const modSkins = ((window as unknown as { __skins?: Record<string, string> }).__skins ?? {}) as Record<string, string>;
  const want = ((window as unknown as { __atlas?: [number, string, string][] }).__atlas ?? JSON.parse(sessionStorage.getItem('vorda.atlas') ?? '[]')) as [number, string, string][];
  let file = $state<CatalogFile | null>(null);
  import('../catalog.json').then((m) => (file = m.default as unknown as CatalogFile));
  const byKey = $derived(new Map((file ? buildItems(file, null, 0) : []).map((i) => [i.slot + ':' + i.id, i])));
  // у нескольких вещей мода одна миниатюра на двоих (один номер) — рисуем первую
  const cells = $derived.by(() => {
    const seen = new Set<number>();
    return want.flatMap(([n, slot, id]) => {
      const it = byKey.get(slot + ':' + id);
      if (!it || seen.has(n)) return [];
      seen.add(n);
      return [{ n, it }];
    }) as { n: number; it: WItem }[];
  });
  $effect(() => {
    if (!file) return;
    const missing = want.filter(([, s, id]) => !byKey.has(s + ':' + id)).map(([n]) => n);
    // миниатюры рисуются очередью в простое: ждём, пока в ячейках не появятся картинки, и ещё немного
    const t = setTimeout(() => ((window as unknown as { __shot: unknown }).__shot = { ready: true, missing }), wait);
    return () => clearTimeout(t);
  });
</script>

<div class="atlas" style:width="{cols * cell}px">
  {#each cells as { n, it } (n)}
    <div class="c" style:left="{(n % cols) * cell}px" style:top="{Math.floor(n / cols) * cell}px" style:width="{cell}px" style:height="{cell}px">
      {#if it.slot === 'skin'}
        <!-- фигура в рост целиком: холст GlThumb 46×54 пикселя модели, фигура 32 — px = клетка/36 -->
        <GlThumb skin={modSkins[it.id] ?? skinUrl(it)} px={cell / 36} yaw={-24} label={it.name} />
      {:else}
        <ItemThumb item={it} size={cell} />
      {/if}
    </div>
  {/each}
</div>

<style>
  :global(html),
  :global(body) {
    background: transparent !important;
    margin: 0;
    overflow: hidden;
  }
  .atlas {
    position: relative;
  }
  .c {
    position: absolute;
    display: grid;
    place-items: center;
    overflow: hidden;
  }
</style>
