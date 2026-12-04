<script lang="ts">
  // Список друзей v2: поиск (Ctrl+F), группы-фильтры, «В игре / В сети / Не в сети» (последние — сеткой голов, из
  // варианта «Б»). Виртуальный: рисуются только строки в окне (lib/friends/list.ts) — 100–200 друзей без лагов.
  import type { Snippet } from 'svelte';
  import Icon from '../icons/Icon.svelte';
  import Avatar from '../components/Avatar.svelte';
  import type { Friend } from '../bridge';
  import { friendsHub } from './hub.svelte';
  import FriendRow from './FriendRow.svelte';
  import { buildRows, groupCount, offsets, ROW_H, SECTION_TITLE, sections, sectionAt, seenShort, visibleRange, type Section } from './list';

  let {
    friends,
    inParty,
    hasParty,
    top,
    oninvite,
    onask,
    onchat,
    ongift,
    onmenu,
    onfind,
    ongroup,
  }: {
    friends: Friend[];
    inParty: ReadonlySet<string>;
    hasParty: boolean;
    top?: Snippet;
    oninvite: (f: Friend) => void;
    onask: (f: Friend) => void;
    onchat: (f: Friend) => void;
    ongift: (f: Friend) => void;
    onmenu: (f: Friend, el: HTMLElement) => void;
    onfind: (q: string) => void;
    ongroup: (id: string | null) => void;
  } = $props();

  let q = $state('');
  let group = $state('all');
  let closed = $state<Partial<Record<Section, boolean>>>({});
  let offAll = $state(false);
  let box = $state<HTMLDivElement | null>(null);
  let input = $state<HTMLInputElement | null>(null);
  let scrollTop = $state(0);
  let vh = $state(600);
  let width = $state(800);

  // группа удалена — назад ко «Все»
  $effect(() => {
    if (group !== 'all' && group !== 'fav' && !friendsHub.groups.some((g) => g.id === group)) group = 'all';
  });
  const opts = $derived({ q, group, favs: friendsHub.favs, groups: friendsHub.groups });
  const secs = $derived(sections(friends, opts));
  const offCols = $derived(Math.max(4, Math.floor((width - 8) / 86)));
  const rows = $derived(buildRows(secs, { closed, offCols, offAll, searching: !!q.trim() }));
  const off = $derived(offsets(rows));
  const range = $derived(visibleRange(off, scrollTop, vh));
  const vis = $derived(rows.slice(range[0], range[1]));
  // липкий заголовок группы над окном, когда её заголовок уже уехал вверх
  const atTop = $derived(visibleRange(off, scrollTop, 1, 0)[0]);
  // настоящий заголовок группы у самого верха (в зоне липкого) — липкий не нужен, иначе он закроет новую группу
  const headNear = $derived(rows[atTop]?.kind === 'head' || (rows[atTop + 1]?.kind === 'head' && off[atTop + 1] < scrollTop + ROW_H.head));
  const stick = $derived(scrollTop > 4 && !headNear ? sectionAt(rows, atTop) : null);
  const HINT: Record<Section, string> = { play: 'в мир друга — только по его приглашению', on: '«Позвать» — в твою игру или пати', off: '' };
  const chips = $derived([
    { id: 'all', name: 'Все', n: friends.length },
    { id: 'fav', name: 'Избранные', n: groupCount(friends, 'fav', friendsHub.favs, friendsHub.groups) },
    ...friendsHub.groups.map((g) => ({ id: g.id, name: g.name, n: groupCount(friends, g.id, friendsHub.favs, friendsHub.groups) })),
  ]);

  let raf = 0;
  function onscroll() {
    if (raf) return;
    raf = requestAnimationFrame(() => {
      raf = 0;
      if (box) scrollTop = box.scrollTop;
    });
  }
  $effect(() => {
    const el = box;
    if (!el) return;
    const ro = new ResizeObserver(() => {
      vh = el.clientHeight;
      width = el.clientWidth;
    });
    ro.observe(el);
    return () => (ro.disconnect(), cancelAnimationFrame(raf));
  });
  // Ctrl+F — в поиск друзей (только пока страница открыта)
  $effect(() => {
    const k = (e: KeyboardEvent) => {
      if ((e.ctrlKey || e.metaKey) && e.code === 'KeyF') {
        e.preventDefault();
        input?.focus();
        input?.select();
      }
    };
    window.addEventListener('keydown', k);
    return () => window.removeEventListener('keydown', k);
  });
  function toggle(s: Section) {
    closed = { ...closed, [s]: !closed[s] };
  }
  function pickGroup(id: string) {
    group = id;
    offAll = false;
    box?.scrollTo({ top: 0 });
  }
  const empty = $derived(!rows.length);
</script>

