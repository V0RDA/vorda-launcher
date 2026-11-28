<script lang="ts">
  // Вкладка каталога для одного типа (моды, сборки Modrinth/CF, ресурспаки, шейдеры, датапаки, плагины).
  // Раскладка как у «Сборок VORDA»: слева панель (для какой сборки — карточками, темы; у плагинов — режим и ядро),
  // справа строка вкладок (snippet tabs — на том же месте, что и в каталоге VORDA) и выдача.
  // Плагины: «В свою сборку» — только с версией-модом (заработают в мире с друзьями через VORDA Link);
  // «Свой сервер» — ядро и версия, фильтр по платформе ядра.
  import type { Snippet } from 'svelte';
  import Icon from '../icons/Icon.svelte';
  import Sheet from '../components/Sheet.svelte';
  import ContentBrowser from './ContentBrowser.svelte';
  import ProjectView from './ProjectView.svelte';
  import PackChoice from './PackChoice.svelte';
  import GenreChips from './GenreChips.svelte';
  import { call } from '../bridge';
  import { contentApi, type CatalogKind, type ContentHit, type ContentTarget, type ServerCore } from '../bridge/content';
  import { cartFromHit, GENRES_FOR, TOPICS_FOR, topicLabel, worldGenresFor } from './logic';
  import { app } from '../state/app.svelte';
  import { toasts } from '../state/toasts.svelte';
  import { builder } from '../builder/builderState.svelte';

  let { kind, tabs }: { kind: CatalogKind; tabs?: Snippet } = $props();

  let packSlug = $state<string>('');
  let packTarget = $state<ContentTarget | null>(null);
  let opened = $state<ContentHit | null>(null);
  let cores = $state<ServerCore[] | null>(null);
  let core = $state('paper');
  let mc = $state('1.21.1');
  let plugMode = $state<'pack' | 'server'>('pack');
  let category = $state<string | null>(null);

  // Тема своя у каждого типа
  $effect(() => {
    void kind;
    category = null;
  });

  // Ресурспаки и карты встают и в чистый Minecraft
  const modded = $derived(app.library.filter((i) => i.loader !== 'Vanilla' || kind === 'resourcepack' || kind === 'world'));
  const pack = $derived(app.library.find((i) => i.slug === packSlug) ?? null);

  $effect(() => {
    const s = packSlug;
    packTarget = null;
    if (s) void contentApi().then((api) => api.target(s)).then((t) => (packSlug === s ? (packTarget = t) : null)).catch(() => (packSlug = ''));
  });

  $effect(() => {
    if (kind === 'plugin' && !cores) void contentApi().then((api) => api.serverCores()).then((c) => (cores = c)).catch(() => (cores = []));
  });
  const coreInfo = $derived(cores?.find((c) => c.id === core) ?? null);
  const coreVersions = $derived(coreInfo?.versions.slice(0, 40) ?? []);
  $effect(() => {
    if (coreVersions.length && !coreVersions.includes(mc) && core !== 'velocity') mc = coreVersions.find((v) => v === '1.21.1') ?? coreVersions[0];
  });
  const serverTarget = $derived<ContentTarget>({ minecraft: core === 'velocity' ? '' : mc, loader: core });

  const server = $derived(kind === 'plugin' && plugMode === 'server');
  const target = $derived(server ? serverTarget : kind === 'modpack' ? null : packTarget);
  const action = $derived(kind === 'modpack' ? 'Установить' : !server && pack ? (kind === 'world' ? 'Добавить в сборку' : 'Добавить') : null);
  const topics = $derived(TOPICS_FOR[kind] ?? []);
  const genres = $derived(GENRES_FOR[kind] ?? []);

  // Карты под сборку: жанры по темам сборки в каталоге VORDA (RPG → приключения, хоррор → хоррор…)
  let packGenres = $state<string[]>([]);
  $effect(() => {
    const id = kind === 'world' ? pack?.packId : null;
    packGenres = [];
    if (id) void call('catalog_pack', { id }).then((d) => pack?.packId === id && (packGenres = worldGenresFor(d?.genres ?? []))).catch(() => {});
  });

  async function act(h: ContentHit) {
    if (kind === 'modpack') {
      try {
        await (await contentApi()).installModpack(h);
        toasts.ok(`Ставим «${h.title}»`, 'Прогресс — в карточке библиотеки и в Центре управления.');
      } catch (e) {
        toasts.error('Не получилось начать установку', (e as Error).message);
      }
      return;
    }
    if (pack) builder.open({ mode: 'add', slug: pack.slug, name: pack.name, items: [cartFromHit(h)] });
  }
</script>

