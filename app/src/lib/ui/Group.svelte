<!-- Сворачиваемая группа настроек с заголовком. id — запоминает, свёрнута ли (localStorage `ui.group.<id>`).
     count — бейдж в заголовке, actions — кнопки справа в заголовке. Общий контрол Студии (lib/ui). -->
<script lang="ts">
  import Icon from '$lib/icons/Icon.svelte';
  import type { Snippet } from 'svelte';

  let {
    title,
    open = true,
    id,
    hint,
    count,
    actions,
    children,
  }: {
    title: string;
    open?: boolean;
    id?: string;
    hint?: string;
    count?: number | string;
    actions?: Snippet;
    children: Snippet;
  } = $props();

  const KEY = (x: string) => `ui.group.${x}`;
  function initial(): boolean {
    if (!id) return open;
    const v = localStorage.getItem(KEY(id));
    return v === null ? open : v === '1';
  }
  let shown = $state(initial());
  function toggle() {
    shown = !shown;
    if (id) localStorage.setItem(KEY(id), shown ? '1' : '0');
  }
</script>

<section class="grp" class:open={shown}>
  <header>
    <button type="button" class="hd" aria-expanded={shown} onclick={toggle}>
      <span class="chev"><Icon name={shown ? 'up' : 'down'} size={12} /></span>
      <span class="t">{title}</span>
      {#if count !== undefined && count !== ''}<span class="cnt">{count}</span>{/if}
    </button>
    {#if actions}<div class="act">{@render actions()}</div>{/if}
  </header>
  {#if shown}
    {#if hint}<p class="hint">{hint}</p>{/if}
    <div class="body">{@render children()}</div>
  {/if}
</section>

<style>
  .grp {
    display: grid;
    gap: 10px;
    min-width: 0;
    padding: 10px 12px 12px;
    border-radius: 12px;
    background: var(--fill);
    box-shadow: inset 0 0 0 1px var(--line);
  }
  .grp:not(.open) {
    padding-bottom: 10px;
  }
  header {
    display: flex;
    align-items: center;
    gap: 8px;
    min-width: 0;
  }
  .hd {
    flex: 1;
    min-width: 0;
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 0;
    border: 0;
    background: none;
    color: var(--ink);
    font-weight: 700;
    font-size: 12.5px;
    letter-spacing: 0.02em;
    text-align: left;
    cursor: pointer;
  }
  .chev {
    display: grid;
    place-items: center;
    width: 18px;
    height: 18px;
    border-radius: 6px;
    color: var(--ink-3);
  }
  .hd:hover .chev {
    background: var(--fill-2);
    color: var(--ink);
  }
  .t {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .cnt {
    flex: none;
    padding: 1px 7px;
    border-radius: 999px;
    background: var(--fill-2);
    color: var(--ink-2);
    font-size: 11px;
    font-weight: 650;
  }
  .act {
    flex: none;
    display: flex;
    gap: 4px;
  }
  .hint {
    margin: -4px 0 0;
    color: var(--ink-3);
    font-size: 12px;
    line-height: 1.4;
  }
  .body {
    display: grid;
    gap: 10px;
    min-width: 0;
  }
</style>
