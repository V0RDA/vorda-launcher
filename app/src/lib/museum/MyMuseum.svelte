<script lang="ts">
  // «Мой музей» в профиле: снимки из игры (на этом ПК) и выложенные постройки (на сайте).
  import { untrack } from 'svelte';
  import Icon from '../icons/Icon.svelte';
  import Thumb from './Thumb.svelte';
  import BuildSheet from './BuildSheet.svelte';
  import { museum, type Card, type LocalBuild } from './api';
  import { lookFor, openBuild } from './thumbs';

  let tab = $state<'local' | 'site'>('local');
  let local = $state<LocalBuild[] | null>(null);
  let site = $state<Card[] | null>(null);
  let siteError = $state('');
  let open = $state<{ kind: 'site'; id: string } | { kind: 'local'; item: LocalBuild } | null>(null);
  let version = $state(0);

  async function refresh() {
    version++;
    museum.localList().then((l) => (local = l)).catch(() => (local = []));
    museum.mine().then((r) => ((site = r.items), (siteError = ''))).catch((e) => ((site = []), (siteError = e instanceof Error ? e.message : String(e))));
  }
  // Только при появлении: refresh() пишет состояние (version, списки) — без untrack эффект зациклился бы.
  $effect(() => {
    untrack(() => void refresh());
  });

  const loadLocal = (item: LocalBuild) => async () => {
    const { build } = await museum.localOpen(item.id);
    return { build, look: await lookFor(build, item.pack) };
  };
  const ago = (ms: number) => {
    const m = Math.round((Date.now() - ms) / 60000);
    return m < 60 ? `${Math.max(1, m)} мин назад` : m < 1440 ? `${Math.round(m / 60)} ч назад` : new Date(ms).toLocaleDateString('ru-RU', { day: 'numeric', month: 'short' });
  };
</script>

<section class="museum panel">
  <header class="ch">
    <h2 class="lbl">Мой музей</h2>
    <span class="seg" role="tablist" aria-label="Мой музей">
      <button role="tab" aria-selected={tab === 'local'} class:on={tab === 'local'} onclick={() => (tab = 'local')}>Из игры{local?.length ? ` · ${local.length}` : ''}</button>
      <button role="tab" aria-selected={tab === 'site'} class:on={tab === 'site'} onclick={() => (tab = 'site')}>В музее{site?.length ? ` · ${site.length}` : ''}</button>
    </span>
  </header>

  {#if tab === 'local'}
    {#if local === null}
      <p class="muted">Ищем снимки построек…</p>
    {:else if !local.length}
      <div class="how">
        <Icon name="cube" size={22} />
        <div>
          <b>Сохрани постройку прямо в игре</b>
          <p class="muted">Встань у постройки и нажми <span class="kbd">O</span> на одном углу, <span class="kbd">O</span> на противоположном и ещё раз <span class="kbd">O</span> — сохранить. <span class="kbd">Ctrl</span>+<span class="kbd">O</span> выделит постройку сам. До 64×64×64 блоков.</p>
        </div>
      </div>
    {:else}
      <div class="grid">
        {#each local as item (item.id + version)}
          {#if item.error}
            <div class="card broken">
              <span class="ph"><Icon name="alert" size={22} /></span>
              <span class="tt"><b>{item.title}</b><span class="muted">{item.error}</span></span>
              <button class="btn sm ghost" onclick={() => museum.localDelete(item.id).then(refresh)}><Icon name="trash" size={16} />Удалить</button>
            </div>
          {:else}
            <button class="card fx" onclick={() => (open = { kind: 'local', item })}>
              <Thumb key={'local:' + item.id + ':' + version} load={loadLocal(item)} alt={item.title} />
              <span class="tt"><b>{item.title}</b><span class="muted mono">{item.size.join('×')} · {ago(item.savedAt)}</span></span>
            </button>
          {/if}
        {/each}
      </div>
    {/if}
  {:else if site === null}
    <p class="muted">Загружаем музей…</p>
  {:else if siteError}
    <p class="muted">{siteError}</p>
  {:else if !site.length}
    <p class="muted">Пока ничего не выложено</p>
  {:else}
    <div class="grid">
      {#each site as c (c.id + version)}
        <button class="card fx" onclick={() => (open = { kind: 'site', id: c.id })}>
          <Thumb key={c.id} load={() => openBuild(c.id)} alt={c.title} />
          <span class="tt">
            <b>{c.title}</b>
            <span class="muted mono">
              <Icon name={c.visibility === 'all' ? 'globe' : 'friends'} size={12} />
              <Icon name="heart" size={12} />{c.likes} <Icon name="eye" size={12} />{c.views}
              {#if c.status === 'hidden'}<span class="tag">на проверке</span>{/if}
            </span>
          </span>
        </button>
      {/each}
    </div>
  {/if}
</section>

{#if open}<BuildSheet source={open} onclose={() => (open = null)} onchange={refresh} />{/if}

<style>
  .museum {
    padding: 18px;
    display: grid;
    gap: 12px;
  }
  .ch {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
  }
  .seg {
    display: inline-flex;
    gap: 2px;
    padding: 3px;
    border-radius: 10px;
    background: var(--fill);
  }
  .seg button {
    height: 28px;
    padding: 0 10px;
    border-radius: 8px;
    font-size: 12px;
    font-weight: 700;
    color: var(--ink-3);
  }
  .seg button.on {
    background: var(--fill-3);
    color: var(--ink);
  }
  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(150px, 1fr));
    gap: 10px;
  }
  .card {
    display: grid;
    text-align: left;
    border-radius: var(--r2);
    overflow: hidden;
    background: var(--fill);
  }
  .card:hover {
    background: var(--fill-2);
  }
  .tt {
    display: grid;
    gap: 2px;
    padding: 8px 10px 10px;
    min-width: 0;
  }
  .tt b {
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    font-size: 13px;
  }
  .tt .muted {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    font-size: 11px;
  }
  .broken {
    align-content: start;
    padding-bottom: 8px;
  }
  .broken .ph {
    display: grid;
    place-items: center;
    aspect-ratio: 16 / 10;
    color: var(--warn);
  }
  .how {
    display: flex;
    gap: 12px;
    align-items: flex-start;
    color: var(--ink-2);
  }
  .how p {
    margin: 4px 0 0;
    font-size: 13px;
    line-height: 1.6;
  }
</style>
