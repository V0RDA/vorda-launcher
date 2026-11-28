<script lang="ts">
  // Поиск (кнопка в шапке): разделы, свои сборки, каталог, друзья и команды в одном списке. ↑↓ — выбор, Enter — открыть.
  import Icon from '../icons/Icon.svelte';
  import type { IconName } from '../icons/icons';
  import { ui } from '../state/ui.svelte';
  import { builder } from '../builder/builderState.svelte';
  import { app } from '../state/app.svelte';
  import { go } from '../state/router.svelte';
  import { prefs } from '../state/prefs.svelte';
  import { call, type PackSummary } from '../bridge';
  import { emptyFilters } from '../logic/filters';
  import { sfx } from '../sound/audio';
  import { retryImg } from '../logic/covers';

  interface Item {
    id: string;
    group: string;
    icon: IconName;
    title: string;
    sub?: string;
    img?: string | null;
    run: () => void;
  }

  let q = $state('');
  let sel = $state(0);
  let remote = $state<PackSummary[]>([]);
  let input: HTMLInputElement;

  const COMMANDS: Item[] = [
    { id: 'c-home', group: 'Разделы', icon: 'home', title: 'Главная', run: () => go({ name: 'home' }) },
    { id: 'c-packs', group: 'Разделы', icon: 'packs', title: 'Сборки', sub: 'Каталог 5 000+ сборок', run: () => go({ name: 'packs' }) },
    { id: 'c-lib', group: 'Разделы', icon: 'library', title: 'Библиотека', run: () => go({ name: 'library' }) },
    { id: 'c-worlds', group: 'Разделы', icon: 'worlds', title: 'Миры', run: () => go({ name: 'worlds' }) },
    { id: 'c-friends', group: 'Разделы', icon: 'friends', title: 'Друзья', run: () => go({ name: 'friends' }) },
    { id: 'c-party', group: 'Разделы', icon: 'gamepad', title: 'Поиск пати', run: () => go({ name: 'friends', tab: 'party' }) },
    { id: 'c-profile', group: 'Разделы', icon: 'user', title: 'Профиль', run: () => go({ name: 'profile' }) },
    { id: 'c-ws', group: 'Разделы', icon: 'shirt', title: 'Мастерская', sub: 'Скины, плащи, эмоции', run: () => go({ name: 'workshop' }) },
    { id: 'c-set', group: 'Разделы', icon: 'settings', title: 'Настройки', run: () => go({ name: 'settings' }) },
    { id: 'c-mem', group: 'Команды', icon: 'memory', title: 'Память для игры', sub: 'Настройки → Игра', run: () => go({ name: 'settings', group: 'game' }) },
    { id: 'c-acc', group: 'Команды', icon: 'swap', title: 'Сменить игровой аккаунт', run: () => ui.open('menu') },
    { id: 'c-build', group: 'Команды', icon: 'pickaxe', title: 'Собрать свою сборку', sub: 'Версия, загрузчик, моды — или чистый Minecraft', run: () => (ui.close(), builder.openStudio()) },
    { id: 'c-add', group: 'Команды', icon: 'plus', title: 'Добавить сборку', sub: 'Сервер по IP, переезд, файл .mrpack', run: () => ui.open('add') },
    { id: 'c-low', group: 'Команды', icon: 'bolt', title: 'Режим «Для слабых ПК»', run: () => prefs.set('gfx', prefs.v.gfx === 'low' ? 'auto' : 'low') },
    { id: 'c-music', group: 'Команды', icon: 'music', title: prefs.v.music ? 'Выключить музыку' : 'Включить музыку', run: () => prefs.set('music', !prefs.v.music) },
    { id: 'c-ai', group: 'Команды', icon: 'ai', title: 'Спросить VORDA AI', sub: 'Почему лагает, почему вылетело', run: () => ui.ai(q || undefined) },
    { id: 'c-crash', group: 'Команды', icon: 'bug', title: 'Разобрать последний вылет', run: () => ui.ai('#crash') },
  ];

  const norm = (s: string) => s.toLowerCase().replace(/ё/g, 'е');
  const items = $derived.by<Item[]>(() => {
    const t = norm(q.trim());
    const match = (s: string) => !t || norm(s).includes(t);
    const lib: Item[] = app.sortedLibrary
      .filter((i) => match(i.name))
      .slice(0, 5)
      .map((i) => ({ id: 'l-' + i.slug, group: 'Мои сборки', icon: 'play', title: i.name, sub: `${i.loader} ${i.version}`, img: i.cover, run: () => go({ name: 'instance', slug: i.slug }) }));
    const cmds = COMMANDS.filter((c) => match(c.title + ' ' + (c.sub ?? ''))).slice(0, t ? 8 : 6);
    const cat: Item[] = t
      ? remote.filter((p) => !app.library.some((i) => i.packId === p.id)).slice(0, 6).map((p) => ({ id: 'p-' + p.id, group: 'Каталог', icon: 'packs', title: p.name, sub: p.phrase, img: p.cover, run: () => go({ name: 'pack', id: p.id }) }))
      : [];
    return [...lib, ...cmds, ...cat];
  });

  let timer: ReturnType<typeof setTimeout>;
  $effect(() => {
    const t = q.trim();
    sel = 0;
    clearTimeout(timer);
    if (t.length < 2) {
      remote = [];
      return;
    }
    timer = setTimeout(async () => {
      const r = await call('catalog_query', { query: { text: t, filters: emptyFilters(), sort: 'popular', offset: 0, limit: 8 } });
      if (q.trim() === t) remote = r.items;
    }, 160);
  });

  function run(i: Item) {
    ui.overlay = null;
    sfx('select');
    i.run();
  }
  function key(e: KeyboardEvent) {
    if (e.key === 'ArrowDown') {
      sel = Math.min(items.length - 1, sel + 1);
      sfx('move');
    } else if (e.key === 'ArrowUp') {
      sel = Math.max(0, sel - 1);
      sfx('move');
    } else if (e.key === 'Enter' && items[sel]) run(items[sel]);
    else return;
    e.preventDefault();
    document.getElementById('opt-' + sel)?.scrollIntoView({ block: 'nearest' });
  }
  $effect(() => input?.focus());
