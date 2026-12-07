<!-- Выбор предмета из модов сборки: поиск по названию (русскому и английскому), id и тегу, фильтр по моду, недавние. -->
<script lang="ts">
  import Icon from '$lib/icons/Icon.svelte';
  import { onMount } from 'svelte';
  import { api } from './api';
  import { toBody } from './toBody';
  import ItemIcon from './ItemIcon.svelte';
  import { ns, prettyId, validItemId } from './logic';
  import type { ItemRef, ModInfo } from './types';

  let {
    slug,
    title = 'Предмет',
    mods,
    initial = null,
    withCount = true,
    allowTags = false,
    onpick,
    onclose,
  }: {
    slug: string;
    title?: string;
    mods: ModInfo[];
    initial?: ItemRef | null;
    withCount?: boolean;
    allowTags?: boolean;
    onpick: (it: ItemRef) => void;
    onclose: () => void;
  } = $props();

  const RECENT_KEY = 'vorda.studio.quests.recent';
  let text = $state('');
  let filter = $state('');
  let rows = $state<{ id: string; tagSize?: number }[]>([]);
  let total = $state(0);
  let names = $state<Record<string, string>>({});
  let loading = $state(true);
  let error = $state('');
  let sel = $state<string | null>(null);
  let count = $state(1);
  let recent = $state<string[]>([]);
  let input: HTMLInputElement;
  let timer: ReturnType<typeof setTimeout> | null = null;
  let ticket = 0;

  const modName = (n: string) => (n === 'minecraft' ? 'Minecraft' : (mods.find((m) => m.id === n)?.name ?? n));
  const shownMods = $derived(['minecraft', ...mods.map((m) => m.id).filter((m) => m !== 'minecraft')].slice(0, 14));
  const nameOf = (id: string) => names[id] ?? prettyId(id);

  async function search() {
    const my = ++ticket;
    loading = true;
    error = '';
    try {
      const p = await api.items(slug, text, filter, 0, 120);
      if (my !== ticket) return;
      rows = allowTags ? p.rows : p.rows.filter((r) => !r.id.startsWith('#'));
      total = p.total;
      names = { ...names, ...p.names };
    } catch (e) {
      if (my === ticket) error = e instanceof Error ? e.message : String(e);
    } finally {
      if (my === ticket) loading = false;
    }
  }

  function schedule() {
    if (timer) clearTimeout(timer);
    timer = setTimeout(search, 180);
  }

  function choose() {
    const id = sel ?? (validItemId(text.trim()) ? text.trim() : null);
    if (!id) return;
    recent = [id, ...recent.filter((r) => r !== id)].slice(0, 10);
    try {
      localStorage.setItem(RECENT_KEY, JSON.stringify(recent));
    } catch {
      /* без недавних */
    }
    onpick({ id, count: Math.max(1, Math.floor(count) || 1) });
  }

  function key(e: KeyboardEvent) {
    if (e.key === 'Escape') onclose();
    if (e.key === 'Enter' && (sel || validItemId(text.trim()))) choose();
  }

  onMount(() => {
    try {
      recent = JSON.parse(localStorage.getItem(RECENT_KEY) ?? '[]').filter((x: unknown) => typeof x === 'string').slice(0, 10);
    } catch {
      recent = [];
    }
    if (initial) {
      sel = initial.id;
      count = initial.count || 1;
    }
    input?.focus();
    void search();
  });
</script>

<svelte:window onkeydown={key} />

