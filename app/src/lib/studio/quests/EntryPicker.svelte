<!-- Выбор из справочника сборки: мобы, достижения, биомы, постройки, измерения, статистика.
     Русское название, описание, id серым; поиск с опечатками, фильтр по моду, недавние наверху; достижения — по вкладкам. -->
<script lang="ts">
  import Icon from '$lib/icons/Icon.svelte';
  import type { IconName } from '$lib/icons/icons';
  import { onMount } from 'svelte';
  import { toBody } from './toBody';
  import ItemIcon from './ItemIcon.svelte';
  import type { Reg } from './registry';
  import { find, recentOf, remember } from './search';
  import type { RegEntry, RegKind } from './types';

  let {
    slug,
    kind,
    reg,
    title,
    initial = '',
    freeId = true,
    onpick,
    onclose,
  }: {
    slug: string;
    kind: RegKind;
    reg: Reg | null;
    title: string;
    initial?: string;
    /** можно вписать свой id, которого нет в списке */
    freeId?: boolean;
    onpick: (e: RegEntry) => void;
    onclose: () => void;
  } = $props();

  const GLYPH: Record<RegKind, IconName> = { entities: 'skull', advancements: 'trophy', biomes: 'globe', structures: 'map', dimensions: 'globe', stats: 'gauge' };
  const HINT: Record<RegKind, string> = {
    entities: '«зомби», «zombie», «скелет»',
    advancements: '«каменный век», «diamonds», мод',
    biomes: '«лес», «jungle», «любой лес»',
    structures: '«деревня», «крепость», «village»',
    dimensions: '«незер», «энд», мод',
    stats: '«пройдено», «прыжки», «рыба»',
  };

  let text = $state('');
  let filter = $state('');
  let sel = $state<string>('');
  let recent = $state<string[]>([]);
  let input: HTMLInputElement;

  const all = $derived<(RegEntry & { modName: string })[]>((reg?.list(kind) ?? []).map((e) => ({ ...e, modName: reg?.modName(e.mod) ?? e.mod })));
  const mods = $derived([...new Set(all.map((e) => e.mod))].sort((a, b) => (a === 'minecraft' ? -1 : b === 'minecraft' ? 1 : a.localeCompare(b))));
  const rows = $derived(find(filter ? all.filter((e) => e.mod === filter) : all, text, recent, 400));
  // достижения — по вкладкам (если не ищем)
  const groups = $derived.by(() => {
    if (kind !== 'advancements' || text.trim()) return [{ name: '', list: rows }];
    const m = new Map<string, typeof rows>();
    const rec = rows.filter((e) => recent.includes(e.id));
    for (const e of rows) {
      if (recent.includes(e.id)) continue;
      const t = e.tab || 'Без вкладки';
      if (!m.has(t)) m.set(t, []);
      m.get(t)!.push(e);
    }
    return [...(rec.length ? [{ name: 'Недавние', list: rec }] : []), ...[...m].map(([name, list]) => ({ name, list }))];
  });
  const picked = $derived(all.find((e) => e.id === sel));
  const free = $derived(freeId && !picked && /^#?[a-z0-9_.-]+:[a-z0-9_./-]+$/.test(text.trim()) ? text.trim() : '');

  function choose(e?: RegEntry) {
    const x = e ?? picked ?? (free ? { id: free, name: free, en: free, mod: free.replace(/^#/, '').split(':')[0] } : null);
    if (!x) return;
    recent = remember(kind, x.id);
    onpick(x);
  }

  function key(e: KeyboardEvent) {
    if (e.key === 'Escape') onclose();
    if (e.key === 'Enter') choose(picked ?? (rows.length === 1 ? rows[0] : undefined));
  }

  onMount(() => {
    recent = recentOf(kind);
    sel = initial;
    input?.focus();
  });
</script>

<svelte:window onkeydown={key} />

<div class="scrim" use:toBody onpointerdown={(e) => e.target === e.currentTarget && onclose()} role="presentation">
  <div class="dlg panel" role="dialog" aria-modal="true" aria-labelledby="ep-h">
    <header>
      <h3 id="ep-h" class="disp">{title}</h3>
      <span class="tag">из этой сборки · {all.length}</span>
      <span class="grow"></span>
      <button class="btn sm ghost fx" onclick={onclose}>Esc</button>
    </header>
    <label class="search">
      <Icon name="search" size={16} />
      <input bind:this={input} class="bare" bind:value={text} placeholder={HINT[kind]} />
    </label>
    {#if mods.length > 1}
      <div class="chips">
        <button class="chip fx" class:on={!filter} onclick={() => (filter = '')}>Все</button>
        {#each mods as m (m)}
          <button class="chip fx" class:on={filter === m} onclick={() => (filter = m)}>{reg?.modName(m) ?? m}</button>
        {/each}
      </div>
    {/if}
    <div class="body scroll">
      {#if !reg}
        <p class="muted small">Справочник сборки ещё читается или недоступен в этой версии лаунчера. Можно вписать id вручную.</p>
      {:else if !rows.length}
        <p class="muted small">Ничего не нашлось{free ? ' — возьму id как есть' : ''}.</p>
      {/if}
      {#each groups as g (g.name)}
        {#if g.name}<div class="lbl">{g.name}</div>{/if}
        {#each g.list as e (e.id)}
          <button class="row fx" class:on={sel === e.id} onclick={() => (sel = e.id)} ondblclick={() => choose(e)}>
            <ItemIcon {slug} id={e.icon} size={28} fallback={GLYPH[kind]} />
            <span class="txt">
              <b>{e.name}{#if e.frame === 'challenge'}<span class="fr"> · испытание</span>{:else if e.frame === 'goal'}<span class="fr"> · цель</span>{/if}</b>
              {#if e.desc}<span class="desc">{e.desc}</span>{/if}
              <small class="mono">{e.id}{e.mod !== 'minecraft' ? ` · ${e.modName}` : ''}</small>
            </span>
          </button>
        {/each}
      {/each}
    </div>
    <footer>
      {#if picked}
        <div class="what"><b>{picked.name}</b><small class="mono">{picked.id}</small></div>
      {:else if free}
        <div class="what"><b>Свой id</b><small class="mono">{free}</small></div>
      {:else}
        <div class="what muted small">Выбери из списка (двойной щелчок — сразу)</div>
      {/if}
      <span class="grow"></span>
      <button class="btn primary fx" disabled={!picked && !free} onclick={() => choose()}>Выбрать</button>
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
    width: min(720px, calc(100vw - 48px));
    height: min(760px, calc(100vh - 80px));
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
    max-height: 64px;
    overflow: auto;
  }
  .body {
    overflow: auto;
    display: grid;
    align-content: start;
    gap: 4px;
  }
  .lbl {
    margin: 10px 0 4px;
  }
  .row {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 8px 10px;
    border: 0;
    border-radius: 10px;
    background: transparent;
    color: var(--ink);
    text-align: left;
    cursor: pointer;
  }
  .row:hover {
    background: var(--fill-2);
  }
  .row.on {
    background: #211c12;
    box-shadow: inset 0 0 0 2px #ffc44d;
  }
  .txt {
    display: grid;
    min-width: 0;
    gap: 1px;
  }
  .txt b {
    font-weight: 600;
    font-size: 13.5px;
  }
  .fr {
    color: #d6a1ff;
    font-weight: 500;
    font-size: 12px;
  }
  .desc {
    color: var(--ink-2);
    font-size: 12px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .txt small,
  .what small {
    color: var(--ink-3);
    font-size: 11px;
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
</style>