</script>

<div class="veil" onpointerdown={() => ui.close()} aria-hidden="true"></div>
<div class="pal glass" role="dialog" aria-modal="true" aria-label="Поиск">
  <div class="in">
    <Icon name="search" size={20} />
    <input
      bind:this={input}
      bind:value={q}
      onkeydown={key}
      placeholder="Сборка, раздел или команда…"
      role="combobox"
      aria-expanded="true"
      aria-controls="search-list"
      aria-activedescendant={items[sel] ? 'opt-' + sel : undefined}
      aria-autocomplete="list"
    />
    <span class="kbd">Esc</span>
  </div>
  <div class="list scroll" id="search-list" role="listbox" aria-label="Результаты">
    {#each items as it, k (it.id)}
      {#if k === 0 || items[k - 1].group !== it.group}<div class="grp lbl">{it.group}</div>{/if}
      <button id="opt-{k}" class="opt" class:on={k === sel} role="option" aria-selected={k === sel} onclick={() => run(it)} onpointermove={() => (sel = k)}>
        {#if it.img}<img src={it.img} alt="" width="48" height="27" loading="lazy" onerror={retryImg} />{:else}<span class="ic"><Icon name={it.icon} size={16} /></span>{/if}
        <span class="t"><b>{it.title}</b>{#if it.sub}<span>{it.sub}</span>{/if}</span>
        {#if k === sel}<span class="kbd">Enter</span>{/if}
      </button>
    {:else}
      <div class="none">
        <p>Ничего не нашлось по «{q}».</p>
        <button class="btn sm fx" onclick={() => ((ui.overlay = null), ui.ai(q))}><Icon name="ai" size={14} />Спросить VORDA AI</button>
      </div>
    {/each}
  </div>
  <div class="foot muted"><span class="kbd">↑</span><span class="kbd">↓</span> выбрать · <span class="kbd">Enter</span> открыть</div>
</div>

<style>
  .veil {
    position: fixed;
    inset: 0;
    z-index: var(--z-sheet);
    background: rgba(3, 4, 6, 0.55);
    animation: fadeIn var(--t-el) both;
  }
  .pal {
    position: fixed;
    z-index: calc(var(--z-sheet) + 1);
    top: 12vh;
    left: 50%;
    width: min(640px, calc(100vw - 32px));
    margin-left: calc(min(640px, calc(100vw - 32px)) / -2);
    border-radius: var(--r3);
    box-shadow: 0 40px 100px rgba(0, 0, 0, 0.6);
    overflow: hidden;
    animation: pop var(--t-panel) var(--ease-in) both;
  }
  .in {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 0 16px;
    height: 58px;
    border-bottom: 1px solid var(--line);
    color: var(--ac);
  }
  .in input {
    flex: 1;
    border: 0;
    background: none;
    font-size: 17px;
    color: #fff;
    height: 100%;
  }
  .list {
    max-height: min(420px, 56vh);
    padding: 6px;
  }
  .grp {
    padding: 10px 10px 4px;
  }
  .opt {
    display: flex;
    align-items: center;
    gap: 12px;
    width: 100%;
    padding: 8px 10px;
    border-radius: var(--r1);
  }
  .opt.on {
    background: var(--fill-2);
  }
  .opt img {
    width: 48px;
    height: 27px;
    border-radius: 4px;
    object-fit: cover;
    flex: none;
  }
  .ic {
    display: grid;
    place-items: center;
    width: 32px;
    height: 32px;
    border-radius: var(--r1);
    background: var(--fill);
    color: var(--ac);
    flex: none;
  }
  .t {
    flex: 1;
    display: grid;
    min-width: 0;
    text-align: left;
  }
  .t span {
    font-size: 12px;
    color: var(--ink-3);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .none {
    display: grid;
    gap: 10px;
    justify-items: center;
    padding: 24px;
    color: var(--ink-3);
  }
  .foot {
    display: flex;
    gap: 6px;
    align-items: center;
    padding: 10px 16px;
    border-top: 1px solid var(--line);
    font-size: 12px;
  }
</style>