<aside class="side scroll" aria-label="Фильтры">
  {#if kind === 'plugin'}
    <section>
      <span class="lbl">Куда ставить</span>
      <div class="modes" role="radiogroup" aria-label="Куда ставить плагины">
        <button class="mode fx tight" class:on={plugMode === 'pack'} role="radio" aria-checked={plugMode === 'pack'} onclick={() => (plugMode = 'pack')}>
          <Icon name="party" size={17} /><span><b>В свою сборку</b><small>Мир с друзьями через VORDA Link</small></span>
        </button>
        <button class="mode fx tight" class:on={plugMode === 'server'} role="radio" aria-checked={plugMode === 'server'} onclick={() => (plugMode = 'server')}>
          <Icon name="server" size={17} /><span><b>Свой сервер</b><small>Paper, Purpur, Folia — любые плагины</small></span>
        </button>
      </div>
      {#if plugMode !== 'pack'}<p class="note">Свой сервер на ПК появится в следующей версии лаунчера.</p>{/if}
    </section>
  {/if}

  {#if kind !== 'modpack' && !server}
    <section>
      <span class="lbl">Для сборки</span>
      <PackChoice packs={modded} bind:value={packSlug} emptyLabel={kind === 'plugin' ? null : 'Просто смотрю'} />
      {#if kind === 'plugin' && !pack}<p class="note">Выбери сборку</p>{/if}
    </section>
  {/if}

  {#if server}
    <section>
      <span class="lbl">Ядро сервера</span>
      <div class="modes" role="radiogroup" aria-label="Ядро сервера">
        {#each (cores ?? []).filter((c) => c.plugins) as c (c.id)}
          <button class="mode fx tight" class:on={core === c.id} role="radio" aria-checked={core === c.id} onclick={() => (core = c.id)}>
            <span><b>{c.title}{#if c.recommended}<em>рекомендуем</em>{/if}</b><small>{c.text}</small></span>
          </button>
        {:else}
          <p class="muted"><span class="spin"></span>Загружаем…</p>
        {/each}
      </div>
    </section>
    {#if core !== 'velocity' && coreVersions.length}
      <section>
        <span class="lbl">Версия Minecraft</span>
        <select class="input dark" bind:value={mc} aria-label="Версия Minecraft сервера">{#each coreVersions as v (v)}<option>{v}</option>{/each}</select>
      </section>
    {/if}
  {/if}

  {#if genres.length}
    <section>
      <span class="lbl">Жанры</span>
      <GenreChips {genres} bind:value={category} recommended={packGenres} column />
    </section>
  {:else if topics.length}
    <section>
      <span class="lbl">Темы</span>
      <div class="topics" role="radiogroup" aria-label="Темы">
        <button class="topic fx tight" class:on={!category} role="radio" aria-checked={!category} onclick={() => (category = null)}>Все</button>
        {#each topics as t (t)}
          <button class="topic fx tight" class:on={category === t} role="radio" aria-checked={category === t} onclick={() => (category = category === t ? null : t)}>{topicLabel(t)}</button>
        {/each}
      </div>
    </section>
  {/if}
</aside>

<section class="cmain">
  {@render tabs?.()}
  <div class="vs scroll">
    {#key kind + (target ? `${target.minecraft}|${target.loader}` : '')}
      <ContentBrowser {kind} {target} {action} bind:category topicsInline={false} featured={kind === 'mod'} slug={packSlug || null} recommended={packGenres} onaction={act} onopen={(h) => (opened = h)} />
    {/key}
  </div>
</section>

{#if opened}
  <Sheet title={opened.title} width={820} onclose={() => (opened = null)}>
    <ProjectView hit={opened} {target} {action} onaction={(h) => (act(h), (opened = null))} />
    {#if !action && !server}
      <p class="muted small hint">Чтобы добавить, выбери сборку слева</p>
    {/if}
  </Sheet>
{/if}

<style>
  .side {
    min-height: 0;
    padding: 8px 12px 48px 0;
    display: grid;
    align-content: start;
    gap: 20px;
    animation: up var(--t-panel) var(--ease-in) both;
  }
  section {
    display: grid;
    gap: 8px;
  }
  .note {
    margin: 0;
    font-size: 12px;
    line-height: 1.5;
    color: var(--ink-3);
  }
  .modes {
    display: grid;
    gap: 4px;
  }
  .mode {
    display: flex;
    gap: 10px;
    align-items: flex-start;
    padding: 8px 10px;
    border-radius: var(--r1);
    text-align: left;
    color: var(--ink-3);
    border: 1px solid transparent;
    transition:
      background-color var(--t-el),
      border-color var(--t-el);
  }
  .mode:hover {
    background: var(--fill);
  }
  .mode.on {
    background: var(--fill-2);
    border-color: var(--ac-line);
    color: var(--ac);
  }
  .mode span {
    display: grid;
    gap: 2px;
  }
  .mode b {
    display: flex;
    align-items: center;
    gap: 6px;
    font-size: 13px;
    color: var(--ink);
  }
  .mode em {
    font-style: normal;
    font-size: 10px;
    font-weight: 700;
    color: var(--ok);
  }
  .mode small {
    font-size: 11px;
    color: var(--ink-3);
  }
  .topics {
    display: grid;
    gap: 2px;
  }
  .topic {
    text-align: left;
    padding: 7px 10px;
    border-radius: var(--r1);
    font-size: 13px;
    font-weight: 600;
    color: var(--ink-2);
  }
  .topic:hover {
    background: var(--fill);
  }
  .topic.on {
    background: var(--fill-2);
    color: var(--ac);
  }
  .dark {
    height: 38px;
    padding: 0 10px;
    color-scheme: dark;
    background-color: rgba(20, 21, 28, 0.9);
  }
  .cmain {
    display: flex;
    flex-direction: column;
    min-width: 0;
    min-height: 0;
  }
  .vs {
    flex: 1;
    min-height: 0;
    padding: 8px 24px 48px 0;
  }
  .small {
    font-size: 12px;
  }
  .hint {
    margin-top: 12px;
  }
</style>
