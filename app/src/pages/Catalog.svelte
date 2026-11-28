<script lang="ts">
  // Каталог (ТЗ §4.2): сворачиваемые фильтры слева, поиск/сортировка/вид сверху,
  // виртуальная сетка (карточки 3:4, 4–5 колонок на широком экране), страницы по 48 из ядра.
  import { onDestroy, onMount } from 'svelte';
  import Icon from '$lib/icons/Icon.svelte';
  import PackCard from '$lib/components/PackCard.svelte';
  import Empty from '$lib/components/Empty.svelte';
  import { retryImg } from '$lib/logic/covers';
  import KindTabs, { type CatalogTab } from '$lib/content/KindTabs.svelte';
  // Вкладки «Собрать свою» (Studio), Modrinth/CurseForge (ContentSection) и подбор AI — лениво:
  // на первом кадре каталога видна только вкладка «Сборки VORDA»
  const Studio = () => import('$lib/builder/Studio.svelte');
  const ContentSection = () => import('$lib/content/ContentSection.svelte');
  const AiPick = () => import('$lib/shell/AiPick.svelte');
  import { builder } from '$lib/builder/builderState.svelte';
  import Shelves from '$lib/components/Shelves.svelte';
  import { catalog } from '$lib/state/catalog.svelte';
  import { app } from '$lib/state/app.svelte';
  import { ui } from '$lib/state/ui.svelte';
  import { go } from '$lib/state/router.svelte';
  import { GENRES, LOADERS, SORTS, activeCount, fitFor, FIT_LABEL, groupVersions, neededRamMb } from '$lib/logic/filters';
  import Dropdown, { type DropGroup } from '$lib/components/Dropdown.svelte';
  import type { IconName } from '$lib/icons/icons';
  import { memAdvice } from '$lib/logic/memory';
  import { call, type Genre, type Loader, type PackSummary, type Sort } from '$lib/bridge';
  import { compact, nfmt, plural } from '$lib/logic/text';
  import { sfx } from '$lib/sound/audio';

  let scroller: HTMLDivElement = $state()!;
  let w = $state(1000);
  let h = $state(600);
  let top = $state(catalog.scrollTop);
  let searchEl: HTMLInputElement = $state()!;

  const GAP = 16;
  const MIN = 270;
  const cols = $derived(catalog.view === 'list' ? 1 : Math.max(2, Math.min(5, Math.floor((w + GAP) / (MIN + GAP)))));
  const cardW = $derived(catalog.view === 'list' ? w : (w - GAP * (cols - 1)) / cols);
  const rowH = $derived(catalog.view === 'list' ? 84 : Math.round(cardW * 0.625 + 172) + GAP);
  const total = $derived(catalog.total ?? 0);
  const rows = $derived(Math.ceil(total / cols));
  // Полки над каталогом — только без поиска и фильтров; сетка начинается под ними
  // Игрок сам выбрал сортировку или вид — полки прячем: иначе выдача уходит под них и кажется, что кнопки не работают
  let browsing = $state(false);
  const showShelves = $derived(!browsing && !catalog.text && activeCount(catalog.filters) === 0);
  function browse() {
    browsing = true;
    if (scroller) scroller.scrollTop = 0;
  }
  let shelfH = $state(0);
  const gridTop = $derived(Math.max(0, top - (showShelves ? shelfH : 0)));
  const first = $derived(Math.max(0, Math.floor(gridTop / rowH) - 2));
  const last = $derived(Math.min(rows - 1, Math.ceil((gridTop + h) / rowH) + 2));
  const visible = $derived.by(() => {
    const out: { i: number; r: number; c: number; p: PackSummary | undefined }[] = [];
    for (let r = first; r <= last; r++) for (let c = 0; c < cols; c++) {
      const i = r * cols + c;
      if (i < total) out.push({ i, r, c, p: catalog.items[i] });
    }
    return out;
  });

  $effect(() => {
    catalog.ensure(first * cols, (last + 1) * cols);
  });

  onMount(() => {
    if (catalog.total === null) void catalog.reload();
    if (!catalog.versions.length) void call('catalog_versions').then((v) => (catalog.versions = v));
    requestAnimationFrame(() => scroller && (scroller.scrollTop = catalog.scrollTop));
    ui.hints = [['/', 'Поиск по каталогу']];
  });
  onDestroy(() => {
    catalog.scrollTop = top;
    ui.hints = [];
  });

  let t: ReturnType<typeof setTimeout>;
  function changed(now = false) {
    clearTimeout(t);
    catalog.save();
    if (now) void catalog.reload();
    else t = setTimeout(() => void catalog.reload(), 220);
    if (scroller) scroller.scrollTop = 0;
  }
  function toggleGenre(g: Genre) {
    const s = catalog.filters.genres;
    catalog.filters.genres = s.includes(g) ? s.filter((x) => x !== g) : [...s, g];
    sfx(catalog.filters.genres.includes(g) ? 'on' : 'off');
    changed(true);
  }
  function flag(k: 'fitsMyPc' | 'withFriends') {
    catalog.filters[k] = !catalog.filters[k];
    sfx(catalog.filters[k] ? 'on' : 'off');
    changed(true);
  }
  const nActive = $derived(activeCount(catalog.filters));

  // «Удобно» (L5): те же пункты-переключатели, что и темы, без квадратиков. «RU-сборки» убраны (22.11).
  const comfy = $derived<{ k: 'fitsMyPc' | 'withFriends'; label: string; hint: string; icon: IconName }[]>([
    { k: 'fitsMyPc', label: 'Потянет мой ПК', hint: app.system ? `${Math.round(app.system.ramMb / 1024)} ГБ, ${app.system.cpuThreads} потоков` : 'ПК не проверен', icon: 'gauge' },
    { k: 'withFriends', label: 'С кем играю', hint: 'Где сейчас твои друзья', icon: 'friends' },
  ]);

  // Версия и загрузчик (L4): свои списки — популярные версии отдельно, все — новые сверху, поиск
  const versionGroups = $derived<DropGroup[]>([
    { items: [{ value: null, label: 'Любая версия', icon: 'cube' }] },
    ...groupVersions(catalog.versions).map((g) => ({ label: g.label, items: g.items.map((v) => ({ value: v, label: v, icon: (g.label === 'Популярные' ? 'star' : 'cube') as IconName })) })),
  ]);
  const LOADER_TONE: Record<string, string> = { Forge: '#e0a36c', NeoForge: '#f0824f', Fabric: '#d9c8a4', Quilt: '#b79cff' };
  const loaderGroups: DropGroup[] = [
    { items: [{ value: null, label: 'Любой загрузчик', icon: 'layers' }] },
    { label: 'Загрузчики', items: LOADERS.map((l) => ({ value: l.id, label: l.id, icon: l.icon, hint: l.hint, tone: LOADER_TONE[l.id] })) },
  ];
  const sortGroups: DropGroup[] = [{ items: SORTS.map((s) => ({ value: s.id, label: s.label, icon: ({ popular: 'fire', fit: 'gauge', new: 'refresh', name: 'list' } as Record<Sort, IconName>)[s.id] })) }];

  function slash(e: KeyboardEvent) {
    if (e.key === '/' && document.activeElement?.tagName !== 'INPUT') {
      e.preventDefault();
      searchEl?.focus();
    }
  }

  // Подбор с VORDA AI
  let aiOpen = $state(false);
  // Вкладки типов контента (сессия каталога): «Сборки VORDA» — этот каталог, остальное — Modrinth + CurseForge
  let kindTab = $state<CatalogTab>('vorda');
  // «Собрать свою» откуда угодно (Библиотека, главная, поиск) — builder.openStudio()
  $effect(() => {
    if (builder.studioPending) {
      kindTab = 'build';
      builder.studioPending = false;
    }
  });
  function install(p: PackSummary) {
    if (app.library.some((i) => i.packId === p.id)) return go({ name: 'instance', slug: app.library.find((i) => i.packId === p.id)!.slug });
    if (!p.installable) return go({ name: 'pack', id: p.id });
    void app.install(p.id, p.name);
  }
  function heavyFor(p: PackSummary) {
    const a = memAdvice(neededRamMb(p), app.system?.ramMb ?? null);
    return a.heavy || fitFor(p, app.system) === 'bad' ? { recommended: a.recommended, minimum: a.minimum, canGive: a.canGive ?? 0 } : null;
  }
  const owned = $derived(new Map(app.library.map((i) => [i.packId, i])));