<div class="scrim" use:toBody onpointerdown={(e) => e.target === e.currentTarget && onclose()} role="presentation">
  <div class="dlg panel" role="dialog" aria-modal="true" aria-labelledby="ip-h">
    <header>
      <h3 id="ip-h" class="disp">{title}</h3>
      <span class="tag">из модов этой сборки{total ? ` · найдено ${total}` : ''}</span>
      <span class="grow"></span>
      <button class="btn sm ghost fx" onclick={onclose}>Esc</button>
    </header>
    <label class="search">
      <Icon name="search" size={16} />
      <input bind:this={input} class="bare" bind:value={text} oninput={schedule} placeholder="«железо», «iron», id или #тег" />
    </label>
    <div class="chips">
      <button class="chip fx" class:on={!filter} onclick={() => ((filter = ''), search())}>Все</button>
      {#each shownMods as m (m)}
        <button class="chip fx" class:on={filter === m} onclick={() => ((filter = m), search())}>{modName(m)}</button>
      {/each}
    </div>
    <div class="body scroll">
      {#if recent.length && !text && !filter}
        <div class="lbl">Недавние</div>
        <div class="grid">
          {#each recent as id (id)}
            <button class="cell fx" class:on={sel === id} title="{nameOf(id)} · {id}" onclick={() => (sel = id)} ondblclick={choose}><ItemIcon {slug} {id} size={32} /></button>
          {/each}
        </div>
      {/if}
      <div class="lbl">{loading ? 'Ищу…' : rows.length ? 'Найдено' : 'Ничего не нашлось'}</div>
      {#if error}<p class="err small">{error}</p>{/if}
      <div class="grid">
        {#each rows as r (r.id)}
          <button class="cell fx" class:on={sel === r.id} class:tagc={r.id.startsWith('#')} title="{nameOf(r.id)} · {r.id}" onclick={() => (sel = r.id)} ondblclick={choose}>
            {#if r.id.startsWith('#')}<span class="tg mono">#{r.tagSize ?? ''}</span>{:else}<ItemIcon {slug} id={r.id} size={32} />{/if}
          </button>
        {/each}
      </div>
    </div>
    <footer>
      {#if sel}
        <ItemIcon {slug} id={sel} size={30} />
        <div class="what">
          <b>{nameOf(sel)}</b>
          <small class="mono">{sel} · {modName(ns(sel))}</small>
        </div>
      {:else if validItemId(text.trim())}
        <div class="what"><b>Свой id</b><small class="mono">{text.trim()}</small></div>
      {:else}
        <div class="what muted small">Выбери предмет (двойной щелчок — сразу)</div>
      {/if}
      <span class="grow"></span>
      {#if withCount}
        <label class="cnt"><span class="small muted">Количество</span><input class="input mono" type="number" min="1" max="100000" bind:value={count} /></label>
      {/if}
      <button class="btn primary fx" disabled={!sel && !validItemId(text.trim())} onclick={choose}>Выбрать</button>
    </footer>
  </div>
</div>

<style>
  .scrim {
    position: fixed;
    inset: 0;
    z-index: 60;
    background: rgba(3, 4, 6, 0.72);
    backdrop-filter: blur(6px);
    display: grid;
    place-items: center;
  }
  .dlg {
    width: min(860px, calc(100vw - 48px));
    max-height: calc(100vh - 80px);
    display: grid;
    grid-template-rows: auto auto auto minmax(0, 1fr) auto;
    gap: 12px;
    padding: 18px 20px;
  }
  header,
  footer {
    display: flex;
    align-items: center;
    gap: 10px;
  }
  h3 {
    margin: 0;
    font-size: 18px;
  }
  .grow {
    flex: 1;
  }
  .search {
    display: flex;
    align-items: center;
    gap: 10px;
    height: 42px;
    padding: 0 14px;
    border-radius: 12px;
    background: var(--fill-2);
    box-shadow: inset 0 0 0 1px var(--line-2);
    color: var(--ink-3);
  }
  .bare {
    flex: 1;
    background: none;
    border: 0;
    outline: 0;
    color: var(--ink);
    font: inherit;
    font-size: 14px;
  }
  .chips {
    display: flex;
    gap: 6px;
    flex-wrap: wrap;
  }
  .body {
    min-height: 220px;
    overflow: auto;
  }
  .lbl {
    margin: 4px 0 8px;
  }
  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(62px, 1fr));
    gap: 8px;
    margin-bottom: 12px;
  }
  .cell {
    aspect-ratio: 1;
    border: 0;
    border-radius: 12px;
    background: #12141b;
    box-shadow: inset 0 0 0 1px var(--line-2);
    display: grid;
    place-items: center;
    cursor: pointer;
  }
  .cell.on {
    box-shadow: inset 0 0 0 2px #ffc44d;
    background: #211c12;
  }
  .tg {
    font-size: 12px;
    color: var(--ink-3);
  }
  footer {
    padding: 10px 12px;
    border-radius: 14px;
    background: var(--fill-2);
  }
  .what {
    display: grid;
    min-width: 0;
  }
  .what small {
    color: var(--ink-3);
    font-size: 11.5px;
  }
  .cnt {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .cnt input {
    width: 84px;
  }
  .err {
    color: #ff9b9b;
  }
</style>
