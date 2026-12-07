<script lang="ts">
  // Студия: recipes — выбор предмета: поиск по русскому и английскому названию, id, моду (с опечатками и в другой
  // раскладке), фильтр по моду, сетка иконок из модов сборки, недавние наверху. Теги — «любой из…».
  import Icon from '$lib/icons/Icon.svelte';
  import { useCtx } from './ctx.svelte';
  import ItemIcon from './ItemIcon.svelte';
  import { recentFirst, recentItems, rememberItem } from './recent';
  import type { ItemRow } from './types';

  let {
    title = 'Выбери предмет',
    tags = true,
    onpick,
    onclose,
  }: { title?: string; tags?: boolean; onpick: (id: string) => void; onclose: () => void } = $props();

  const c = useCtx();
  let text = $state('');
  let mod = $state('');
  let rows = $state<ItemRow[]>([]);
  let total = $state(0);
  let busy = $state(false);
  let hover = $state<string | null>(null);
  let input: HTMLInputElement | undefined = $state();
  let seq = 0;
  let recent = $state<string[]>(recentItems(c.slug));
  const recentShown = $derived(text.trim() || mod ? [] : recent.filter((id) => tags || !id.startsWith('#')).slice(0, 12));

  function pick(id: string) {
    recent = rememberItem(c.slug, id);
    onpick(id);
  }

  async function search() {
    const my = ++seq;
    busy = true;
    try {
      const p = await c.query<ItemRow>({ what: 'items', text, filter: mod, limit: 144 });
      if (my !== seq) return;
      const list = tags ? p.rows : p.rows.filter((r) => !r.id.startsWith('#'));
      rows = text.trim() ? recentFirst(list, (r) => r.id, recent) : list;
      total = p.total;
      c.need(recent);
    } catch {
      rows = [];
    } finally {
      if (my === seq) busy = false;
    }
  }

  $effect(() => {
    void c.rev;
    void text;
    void mod;
    const t = setTimeout(search, 180);
    return () => clearTimeout(t);
  });

  $effect(() => {
    input?.focus();
  });

  function key(e: KeyboardEvent) {
    if (e.key === 'Escape') onclose();
    if (e.key === 'Enter' && rows[0]) pick(rows[0].id);
  }
</script>

