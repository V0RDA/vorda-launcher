<!-- Выбор предмета из модов сборки: поиск по-русски и по-английски, по id и моду, с опечатками и в другой раскладке;
     фильтр по моду, недавние наверху. #теги — поиском ядра. Можно взять свою картинку (для иконок квеста и главы). -->
<script lang="ts">
  import Icon from '$lib/icons/Icon.svelte';
  import { onMount } from 'svelte';
  import { api } from './api';
  import { toBody } from './toBody';
  import ItemIcon from './ItemIcon.svelte';
  import { ns, prettyId, validItemId } from './logic';
  import { pickPicture } from './picture';
  import type { Reg } from './registry';
  import { find, recentOf, remember } from './search';
  import type { ItemRef, ModInfo, RegEntry } from './types';

  let {
    slug,
    title = 'Предмет',
    mods,
    reg = null,
    initial = null,
    withCount = true,
    allowTags = false,
    picture = null,
    onpick,
    onclose,
  }: {
    slug: string;
    title?: string;
    mods: ModInfo[];
    reg?: Reg | null;
    initial?: ItemRef | null;
    withCount?: boolean;
    allowTags?: boolean;
    /** название для своей картинки; null — кнопки «Своя картинка» нет */
    picture?: string | null;
    onpick: (it: ItemRef) => void;
    onclose: () => void;
  } = $props();

  const RECENT = 'items';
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

  const modName = (n: string) => reg?.modName(n) ?? (n === 'minecraft' ? 'Minecraft' : (mods.find((m) => m.id === n)?.name ?? prettyId(n)));
  const shownMods = $derived(['minecraft', ...mods.map((m) => m.id).filter((m) => m !== 'minecraft')].slice(0, 16));
  const nameOf = (id: string) => reg?.itemNames.get(id) ?? names[id] ?? prettyId(id);

  // справочник: предметы с названием мода — для поиска «create шестерня»
  const pool = $derived<(RegEntry & { modName: string })[]>(reg ? reg.items.map((e) => ({ ...e, modName: modName(e.mod) })) : []);

  async function search() {
    const my = ++ticket;
    error = '';
    const q = text.trim();
    // свой поиск по справочнику — сразу, с опечатками; теги и старое ядро — через ядро
    if (reg && !q.startsWith('#')) {
      const list = filter ? pool.filter((e) => e.mod === filter) : pool;
      const found = find(list, q, recent, 240);
      rows = found.map((e) => ({ id: e.id }));
      total = q ? found.length : list.length;
      loading = false;
      if (!allowTags || q) return;
    }
    loading = true;
    try {
      const p = await api.items(slug, q, filter, 0, 120);
      if (my !== ticket) return;
      const got = allowTags ? p.rows : p.rows.filter((r) => !r.id.startsWith('#'));
      // со справочником ядро добавляет только теги
      rows = reg ? [...got.filter((r) => r.id.startsWith('#')), ...rows] : got;
      if (!reg) total = p.total;
      names = { ...names, ...p.names };
    } catch (e) {
      if (my === ticket) error = e instanceof Error ? e.message : String(e);
    } finally {
      if (my === ticket) loading = false;
    }
  }

  function schedule() {
    if (timer) clearTimeout(timer);
    timer = setTimeout(search, reg ? 60 : 180);
  }

  function choose() {
    const id = sel ?? (validItemId(text.trim()) ? text.trim() : null);
    if (!id) return;
    recent = remember(RECENT, id);
    onpick({ id, count: Math.max(1, Math.floor(count) || 1) });
  }

  let uploading = $state(false);
  async function upload() {
    uploading = true;
    error = '';
    try {
      const it = await pickPicture(slug, picture ?? '');
      if (it) onpick(it);
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    } finally {
      uploading = false;
    }
  }

  function key(e: KeyboardEvent) {
    if (e.key === 'Escape') onclose();
    if (e.key === 'Enter' && (sel || validItemId(text.trim()))) choose();
  }

  onMount(() => {
    recent = recentOf(RECENT);
    if (initial && !initial.texture) {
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
      <span class="tag">из модов этой сборки{total ? ` · ${total}` : ''}</span>
      <span class="grow"></span>
      {#if picture !== null}
        <button class="btn sm fx" disabled={uploading} onclick={upload} title="PNG, квадрат от 16 до 512 точек"><Icon name="image" size={14} />{uploading ? 'Кладу…' : 'Своя картинка'}</button>
      {/if}
      <button class="btn sm ghost fx" onclick={onclose}>Esc</button>
    </header>
    <label class="search">
      <Icon name="search" size={16} />
      <input bind:this={input} class="bare" bind:value={text} oninput={schedule} placeholder="«железо», «iron», «желзо», id, мод{allowTags ? ' или #тег' : ''}" />
    </label>
    <div class="chips">
      <button class="chip fx" class:on={!filter} onclick={() => ((filter = ''), search())}>Все</button>
      {#each shownMods as m (m)}
        <button class="chip fx" class:on={filter === m} onclick={() => ((filter = m), search())}>{modName(m)}</button>
      {/each}
    </div>
    <div class="body scroll">
      {#if recent.length && !text && !filter && !reg}
        <div class="lbl">Недавние</div>
        <div class="grid">
          {#each recent as id (id)}
            <button class="cell fx" class:on={sel === id} title="{nameOf(id)} · {id}" onclick={() => (sel = id)} ondblclick={choose}>
              <ItemIcon {slug} {id} size={32} /><span class="nm">{nameOf(id)}</span>
            </button>
          {/each}
        </div>
      {/if}
      <div class="lbl">{loading && !rows.length ? 'Ищу…' : rows.length ? (text ? 'Найдено' : reg && recent.length ? 'Недавние и все' : 'Все') : 'Ничего не нашлось'}</div>
      {#if error}<p class="err small">{error}</p>{/if}
      <div class="grid">
        {#each rows as r (r.id)}
          <button class="cell fx" class:on={sel === r.id} class:rec={!text && recent.includes(r.id)} title="{nameOf(r.id)}&#10;{r.id}" onclick={() => (sel = r.id)} ondblclick={choose}>
            {#if r.id.startsWith('#')}<span class="tg mono">#{r.tagSize ?? ''}</span>{:else}<ItemIcon {slug} id={r.id} size={32} />{/if}
            <span class="nm">{r.id.startsWith('#') ? r.id : nameOf(r.id)}</span>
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
    width: min(900px, calc(100vw - 48px));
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
    max-height: 64px;
    overflow: auto;
  }
  .body {
    min-height: 240px;
    overflow: auto;
  }
  .lbl {
    margin: 4px 0 8px;
  }
  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(92px, 1fr));
    gap: 8px;
    margin-bottom: 12px;
  }
  .cell {
    min-height: 86px;
    padding: 10px 6px 8px;
    border: 0;
    border-radius: 12px;
    background: #12141b;
    box-shadow: inset 0 0 0 1px var(--line-2);
    display: grid;
    justify-items: center;
    align-content: start;
    gap: 6px;
    cursor: pointer;
    color: var(--ink-2);
  }
  .cell.rec {
    box-shadow: inset 0 0 0 1px rgba(255, 196, 77, 0.35);
  }
  .cell.on {
    box-shadow: inset 0 0 0 2px #ffc44d;
    background: #211c12;
  }
  .nm {
    font-size: 11px;
    line-height: 1.25;
    text-align: center;
    display: -webkit-box;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    -webkit-box-orient: vertical;
    overflow: hidden;
    overflow-wrap: anywhere;
  }
  .tg {
    font-size: 12px;
    color: var(--ink-3);
    height: 32px;
    display: grid;
    place-items: center;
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
