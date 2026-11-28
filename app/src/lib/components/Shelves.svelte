<script lang="ts">
  // Полки каталога, как в магазине игр (аудит, пункт 7): «Выбор VORDA», «Для слабых ПК», «С друзьями»,
  // «Свежие обновления», «Похоже на твои». Под ними — весь каталог. Пустая полка не показывается.
  import Ribbon from './Ribbon.svelte';
  import Cover from './Cover.svelte';
  import Icon from '../icons/Icon.svelte';
  import { call, type PackSummary } from '../bridge';
  import { emptyFilters, fitFor } from '../logic/filters';
  import { app } from '../state/app.svelte';
  import { prefs } from '../state/prefs.svelte';
  import { go } from '../state/router.svelte';
  import type { IconName } from '../icons/icons';

  type Shelf = { id: string; title: string; icon: IconName; items: PackSummary[] };
  let shelves = $state<Shelf[]>([]);

  const q = (over: Partial<ReturnType<typeof emptyFilters>>, sort: 'popular' | 'new' | 'fit' = 'popular') =>
    call('catalog_query', { query: { text: '', filters: { ...emptyFilters(), ...over }, sort, offset: 0, limit: 14 } })
      .then((r) => r.items)
      .catch(() => [] as PackSummary[]);

  $effect(() => {
    const liked = prefs.v.likedGenres;
    void Promise.all([
      call('catalog_recommend', { limit: 14 }).catch(() => [] as PackSummary[]),
      q({ genres: ['performance'] }),
      q({ withFriends: true }),
      q({}, 'new'),
      liked.length ? q({ genres: liked.slice(0, 3) }) : Promise.resolve([] as PackSummary[]),
    ]).then(([pick, light, friends, fresh, like]) => {
      // «Для слабых ПК»: лёгкие по теме и всё, что точно потянет этот ПК
      const weak = [...light, ...pick.filter((p) => fitFor(p, app.system) === 'good' && (p.modCount ?? 999) < 150)].filter((p, k, a) => a.findIndex((x) => x.id === p.id || x.name === p.name) === k);
      shelves = [
        { id: 'pick', title: 'Выбор VORDA', icon: 'sparkles', items: pick },
        { id: 'weak', title: 'Для слабых ПК', icon: 'bolt', items: weak },
        { id: 'friends', title: 'С друзьями', icon: 'friends', items: friends },
        { id: 'fresh', title: 'Свежие обновления', icon: 'refresh', items: fresh },
        { id: 'like', title: 'Похоже на твои', icon: 'heart', items: like },
      ]
        .map((s) => ({ ...s, items: s.items.filter((p, k, a) => a.findIndex((x) => x.name === p.name) === k) }))
        .filter((s) => s.items.length >= 3) as Shelf[];
    });
  });
  const owned = $derived(new Set(app.library.map((i) => i.packId)));
</script>

{#each shelves as s (s.id)}
  <section class="shelf" aria-label={s.title}>
    <div class="sh">
      <span class="si"><Icon name={s.icon} size={16} /></span>
      <h2 class="disp">{s.title}</h2>
    </div>
    <Ribbon label={s.title}>
      {#snippet children(track)}
        <div class="row" use:track>
          {#each s.items as p (p.id)}
            <button class="tile fx" onclick={() => go({ name: 'pack', id: p.id })}>
              <span class="cv"><Cover src={p.cover} id={p.id} name={p.name} loader={p.loader} version={p.version} modCount={p.modCount} width={300} height={169} /></span>
              {#if owned.has(p.id)}<span class="own">В библиотеке</span>{/if}
              <b>{p.name}</b>
              <span class="ph">{p.phrase}</span>
            </button>
          {/each}
        </div>
      {/snippet}
    </Ribbon>
  </section>
{/each}
{#if shelves.length}
  <div class="all"><h2 class="disp">Все сборки VORDA</h2></div>
{/if}

<style>
  .shelf {
    display: grid;
    gap: 10px;
    margin-bottom: 26px;
  }
  .sh {
    display: flex;
    align-items: baseline;
    gap: 10px;
  }
  .si {
    align-self: center;
    display: grid;
    place-items: center;
    width: 28px;
    height: 28px;
    border-radius: 9px;
    background: rgba(255, 255, 255, 0.06);
    color: var(--ac);
  }
  h2 {
    font-size: 20px;
  }
  .row {
    display: flex;
    gap: 14px;
    overflow-x: auto;
    scrollbar-width: none;
    padding: 4px 24px 8px 2px;
  }
  .tile {
    position: relative;
    flex: none;
    width: 260px;
    display: grid;
    gap: 4px;
    text-align: left;
    transition: transform 120ms var(--ease);
  }
  .tile:hover {
    transform: translateY(-3px);
  }
  .cv {
    display: block;
    aspect-ratio: 16 / 9;
    border-radius: 14px;
    overflow: hidden;
    margin-bottom: 6px;
    box-shadow: 0 10px 26px rgba(0, 0, 0, 0.35);
  }
  .cv > :global(*) {
    width: 100%;
    height: 100%;
    object-fit: cover;
  }
  .tile b {
    font-size: 15px;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .ph {
    font-size: 13.5px;
    line-height: 1.35;
    color: var(--ink-3);
    display: -webkit-box;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    -webkit-box-orient: vertical;
    overflow: hidden;
  }
  .own {
    position: absolute;
    top: 10px;
    left: 10px;
    padding: 3px 9px;
    border-radius: 8px;
    font-size: 12px;
    font-weight: 800;
    color: var(--ok);
    background: rgba(8, 10, 14, 0.75);
  }
  .all {
    margin: 4px 0 14px;
  }
</style>