<div class="tools">
  <label class="srch">
    <Icon name="search" size={16} />
    <input bind:this={input} bind:value={q} placeholder="Найти среди {friends.length} {friends.length % 10 === 1 && friends.length % 100 !== 11 ? 'друга' : 'друзей'}" aria-label="Поиск среди друзей" maxlength="32" autocomplete="off" onkeydown={(e) => e.key === 'Escape' && q && (e.stopPropagation(), (q = ''))} />
    {#if q}<button class="clr" onclick={() => ((q = ''), input?.focus())} aria-label="Очистить поиск"><Icon name="x" size={14} /></button>{:else}<kbd>Ctrl F</kbd>{/if}
  </label>
  <div class="chips" role="tablist" aria-label="Группы друзей">
    {#each chips as c (c.id)}
      <button class="chip fx tight" class:on={group === c.id} role="tab" aria-selected={group === c.id} onclick={() => pickGroup(c.id)} ondblclick={() => c.id !== 'all' && c.id !== 'fav' && ongroup(c.id)} title={c.id !== 'all' && c.id !== 'fav' ? 'Двойной щелчок — изменить группу' : undefined}>
        {#if c.id === 'fav'}<Icon name="star" size={13} />{/if}{c.name}<span class="c mono">{c.n}</span>
      </button>
    {/each}
    {#if group !== 'all' && group !== 'fav'}<button class="chip dash fx tight" onclick={() => ongroup(group)} title="Изменить группу"><Icon name="settings" size={13} />Изменить</button>{/if}
    <button class="chip dash fx tight" onclick={() => ongroup(null)} title="Своя группа: видишь только ты"><Icon name="plus" size={13} />Группа</button>
  </div>
</div>

{@render top?.()}

<div class="vwrap">
<div class="vl scroll" bind:this={box} {onscroll} role="list" aria-label="Друзья">
  {#if empty}
    <div class="empty">
      {#if q.trim()}
        <p>Среди друзей нет «{q.trim()}».</p>
        <button class="btn sm glass fx" onclick={() => onfind(q.trim())}><Icon name="userPlus" size={15} />Найти игрока «{q.trim()}» в VORDA</button>
      {:else if group === 'fav'}
        <p>Отметь друзей звёздочкой в меню «⋯» — они будут здесь и выше в списке.</p>
      {:else}
        <p>В этой группе пока никого.</p>
        <button class="btn sm glass fx" onclick={() => ongroup(group)}><Icon name="userPlus" size={15} />Добавить друзей в группу</button>
      {/if}
    </div>
  {:else}
    <div class="sizer" style:height="{off[off.length - 1]}px">
      <div class="win" style:transform="translateY({off[range[0]]}px)">
        {#each vis as r (r.key)}
          {#if r.kind === 'head'}
            <div class="grp" class:closed={r.closed} style:height="{ROW_H.head}px">
              <button class="tg fx tight" onclick={() => toggle(r.section)} aria-expanded={!r.closed} aria-label="{r.closed ? 'Развернуть' : 'Свернуть'}: {SECTION_TITLE[r.section]}"><Icon name="down" size={15} /></button>
              <h2 class:muted={r.section === 'off'}>{SECTION_TITLE[r.section]} <span class="c mono">{r.count}</span></h2>
              <span class="hint">{HINT[r.section]}</span>
            </div>
          {:else if r.kind === 'friend'}
            <FriendRow f={r.f} inParty={inParty.has(r.f.id)} {hasParty} {oninvite} {onask} {onchat} {ongift} {onmenu} />
          {:else if r.kind === 'heads'}
            <div class="heads" style:height="{ROW_H.heads}px" style:grid-template-columns="repeat({offCols}, minmax(0, 1fr))">
              {#each r.list as f (f.id)}
                <button class="og fx tight" onclick={(e) => onmenu(f, e.currentTarget)} title="{f.nick} · был {seenShort(f.lastSeen)} назад">
                  <Avatar id={f.avatar} src={f.avatarUrl ?? null} user={f.id} size={40} />
                  <span class="on">{f.nick}</span>
                  <small>{seenShort(f.lastSeen)}</small>
                </button>
              {/each}
            </div>
          {:else}
            <button class="showmore fx tight" style:height="{ROW_H.more - 8}px" onclick={() => (offAll = true)}><Icon name="down" size={14} />Показать ещё {r.left}</button>
          {/if}
        {/each}
      </div>
    </div>
  {/if}
</div>
  {#if stick}
    <div class="grp stick" class:closed={stick.closed}>
      <button class="tg fx tight" onclick={() => toggle(stick.section)} aria-label="Свернуть: {SECTION_TITLE[stick.section]}"><Icon name="down" size={15} /></button>
      <h2 class:muted={stick.section === 'off'}>{SECTION_TITLE[stick.section]} <span class="c mono">{stick.count}</span></h2>
    </div>
  {/if}
</div>

<style>
  .tools {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 0 28px 12px;
    flex: none;
    min-width: 0;
  }
  .srch {
    flex: none;
    display: flex;
    align-items: center;
    gap: 8px;
    width: 280px;
    height: 38px;
    padding: 0 10px 0 12px;
    border-radius: 10px;
    background: var(--fill);
    border: 1px solid var(--line);
    color: var(--ink-3);
    transition:
      border-color var(--t-micro, 0.18s),
      background-color var(--t-micro, 0.18s);
  }
  .srch:focus-within {
    border-color: var(--ac-line);
    background: var(--fill-2);
  }
  .srch input {
    flex: 1;
    min-width: 0;
    border: 0;
    outline: none;
    background: none;
    color: var(--ink);
    font: inherit;
    font-size: 14px;
  }
  .srch input::placeholder {
    color: var(--ink-4);
  }
  kbd {
    font: 600 11px var(--f-mono);
    color: var(--ink-4);
    padding: 2px 6px;
    border-radius: 5px;
    box-shadow: inset 0 0 0 1px var(--line-2);
  }
  .clr {
    display: grid;
    place-items: center;
    width: 22px;
    height: 22px;
    border: 0;
    border-radius: 6px;
    background: none;
    color: var(--ink-3);
    cursor: pointer;
  }
  .clr:hover {
    background: var(--fill-2);
    color: var(--ink);
  }
  .chips {
    display: flex;
    gap: 6px;
    min-width: 0;
    overflow-x: auto;
    scrollbar-width: none;
  }
  .chip {
    height: 32px;
    padding: 0 12px;
    font-size: 13.5px;
    font-weight: 700;
    white-space: nowrap;
  }
  .chip .c {
    font-size: 12px;
    color: var(--ink-4);
  }
  .chip.on .c {
    color: color-mix(in srgb, var(--ac-ink) 60%, transparent);
  }
  .chip.dash {
    background: transparent;
    box-shadow: inset 0 0 0 1.5px var(--line-2);
    color: var(--ink-3);
  }
  .vwrap {
    position: relative;
    display: flex;
    flex-direction: column;
    flex: 1;
    min-height: 0;
  }
  .vl {
    position: relative;
    flex: 1;
    min-height: 0;
    padding: 0 18px 0 22px;
    overflow-y: auto;
    contain: strict;
    animation: vlin var(--t-panel, 0.32s) var(--ease-in, ease-out) both;
  }
  @keyframes vlin {
    from {
      opacity: 0;
      transform: translateY(6px);
    }
  }
  .sizer {
    position: relative;
  }
  .win {
    will-change: transform;
  }
  .grp {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 6px 6px 0;
    background: var(--bg);
  }
  .grp h2 {
    font-size: 15px;
    font-weight: 750;
    letter-spacing: -0.01em;
  }
  .grp h2.muted {
    color: var(--ink-2);
  }
  .grp .c {
    margin-left: 2px;
    font-size: 12.5px;
    font-weight: 600;
    color: var(--ink-4);
  }
  .hint {
    margin-left: auto;
    font-size: 12px;
    color: var(--ink-4);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .tg {
    display: inline-grid;
    place-items: center;
    width: 24px;
    height: 24px;
    border: 0;
    border-radius: 6px;
    background: none;
    color: var(--ink-4);
    cursor: pointer;
    transition:
      transform 0.25s var(--ease, ease),
      background-color 0.2s;
  }
  .tg:hover {
    background: var(--fill);
    color: var(--ink);
  }
  .grp.closed .tg {
    transform: rotate(-90deg);
  }
  .stick {
    position: absolute;
    z-index: 2;
    top: 0;
    left: 22px;
    right: 18px;
    height: 40px;
    padding-top: 0;
    box-shadow: 0 8px 12px -10px rgba(0, 0, 0, 0.8);
  }
  .heads {
    display: grid;
    gap: 6px;
    padding: 4px 0;
  }
  .og {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 3px;
    min-width: 0;
    padding: 6px 2px;
    border: 0;
    border-radius: 12px;
    background: none;
    color: var(--ink-3);
    font: inherit;
    cursor: pointer;
    transition: background-color var(--t-micro, 0.18s);
  }
  .og:hover,
  .og:focus-visible {
    background: var(--fill);
    color: var(--ink);
  }
  .og :global(.av) {
    filter: grayscale(0.5) brightness(0.8);
    transition: filter var(--t-el, 0.24s);
  }
  .og:hover :global(.av) {
    filter: none;
  }
  .og .on {
    max-width: 100%;
    font-size: 11.5px;
    font-weight: 650;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .og small {
    font: 600 10.5px var(--f-mono);
    color: var(--ink-4);
  }
  .showmore {
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 8px;
    width: 100%;
    margin: 4px 0;
    border: 0;
    border-radius: 10px;
    background: var(--fill);
    color: var(--ink-3);
    font: inherit;
    font-size: 13.5px;
    font-weight: 700;
    cursor: pointer;
  }
  .showmore:hover {
    background: var(--fill-2);
    color: var(--ink);
  }
  .empty {
    display: grid;
    justify-items: center;
    gap: 12px;
    padding: 48px 20px;
    text-align: center;
    color: var(--ink-3);
    font-size: 14px;
  }
</style>