<!-- svelte-ignore a11y_click_events_have_key_events -->
<!-- svelte-ignore a11y_no_static_element_interactions -->
<div class="veil" onclick={onclose}>
  <div class="picker" onclick={(e) => e.stopPropagation()} role="dialog" aria-label={title} tabindex="-1">
    <div class="top">
      <b>{title}</b>
      <span class="grow"></span>
      <button class="btn sm ghost" onclick={onclose} aria-label="Закрыть"><Icon name="x" size={14} /></button>
    </div>
    <div class="search">
      <Icon name="search" size={15} />
      <input bind:this={input} class="input" bind:value={text} onkeydown={key} placeholder={tags ? 'Название по-русски или по-английски, id, мод, #тег' : 'Название по-русски или по-английски, id, мод'} />
    </div>
    <div class="mods">
      <button class="chip" class:on={!mod} onclick={() => (mod = '')}>Все</button>
      {#each c.o?.mods ?? [] as [id, name] (id)}
        <button class="chip" class:on={mod === id} onclick={() => (mod = id)}>{name}</button>
      {/each}
    </div>
    {#if recentShown.length}
      <div class="recent">
        <span class="lbl">Недавние</span>
        {#each recentShown as id (id)}
          <button class="cell" class:tagcell={id.startsWith('#')} onclick={() => pick(id)} onmouseenter={() => (hover = id)} onfocus={() => (hover = id)}>
            <ItemIcon {id} size={28} />
          </button>
        {/each}
      </div>
    {/if}
    <div class="grid" class:busy>
      {#each rows as r (r.id)}
        <button class="cell" class:tagcell={r.id.startsWith('#')} onclick={() => pick(r.id)} onmouseenter={() => (hover = r.id)} onfocus={() => (hover = r.id)}>
          {#if r.id.startsWith('#')}
            <ItemIcon id={r.id} size={28} />
            <i>#{r.tagSize}</i>
          {:else}
            <ItemIcon id={r.id} size={32} />
          {/if}
        </button>
      {:else}
        <p class="empty">{busy ? 'Ищу…' : 'Ничего не нашлось.'}</p>
      {/each}
    </div>
    <div class="foot">
      {#if hover}
        <b>{c.name(hover)}</b><code>{hover}</code>
      {:else}
        <span class="muted">{total > rows.length ? `Показаны ${rows.length} из ${total} — уточни поиск` : `${total} найдено`}</span>
      {/if}
    </div>
  </div>
</div>

<style>
  .veil {
    position: fixed;
    inset: 0;
    z-index: var(--z-modal, 50);
    background: rgba(5, 8, 14, 0.55);
    display: grid;
    place-items: center;
  }
  .picker {
    width: min(640px, calc(100vw - 40px));
    max-height: min(620px, calc(100vh - 60px));
    display: flex;
    flex-direction: column;
    background: var(--bg-2);
    border: 1px solid var(--line-2);
    border-radius: 18px;
    box-shadow: 0 30px 80px rgba(0, 0, 0, 0.5);
    overflow: hidden;
  }
  .top {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 14px 16px 6px;
    font-size: 15px;
  }
  .grow {
    flex: 1;
  }
  .search {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 4px 16px 8px;
    color: var(--ink-3);
  }
  .search .input {
    flex: 1;
  }
  .mods {
    display: flex;
    gap: 6px;
    padding: 0 16px 10px;
    overflow-x: auto;
    scrollbar-width: none;
  }
  .mods .chip {
    flex: none;
  }
  .recent {
    display: flex;
    align-items: center;
    gap: 4px;
    padding: 8px 16px;
    border-top: 1px solid var(--line);
    overflow-x: auto;
    scrollbar-width: none;
  }
  .recent .lbl {
    flex: none;
    font-size: 11px;
    font-weight: 800;
    letter-spacing: 0.1em;
    text-transform: uppercase;
    color: var(--ink-3);
    margin-right: 6px;
  }
  .recent .cell {
    flex: none;
    width: 40px;
  }
  .grid {
    flex: 1;
    overflow-y: auto;
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(48px, 1fr));
    gap: 4px;
    padding: 10px 16px;
    border-top: 1px solid var(--line);
    align-content: start;
    min-height: 200px;
  }
  .grid.busy {
    opacity: 0.7;
  }
  .cell {
    position: relative;
    aspect-ratio: 1;
    display: grid;
    place-items: center;
    border-radius: 6px;
    background: #8b8b8b;
    box-shadow:
      inset 2px 2px 0 #373737,
      inset -2px -2px 0 #fff;
    border: 0;
    cursor: pointer;
  }
  .cell:hover,
  .cell:focus-visible {
    background: #a5a5a5;
    outline: 2px solid var(--ac);
    outline-offset: 1px;
  }
  .cell i {
    position: absolute;
    right: 3px;
    bottom: 1px;
    font-style: normal;
    font-size: 10px;
    font-weight: 800;
    color: #fff;
    text-shadow: 1px 1px 0 #3f3f3f;
  }
  .empty {
    grid-column: 1 / -1;
    color: var(--ink-3);
    padding: 30px 0;
    text-align: center;
  }
  .foot {
    display: flex;
    gap: 10px;
    align-items: baseline;
    padding: 10px 16px 14px;
    border-top: 1px solid var(--line);
    font-size: 13px;
    min-height: 40px;
  }
  .foot code {
    color: var(--ink-3);
    font-family: var(--f-mono);
    font-size: 12px;
  }
  .muted {
    color: var(--ink-3);
  }
</style>
