<script lang="ts">
  // Витрина вещей «Тело» (только dev, 08.12: «пуховики, олимпийки плохо выглядят»): ?row=body — каждая вещь спереди,
  // сбоку и сзади на одном скине. ?from=0&n=30 — страница, ?ids=a,b — только эти, ?slim=1 — тонкие руки,
  // ?px=… — масштаб, ?yaws=-25,90,180 — углы обзора.
  import GlThumb from '../gl/GlThumb.svelte';
  import { buildItems, type CatalogFile, type WItem } from '../catalog';
  import { loadModels, type VModel } from '../vox';

  const q = new URLSearchParams(location.search);
  const from = Number(q.get('from') ?? 0), n = Number(q.get('n') ?? 30);
  const ids = q.get('ids')?.split(',') ?? null;
  const slim = q.get('slim') === '1';
  const px = Number(q.get('px') ?? 3);
  const skin = q.get('skin') ?? '/skins/explorer.png';
  const views = (q.get('yaws') ?? '-25,90,180').split(',').map(Number);
  let file = $state<CatalogFile | null>(null);
  import('../catalog.json').then((m) => (file = m.default as unknown as CatalogFile));
  let models = $state<Record<string, VModel> | null>(null);
  loadModels().then((m) => (models = m));
  const list = $derived.by(() => {
    const all = file ? buildItems(file, null, 0).filter((i) => i.slot === 'body') : [];
    return (ids ? all.filter((i) => ids.includes(i.id)) : all.slice(from, from + n)) as WItem[];
  });
  $effect(() => {
    if (!models || !list.length) return;
    const t = setTimeout(() => ((window as unknown as { __shot: unknown }).__shot = { ready: true, n: list.length }), 4000 + list.length * 250);
    return () => clearTimeout(t);
  });
</script>

<main>
  {#if models}
    {#each list as it (it.key)}
      <figure>
        <div class="row">
          {#each views as yaw (yaw)}
            <GlThumb {skin} {slim} {px} {yaw} items={{ body: it }} {models} label={it.name} />
          {/each}
        </div>
        <figcaption>{it.name} · {it.id}</figcaption>
      </figure>
    {/each}
  {:else}
    <p>Загрузка…</p>
  {/if}
</main>

<style>
  :global(body) {
    margin: 0;
    background: #e9eef2;
    font: 12px system-ui;
    color: #222;
  }
  main {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    padding: 6px;
  }
  figure {
    margin: 0;
    background: #fff;
    border-radius: 6px;
    padding: 2px 4px;
  }
  .row {
    display: flex;
  }
  figcaption {
    text-align: center;
    white-space: nowrap;
    overflow: hidden;
    max-width: 520px;
  }
</style>
