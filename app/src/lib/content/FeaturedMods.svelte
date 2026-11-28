<script lang="ts">
  // Вкладка «Моды» без поиска (23.11): сначала большие основные моды, вокруг которых строят сборку (Create, Mekanism,
  // AE2, Botania, Thaumcraft…), потом — аддоны к тем из них, что уже стоят в выбранной сборке. Всё проверено ядром
  // под версию и загрузчик (`catalog_featured`); описания основных модов написаны вручную.
  import type { Snippet } from 'svelte';
  import ContentCard from './ContentCard.svelte';
  import { contentApi, type ContentHit, type ContentTarget, type Featured } from '../bridge/content';
  import { addonHit } from './logic';

  let {
    target = null,
    slug = null,
    picked = [],
    action = null,
    onaction,
    onopen,
    extra,
  }: {
    target?: ContentTarget | null;
    slug?: string | null;
    picked?: string[];
    action?: string | null;
    onaction?: (h: ContentHit) => void;
    onopen: (h: ContentHit) => void;
    extra?: Snippet<[ContentHit]>;
  } = $props();

  const SHOW = 8;
  let data = $state<Featured | null>(null);
  let failed = $state(false);
  let all = $state(false);
  let seq = 0;

  $effect(() => {
    const t = target;
    const s = slug;
    const my = ++seq;
    data = null;
    failed = false;
    void contentApi()
      .then((api) => api.featured(t, s))
      .then((r) => my === seq && (data = r))
      .catch(() => my === seq && (failed = true));
  });

  const major = $derived(data ? (all ? data.major : data.major.slice(0, SHOW)) : []);
</script>

{#if failed}
  <!-- Подборка не пришла — ниже всё равно есть общий список модов -->
{:else if !data}
  <section class="fm" aria-busy="true">
    <h3 class="lbl">Основные моды</h3>
    <div class="grid">{#each Array(4) as _, i (i)}<div class="skel"></div>{/each}</div>
  </section>
{:else}
  {#if data.major.length}
    <section class="fm">
      <header>
        <h3 class="lbl">Основные моды</h3>
      </header>
      <div class="grid">
        {#each major as h (h.key)}
          <ContentCard hit={h} added={picked.includes(h.key)} {action} {onaction} {onopen} {extra} />
        {/each}
      </div>
      {#if data.major.length > SHOW}
        <button class="btn sm ghost more fx" onclick={() => (all = !all)}>{all ? 'Свернуть' : `Ещё основные моды · ${data.major.length - SHOW}`}</button>
      {/if}
    </section>
  {/if}
  {#each data.addons as g (g.base)}
    <section class="fm">
      <header>
        <h3 class="lbl">Дополнения к {g.title || 'моду из сборки'}</h3>
      </header>
      <div class="grid">
        {#each g.items.map(addonHit) as h (h.key)}
          <ContentCard hit={h} added={picked.includes(h.key)} {action} {onaction} {onopen} {extra} />
        {/each}
      </div>
    </section>
  {/each}
{/if}

<style>
  .fm {
    display: grid;
    gap: 10px;
  }
  header {
    display: flex;
    flex-wrap: wrap;
    align-items: baseline;
    gap: 4px 12px;
  }
  h3 {
    margin: 0;
  }
  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(300px, 1fr));
    gap: 12px;
  }
  :global(.compact) .grid {
    grid-template-columns: repeat(auto-fill, minmax(270px, 1fr));
  }
  .skel {
    height: 168px;
    border-radius: var(--r2);
    background: linear-gradient(90deg, var(--fill) 0%, var(--fill-2) 50%, var(--fill) 100%);
    background-size: 200% 100%;
    animation: shimmer 1.4s linear infinite;
  }
  @keyframes shimmer {
    to {
      background-position: -200% 0;
    }
  }
  .more {
    justify-self: start;
  }
</style>