</script>

<svelte:window onkeydown={slash} />

<div class="cat" class:nopanel={!catalog.panel && kindTab === 'vorda'}>
  {#if kindTab === 'build'}
    {#await Studio() then M}<M.default>{#snippet tabs()}<KindTabs bind:tab={kindTab} />{/snippet}</M.default>{/await}
  {:else if kindTab !== 'vorda'}
    <!-- Modrinth/CurseForge: своя левая панель (сборка, темы), вкладки — на том же месте (сессия каталога) -->
    {#await ContentSection() then M}<M.default kind={kindTab}>{#snippet tabs()}<KindTabs bind:tab={kindTab} />{/snippet}</M.default>{/await}
  {:else}
  {#if catalog.panel}
    <aside class="filters scroll" aria-label="Фильтры">
      <div class="fh">
        <span class="lbl">Фильтры{#if nActive}{' · ' + nActive}{/if}</span>
        {#if nActive}<button class="mini fx tight" onclick={() => catalog.reset()}>Сбросить</button>{/if}
      </div>
      <fieldset>
        <legend>Темы</legend>
        <!-- Выбор виден по самому пункту: подсветка, полоска акцента, значок темы оживает (L3) -->
        {#each GENRES as g (g.id)}
          {@const on = catalog.filters.genres.includes(g.id)}
          <button type="button" class="opt fx tight" class:on aria-pressed={on} onclick={() => toggleGenre(g.id)}>
            <span class="oi"><Icon name={g.icon} size={18} /></span>
            <span class="ot">{g.label}</span>
            <span class="ok"><Icon name="check" size={14} /></span>
          </button>
        {/each}
      </fieldset>
      <fieldset>
        <legend>Версия и загрузчик</legend>
        <Dropdown bind:value={catalog.filters.version} groups={versionGroups} label="Версия Minecraft" search searchHint="Найти версию" onchange={() => changed(true)} />
        <Dropdown value={catalog.filters.loader} groups={loaderGroups} label="Загрузчик" onchange={(v) => ((catalog.filters.loader = v as Loader | null), changed(true))} />
      </fieldset>
      <fieldset>
        <legend>Удобно</legend>
        {#each comfy as c (c.k)}
          {@const on = catalog.filters[c.k]}
          <button type="button" class="opt two fx tight" class:on aria-pressed={on} onclick={() => flag(c.k)}>
            <span class="oi"><Icon name={c.icon} size={18} /></span>
            <span class="ot">{c.label}<small>{c.hint}</small></span>
            <span class="ok"><Icon name="check" size={14} /></span>
          </button>
        {/each}
      </fieldset>
    </aside>
  {/if}

  <section class="main">
    <KindTabs bind:tab={kindTab} />
    <div class="toolbar">
      <button class="ibtn fx tight" onclick={() => ((catalog.panel = !catalog.panel), sfx('select'))} aria-label={catalog.panel ? 'Скрыть фильтры' : 'Показать фильтры'} title="Фильтры" aria-pressed={catalog.panel}>
        <Icon name="filter" size={19} />{#if !catalog.panel && nActive}<span class="dotn mono">{nActive}</span>{/if}
      </button>
      <label class="search">
        <Icon name="search" size={18} />
        <input bind:this={searchEl} class="si" type="search" placeholder="Название, мод или автор" bind:value={catalog.text} oninput={() => changed()} aria-label="Поиск по каталогу" />
        <span class="kbd">/</span>
      </label>
      <div class="sort"><Dropdown value={catalog.sort} groups={sortGroups} label="Сортировка" onchange={(v) => ((catalog.sort = v as Sort), browse(), changed(true))} /></div>
      <div class="seg" role="radiogroup" aria-label="Вид">
        <button class="fx tight" role="radio" aria-checked={catalog.view === 'grid'} class:on={catalog.view === 'grid'} onclick={() => ((catalog.view = 'grid'), browse())} aria-label="Сеткой" title="Сеткой"><Icon name="grid" size={17} /></button>
        <button class="fx tight" role="radio" aria-checked={catalog.view === 'list'} class:on={catalog.view === 'list'} onclick={() => ((catalog.view = 'list'), browse())} aria-label="Списком" title="Списком"><Icon name="list" size={17} /></button>
      </div>
      <button class="btn primary fx aibtn" onclick={() => ((aiOpen = true), sfx('open'))}><Icon name="ai" size={18} />Подобрать с VORDA AI</button>
    </div>
    <div class="count muted" aria-live="polite">
      {#if catalog.total === null}Загружаем каталог…{:else}{nfmt(total)} {plural(total, ['сборка', 'сборки', 'сборок'])}{#if nActive || catalog.text}{' по запросу'}{/if}{/if}
    </div>

    <div class="vs scroll" bind:this={scroller} bind:clientWidth={w} bind:clientHeight={h} onscroll={() => (top = scroller.scrollTop)}>
      {#if catalog.error}
        <Empty icon="alert" title="Каталог не загрузился" text={catalog.error} action={{ label: 'Повторить', icon: 'refresh', run: () => catalog.reload() }} />
      {:else if catalog.total === 0}
        <Empty icon="search" title="Ничего не нашлось" action={{ label: 'Сбросить фильтры', run: () => catalog.reset() }} second={{ label: 'Подобрать с VORDA AI', run: () => (aiOpen = true) }} />
      {:else}
        {#if showShelves}<div class="shelves" bind:clientHeight={shelfH}><Shelves /></div>{/if}
        <div class="spacer" style:height="{rows * rowH}px">
          {#each visible as v (v.i)}
            <div class="cell" style:transform="translate3d({v.c * (cardW + GAP)}px,{v.r * rowH}px,0)" style:width="{cardW}px" style:height="{rowH - GAP}px">
              {#if v.p}
                {@const p = v.p}
                {@const mine = owned.get(p.id)}
                {#if catalog.view === 'grid'}
                  <PackCard
                    id={p.id}
                    name={p.name}
                    phrase={p.phrase}
                    cover={p.cover}
                    effect={p.effect}
                    genres={p.genres}
                    loader={p.loader}
                    version={p.version}
                    modCount={p.modCount}
                    ru={p.ru}
                    fit={fitFor(p, app.system)}
                    heavy={heavyFor(p)}
                    friends={p.friendsPlaying}
                    status={mine ? (mine.state === 'installing' ? 'installing' : 'ready') : 'catalog'}
                    progress={mine?.progress ?? null}
                    meta={p.downloads ? `${compact(p.downloads)} загрузок` : null}
                    playLabel={mine ? 'В библиотеке' : p.installable ? 'Установить' : 'Подробнее'}
                    onopen={() => go({ name: 'pack', id: p.id })}
                    onplay={() => install(p)}
                  />
                {:else}
                  {@const fit = fitFor(p, app.system)}
                  <button class="li fx" onclick={() => go({ name: 'pack', id: p.id })}>
                    {#if p.cover}<img src={p.cover} alt="" width="96" height="54" loading="lazy" decoding="async" onerror={retryImg} />{:else}<span class="ph"></span>{/if}
                    <span class="ln"><b>{p.name}</b><span>{p.phrase}</span></span>
                    <!-- ровные колонки справа: версия, число модов, «потянет ли ПК» — пустая ячейка не сдвигает соседей -->
                    <span class="lc"><span class="tag">{p.loader} {p.version}</span></span>
                    <span class="lc">{#if p.modCount}<span class="tag mono">{p.modCount} {plural(p.modCount, ['мод', 'мода', 'модов'])}</span>{/if}</span>
                    <span class="lc">
                      {#if mine}<span class="tag ok">В библиотеке</span>{:else if FIT_LABEL[fit]}<span class="tag {fit === 'good' ? 'ok' : fit === 'maybe' ? 'warn' : fit === 'bad' ? 'bad' : ''}">{FIT_LABEL[fit]}</span>{/if}
                    </span>
                  </button>
                {/if}
              {:else}
                <div class="sk" class:row={catalog.view === 'list'}></div>
              {/if}
            </div>
          {/each}
        </div>
      {/if}
    </div>
  </section>
  {/if}
</div>

{#if aiOpen}
  <!-- L25: подбор карточками, без ввода текста (lib/shell/AiPick.svelte) -->
  {#await AiPick() then M}<M.default onclose={() => ((aiOpen = false), sfx('close'))} />{/await}
{/if}

<style>
  .cat {
    height: 100%;
    min-height: 0;
    display: grid;
    grid-template-rows: minmax(0, 1fr);
    grid-template-columns: 240px minmax(0, 1fr);
    gap: 8px;
    padding: 8px 0 0 24px;
  }
  .cat.nopanel {
    grid-template-columns: minmax(0, 1fr);
  }
  .filters {
    min-height: 0;
    padding: 8px 12px 48px 0;
    display: grid;
    align-content: start;
    gap: 18px;
    animation: up var(--t-panel) var(--ease-in) both;
  }
  .fh {
    display: flex;
    justify-content: space-between;
    align-items: center;
    min-height: 28px;
  }
  .mini {
    font-size: 12px;
    font-weight: 700;
    color: var(--ac);
    padding: 4px 6px;
    border-radius: 6px;
  }
  fieldset {
    border: 0;
    margin: 0;
    padding: 0;
    display: grid;
    gap: 4px;
  }
  legend {
    font-size: 12px;
    font-weight: 700;
    color: var(--ink-3);
    margin-bottom: 6px;
  }
  /* Пункт-переключатель (L3, L5): без квадратика — выбор показывает сам пункт.
     Только transform/opacity/цвет; на «Для слабых ПК» значок не прыгает. */
  .opt {
    position: relative;
    display: flex;
    align-items: center;
    gap: 10px;
    width: 100%;
    min-height: 36px;
    padding: 4px 10px 4px 8px;
    border-radius: var(--r1);
    color: var(--ink-2);
    font-weight: 600;
    transition:
      background-color var(--t-el),
      color var(--t-el);
  }
  .opt::before {
    content: '';
    position: absolute;
    left: 2px;
    top: 9px;
    bottom: 9px;
    width: 3px;
    border-radius: 2px;
    background: var(--ac);
    transform: scaleY(0);
    transition: transform var(--t-el) var(--ease);
  }
  .opt:hover {
    background: var(--fill);
    color: #fff;
  }
  .opt.on {
    background: var(--ac-soft);
    color: #fff;
  }
  .opt.on::before {
    transform: none;
  }
  /* в прокручиваемой панели кольцо фокуса — внутрь, чтобы не обрезалось */
  .opt.fx:focus-visible {
    outline-offset: -2px;
  }
  .opt:active {
    transform: scale(0.985);
  }
  .oi {
    display: grid;
    place-items: center;
    flex: none;
    width: 28px;
    height: 28px;
    border-radius: 7px;
    background: var(--fill);
    color: var(--ink-3);
    transition:
      background-color var(--t-el),
      box-shadow var(--t-el),
      color var(--t-el);
  }
  .opt:hover .oi {
    color: var(--ink);
  }
  /* цветная иконка остаётся цветной: плитка темнеет, по краю — кольцо акцента (контраст на любом цвете) */
  .opt.on .oi {
    background: rgba(6, 7, 10, 0.55);
    box-shadow: inset 0 0 0 1.5px var(--ac);
    color: var(--ac);
    animation: oi-pop 340ms var(--ease-in);
  }
  .opt:not(.on):not(:hover) .oi :global(svg.vc) {
    opacity: 0.8;
    filter: saturate(0.55);
  }
  @keyframes oi-pop {
    40% {
      transform: scale(1.18) rotate(-8deg);
    }
  }
  .ot {
    flex: 1;
    min-width: 0;
    display: grid;
    text-align: left;
    line-height: 1.3;
  }
  .ot small {
    font-size: 11px;
    color: var(--ink-3);
    font-weight: 500;
  }
  .opt.two {
    padding-top: 6px;
    padding-bottom: 6px;
  }
  .ok {
    display: grid;
    color: var(--ac);
    opacity: 0;
    transform: translateX(-4px) scale(0.6);
    transition:
      opacity var(--t-micro),
      transform var(--t-el) var(--ease);
  }
  .opt.on .ok {
    opacity: 1;
    transform: none;
  }
  :global(:root[data-gfx='low']) .opt.on .oi {
    animation: none;
  }
  .main {
    display: flex;
    flex-direction: column;
    min-width: 0;
    min-height: 0;
  }
  .toolbar {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 4px 24px 0 0;
  }
  .dotn {
    position: absolute;
    top: 2px;
    right: 2px;
    font-size: 9px;
    background: var(--ac);
    color: var(--ac-ink);
    border-radius: 6px;
    padding: 0 4px;
  }
  .search {
    flex: 1;
    /* аудит 26.11: в окне 1100 px поле не сжималось и выталкивало «Подобрать с VORDA AI» за край */
    min-width: 120px;
    display: flex;
    align-items: center;
    gap: 10px;
    height: 42px;
    padding: 0 12px;
    border-radius: var(--r1);
    background: rgba(255, 255, 255, 0.05);
    border: 1px solid var(--line);
    color: var(--ink-3);
  }
  .search:focus-within {
    border-color: var(--ac-line);
  }
  .si {
    flex: 1;
    border: 0;
    background: none;
    height: 100%;
    min-width: 0;
  }
  .sort {
    width: 190px;
    flex: none;
  }
  .sort :global(.dd-btn) {
    height: 42px;
  }
  .seg {
    display: flex;
    padding: 3px;
    gap: 2px;
    border-radius: var(--r1);
    background: rgba(255, 255, 255, 0.05);
  }
  .seg button {
    display: grid;
    place-items: center;
    width: 36px;
    height: 34px;
    border-radius: 6px;
    color: var(--ink-3);
  }
  .seg button.on {
    background: var(--fill-3);
    color: #fff;
  }
  .aibtn {
    height: 42px;
    flex: none;
  }
  .search input {
    min-width: 0;
  }
  .count {
    padding: 10px 0 6px;
    font-size: 12px;
  }
  .vs {
    flex: 1;
    min-height: 0;
    padding: 8px 24px 40px 0;
    position: relative;
  }
  .spacer {
    position: relative;
  }
  .cell {
    position: absolute;
    left: 0;
    top: 0;
  }
  .cell > :global(.card) {
    height: 100%;
  }
  .sk {
    height: 100%;
    border-radius: var(--r2);
    background: linear-gradient(100deg, rgba(255, 255, 255, 0.03) 30%, rgba(255, 255, 255, 0.07) 50%, rgba(255, 255, 255, 0.03) 70%) 0 0 / 300% 100%;
    animation: sk 1.4s linear infinite;
  }
  @keyframes sk {
    to {
      background-position: -150% 0;
    }
  }
  .li {
    display: grid;
    grid-template-columns: 96px minmax(0, 1fr) 150px 96px 130px;
    align-items: center;
    gap: 14px;
    width: 100%;
    height: 100%;
    padding: 8px 14px 8px 8px;
    border-radius: var(--r2);
    background: rgba(14, 15, 21, 0.86);
    border: 1px solid var(--line);
    text-align: left;
  }
  .li:hover {
    background: rgba(24, 26, 34, 0.92);
  }
  .li img,
  .li .ph {
    width: 96px;
    height: 54px;
    border-radius: var(--r1);
    object-fit: cover;
    flex: none;
    background: var(--bg-3);
  }
  .ln {
    display: grid;
    min-width: 0;
  }
  .lc {
    display: flex;
    justify-content: flex-start;
    min-width: 0;
  }
  .lc .tag {
    max-width: 100%;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  @media (max-width: 900px) {
    .li {
      grid-template-columns: 72px minmax(0, 1fr) 130px 96px;
    }
    .li .lc:last-child {
      display: none;
    }
    .li img,
    .li .ph {
      width: 72px;
      height: 40px;
    }
  }
  .ln span {
    font-size: 12.5px;
    color: var(--ink-3);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
</style>
