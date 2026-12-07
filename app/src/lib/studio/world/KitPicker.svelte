<!-- Поиск предмета для стартового набора: русское и английское название, id, мод, с опечатками (общий поиск Студии).
     Пустой запрос — недавние предметы; при поиске недавние, которые подходят, наверху. -->
<script lang="ts">
  import { api, nameOf, rememberNames } from './api';
  import { fullId, loadRecent, plainName, withRecent } from './items';
  import Slot from './Slot.svelte';

  let {
    slug,
    onpick,
    onclose,
    only,
    recentKey,
    placeholder = 'Хлеб, bread, farmersdelight…',
  }: {
    slug: string;
    onpick: (id: string) => void;
    onclose: () => void;
    /** только такие id (блоки для редактора карты) */
    only?: (id: string) => boolean;
    /** свой список «недавних» (по умолчанию — предметы набора) */
    recentKey?: string;
    placeholder?: string;
  } = $props();

  let text = $state('');
  let rows = $state<string[]>([]);
  let total = $state(0);
  let busy = $state(false);
  let error = $state('');
  let active = $state(0);
  let names = $state(0); // перерисовать подписи, когда пришли названия
  const recent = $derived(loadRecent(recentKey ?? slug).filter((id) => !only || only(id)));
  let seq = 0;
  let input = $state<HTMLInputElement>();

  $effect(() => {
    input?.focus();
  });

  $effect(() => {
    const q = text.trim();
    const my = ++seq;
    if (!q) {
      rows = recent;
      total = recent.length;
      error = '';
      busy = false;
      return;
    }
    busy = true;
    const t = setTimeout(async () => {
      try {
        const page = await api.items(slug, q, 0, only ? 160 : 40);
        if (my !== seq) return;
        rememberNames(page.names);
        names++;
        const ids = page.rows.filter((r) => !r.id.startsWith('#')).map((r) => r.id).filter((id) => !only || only(id)).slice(0, 40);
        rows = withRecent(ids, recent);
        total = only ? rows.length : page.total;
        error = '';
        active = 0;
      } catch (e) {
        if (my === seq) error = (e as Error).message;
      } finally {
        if (my === seq) busy = false;
      }
    }, 140);
    return () => clearTimeout(t);
  });

  const label = (id: string) => {
    void names;
    return nameOf(id) ?? plainName(id);
  };

  function key(e: KeyboardEvent) {
    if (e.key === 'Escape') onclose();
    else if (e.key === 'ArrowDown') {
      active = Math.min(rows.length - 1, active + 1);
      e.preventDefault();
    } else if (e.key === 'ArrowUp') {
      active = Math.max(0, active - 1);
      e.preventDefault();
    } else if (e.key === 'Enter') {
      const typed = /^[a-z0-9_.-]+(:[a-z0-9_./-]+)?$/.test(text.trim()) ? fullId(text) : '';
      const id = rows[active] ?? (typed && (!only || only(typed)) ? typed : '');
      if (id) onpick(id);
    }
  }
</script>

<div class="kp">
  <input bind:this={input} class="input sm" {placeholder} aria-label={only ? 'Найти блок' : 'Найти предмет'} bind:value={text} onkeydown={key} />
  <div class="res" role="listbox" aria-label="Предметы">
    {#if !text.trim() && rows.length}<span class="cap">Недавние</span>{/if}
    {#each rows as id, i (id)}
      <button class="it" class:on={i === active} role="option" aria-selected={i === active} onmouseenter={() => (active = i)} onclick={() => onpick(id)}>
        <Slot {slug} {id} size={30} ontick={() => names++} />
        <span class="nm"><b>{label(id)}</b><small class="id">{id}</small></span>
      </button>
    {:else}
      <p class="muted tiny">{busy ? 'Ищу…' : error || (text.trim() ? 'Ничего не нашлось. Можно ввести id целиком и нажать Enter.' : 'Начни вводить название — по-русски, по-английски или id.')}</p>
    {/each}
    {#if total > rows.length && text.trim()}<p class="muted tiny">Показаны первые {rows.length} из {total} — уточни запрос.</p>{/if}
  </div>
</div>

<style>
  .kp {
    display: grid;
    gap: 6px;
    padding: 8px;
    border: 1px solid var(--line);
    border-radius: var(--r2);
    background: var(--bg-3);
  }
  .res {
    display: grid;
    gap: 2px;
    max-height: 260px;
    overflow: auto;
  }
  .cap {
    font-size: 11px;
    color: var(--ink-3);
    text-transform: uppercase;
    letter-spacing: 0.04em;
    padding: 2px 4px;
  }
  .it {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 3px 6px;
    border-radius: 6px;
    text-align: left;
    background: none;
    border: 0;
    color: inherit;
    cursor: pointer;
    min-width: 0;
  }
  .it.on {
    background: rgba(255, 255, 255, 0.06);
  }
  .nm {
    display: grid;
    min-width: 0;
    flex: 1;
  }
  .nm b {
    font-weight: 600;
    font-size: 13px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .id {
    font-family: var(--f-mono);
    font-size: 10.5px;
    color: var(--ink-3);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .tiny {
    font-size: 11.5px;
    padding: 4px;
  }
</style>
