<script lang="ts">
  // Журнал правок: кто что поменял, по разделам и людям. Любую правку можно отменить — свою или друга.
  import Avatar from '$lib/components/Avatar.svelte';
  import Icon from '$lib/icons/Icon.svelte';
  import type { AvatarId } from '$lib/bridge';
  import { colorOf, journalRows, MODULE_TITLE, timeText } from './logic';
  import type { DuoSession } from './session.svelte';
  import type { ModuleId } from './types';
  import { MODULES } from './types';

  let { s }: { s: DuoSession } = $props();
  let m = $state<ModuleId | null>(null);
  let by = $state<string | null>(null);
  let shown = $state(60);

  const rows = $derived(journalRows(s.journal, { m, by }));
  const authors = $derived([...new Set(s.journal.map((o) => o.by))]);
  const usedModules = $derived(MODULES.filter((x) => s.journal.some((o) => o.m === x)));
  const avatarOf = (nick: string): AvatarId => s.members.find((x) => x.nick === nick)?.avatar ?? 'traveler';
  let busy = $state<number | null>(null);

  async function undo(seq: number) {
    busy = seq;
    try {
      await s.undo(seq);
    } finally {
      busy = null;
    }
  }
</script>

<div class="jr">
  <div class="filters">
    <button class="chip" class:on={!m} onclick={() => (m = null)}>Все разделы</button>
    {#each usedModules as x (x)}
      <button class="chip" class:on={m === x} onclick={() => (m = m === x ? null : x)}>{MODULE_TITLE[x]}</button>
    {/each}
    {#if authors.length > 1}
      <span class="sep"></span>
      {#each authors as a (a)}
        <button class="chip" class:on={by === a} onclick={() => (by = by === a ? null : a)}>
          <i class="dot" style:background={colorOf(a)}></i>{a === s.me.nick ? 'Мои' : a}
        </button>
      {/each}
    {/if}
  </div>

  {#if !rows.length}
    <p class="empty">Правок пока нет. Всё, что вы поменяете в Студии, появится здесь — с автором и временем.</p>
  {:else}
    <ol>
      {#each rows.slice(0, shown) as r (r.op.seq)}
        <li class:undone={r.undone} class:undo={!!r.op.undoes}>
          <Avatar id={avatarOf(r.op.by)} size={24} />
          <div class="tx">
            <span class="lb">{r.op.label || r.op.path}</span>
            <small>
              <b style:color={colorOf(r.op.by)}>{r.op.by === s.me.nick ? 'ты' : r.op.by}</b>
              · {MODULE_TITLE[r.op.m]} · {timeText(r.op.at)}
              {#if r.undone}· <em>отменено</em>{/if}
            </small>
          </div>
          {#if r.canUndo}
            <button class="btn sm ghost" disabled={busy !== null || s.status !== 'live'} onclick={() => undo(r.op.seq)} title="Вернуть как было до этой правки">
              <Icon name="undo" size={14} />Отменить
            </button>
          {/if}
        </li>
      {/each}
    </ol>
    {#if rows.length > shown}
      <button class="btn sm ghost more" onclick={() => (shown += 100)}>Показать ещё {Math.min(100, rows.length - shown)}</button>
    {/if}
  {/if}
</div>

<style>
  .jr {
    display: grid;
    gap: 10px;
  }
  .filters {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    align-items: center;
  }
  .sep {
    width: 1px;
    height: 18px;
    background: var(--line-2);
    margin: 0 4px;
  }
  .dot {
    display: inline-block;
    width: 8px;
    height: 8px;
    border-radius: 50%;
    margin-right: 6px;
  }
  ol {
    list-style: none;
    margin: 0;
    padding: 0;
    display: grid;
    gap: 2px;
    max-height: 340px;
    overflow: auto;
  }
  li {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 7px 8px;
    border-radius: var(--r1);
  }
  li:hover {
    background: var(--fill);
  }
  .tx {
    flex: 1;
    min-width: 0;
    display: grid;
    gap: 1px;
  }
  .lb {
    font-size: 13px;
    overflow-wrap: anywhere;
  }
  small {
    color: var(--ink-4);
    font-size: 11.5px;
  }
  small b {
    font-weight: 600;
  }
  li.undone .lb {
    text-decoration: line-through;
    color: var(--ink-4);
  }
  li.undo .lb {
    color: var(--ink-3);
  }
  .empty {
    color: var(--ink-4);
    font-size: 13px;
    margin: 4px 0;
  }
  .more {
    justify-self: start;
  }
</style>
