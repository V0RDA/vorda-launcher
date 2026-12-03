<script lang="ts">
  // Поиск по Modrinth и CurseForge одним списком: темы, сортировка, «только подходящие» под цель, «Показать ещё».
  // Дубли (один проект на двух сайтах) ядро уже слило в одну карточку.
  import Icon from '../icons/Icon.svelte';
  import ContentCard from './ContentCard.svelte';
  import FeaturedMods from './FeaturedMods.svelte';
  import OptiFineHit from './OptiFineHit.svelte';
  import { app } from '../state/app.svelte';
  import { integratedGpu } from '../logic/boost';
  import GenreChips from './GenreChips.svelte';
  import type { Snippet } from 'svelte';
  import { contentApi, type CatalogKind, type ContentHit, type ContentPage, type ContentQuery, type ContentTarget } from '../bridge/content';
  import { ruQueries } from '../builder/ruQuery';
  import { GENRES_FOR, KIND_LABEL, TOPICS_FOR, formatCount, loaderTitle, topicLabel } from './logic';

  let {
    kind,
    target = null,
    picked = [],
    action = null,
    onaction,
    onopen,
    compact = false,
    category = $bindable(null),
    topicsInline = true,
    extra,
    featured = false,
    slug = null,
    recommended = [],
    optifinePicked = false,
    onoptifine,
  }: {
    kind: CatalogKind;
    target?: ContentTarget | null;
    /** Ключи уже выбранного (корзина) */
    picked?: string[];
    action?: string | null;
    onaction?: (h: ContentHit) => void;
    onopen: (h: ContentHit) => void;
    compact?: boolean;
    /** Тема (можно держать снаружи — в боковой панели каталога) */
    category?: string | null;
    /** Темы чипами над выдачей; false — их показывает боковая панель */
    topicsInline?: boolean;
    /** Доп. строка под карточкой (конструктор: «Аддоны · N» у выбранного мода) */
    extra?: Snippet<[ContentHit]>;
    /** Моды без поиска: сначала основные моды и аддоны к модам сборки (FeaturedMods) */
    featured?: boolean;
    /** Сборка, к модам которой искать аддоны */
    slug?: string | null;
    /** Жанры, которые подходят сборке (карты) — помечены в чипах */
    recommended?: string[];
    /** конструктор: OptiFine отмечен (включится после создания сборки) */
    optifinePicked?: boolean;
    /** конструктор: отметить/снять OptiFine */
    onoptifine?: (on: boolean) => void;
  } = $props();

  let text = $state('');
  let sort = $state<NonNullable<ContentQuery['sort']> | 'auto'>('auto');
  let only = $state(true);
  let bridge = $state(false);
  let items = $state<ContentHit[]>([]);
  let page = $state<ContentPage | null>(null);
  let loading = $state(false);
  let error = $state<string | null>(null);
  let seq = 0;
  /** Во что превратился русский запрос (Modrinth и CurseForge ищут по-английски) — показываем под строкой поиска */
  let asked = $state<string[]>([]);

  const canBridge = $derived(!!target && ((target.loader === 'forge' && target.minecraft === '1.20.1') || (target.loader === 'neoforge' && target.minecraft === '1.21.1')) && kind === 'mod');
  const topics = $derived(TOPICS_FOR[kind] ?? []);
  const genres = $derived(GENRES_FOR[kind] ?? []);
  // OptiFine нет на Modrinth и CurseForge — на запрос «optifine»/«оптифайн» своя карточка первой (03.12)
  const showOptiFine = $derived((kind === 'mod' || kind === 'shader') && /optif|опти\s*фа|оптиф/i.test(text));
  // Встроенная видеокарта: тяжёлые шейдеры роняют драйвер или Java (Natysik53, 03.12) — предупреждаем до установки
  const weakGpu = $derived(kind === 'shader' ? integratedGpu(app.system) : null);
  const showFeatured = $derived(featured && kind === 'mod' && !text.trim() && !category);

  async function load(more = false) {
    const my = ++seq;
    loading = true;
    error = null;
    // 24.11: «Ничего не нашлось» на русские запросы — «рюкзаки», «зомби», «мебель». Русское переводим в английские
    // запросы (builder/ruQuery.ts) и ищем каждый; не поняли ни слова — уходит как есть (у части модов русские названия).
    const raw = text.trim();
    const ru = raw && /[а-яё]/i.test(raw) ? ruQueries(raw, 3) : [];
    const texts = ru.length ? ru : [raw];
    if (!more) asked = ru;
    const q: ContentQuery = {
      kind,
      text: texts[0] || undefined,
      target,
      category,
      sort: sort === 'auto' ? undefined : sort,
      page: more && page ? page.page + 1 : 0,
      onlyCompatible: only,
      showBridge: bridge,
    };
    try {
      const api = await contentApi();
      const pages = texts.length > 1 && !more ? await Promise.all(texts.map((t, i) => (i ? api.search({ ...q, text: t }).catch(() => null) : api.search(q)))) : [await api.search(q)];
      if (my !== seq) return;
      const r = pages[0]!;
      // Несколько запросов — по кругу: первый результат каждого, потом второй…; «Показать ещё» листает первый
      const got: ContentHit[] = [];
      for (let i = 0; i < Math.max(...pages.map((p) => p?.items.length ?? 0)); i++)
        for (const p of pages) if (p?.items[i] && !got.some((x) => x.key === p.items[i].key)) got.push(p.items[i]);
      page = { ...r, total: Math.max(r.total, got.length) };
      items = more ? [...items, ...got.filter((h) => !items.some((x) => x.key === h.key))] : got;
    } catch (e) {
      if (my !== seq) return;
      error = (e as Error).message;
      if (!more) items = [];
    } finally {
      if (my === seq) loading = false;
    }
  }

  // Русские описания, которые VORDA AI дописал после выдачи, — подставляем в карточки на месте.
  $effect(() => {
    let off: (() => void) | null = null;
    let dead = false;
    void contentApi()
      .then((api) => api.onNotes((notes) => (items = items.map((h) => (notes[h.key] ? { ...h, summaryRu: notes[h.key] } : h)))))
      .then((f) => (dead ? f() : (off = f)));
    return () => {
      dead = true;
      off?.();
    };
  });

  // Перезапрос при смене условий; ввод текста — с задержкой 300 мс (бережём лимиты API).
  let timer: ReturnType<typeof setTimeout>;
  $effect(() => {
    void [kind, target?.minecraft, target?.loader, category, sort, only, bridge];
    const typed = text;
    clearTimeout(timer);
    timer = setTimeout(() => void load(), typed ? 300 : 0);
    return () => clearTimeout(timer);
  });

  const sources = $derived(page?.sources);
</script>

<section class="cb" class:compact>
  <div class="qbar">
    <label class="search">
      <Icon name="search" size={17} />
      <input bind:value={text} placeholder="Найти: {KIND_LABEL[kind].toLowerCase()}" aria-label="Поиск: {KIND_LABEL[kind]}" />
      {#if text}<button class="ibtn tight" onclick={() => (text = '')} aria-label="Очистить"><Icon name="x" size={15} /></button>{/if}
    </label>
    <select class="input sel" bind:value={sort} aria-label="Сортировка">
      <option value="auto">{text ? 'По совпадению' : 'Популярные'}</option>
      <option value="downloads">По загрузкам</option>
      <option value="updated">Недавно обновлённые</option>
      <option value="newest">Новые</option>
    </select>
  </div>

  {#if asked.length}
    <p class="asked muted small"><Icon name="translate" size={13} />Ищем по-английски: {asked.join(', ')}</p>
  {/if}

  {#if genres.length && topicsInline}
    <GenreChips {genres} bind:value={category} {recommended} />
  {:else if topics.length && topicsInline}
    <div class="topics" role="group" aria-label="Темы">
      <button class="chip fx tight" class:on={!category} onclick={() => (category = null)}>Все</button>
      {#each topics as t (t)}
        <button class="chip fx tight" class:on={category === t} onclick={() => (category = category === t ? null : t)}>{topicLabel(t)}</button>
      {/each}
    </div>
  {/if}

  {#if target}
    <div class="target">
      <span class="tag ac">Minecraft {target.minecraft || '—'} · {loaderTitle(target.loader)}{target.loaderVersion ? ` ${target.loaderVersion}` : ''}</span>
      <label class="tgl"><input type="checkbox" bind:checked={only} />Только подходящие</label>
      {#if canBridge}
        <label class="tgl" title="Моды для Fabric можно запустить на Forge через мод Connector, но не всегда"><input type="checkbox" bind:checked={bridge} />Моды Fabric через Connector</label>
      {/if}
    </div>
  {/if}

  <div class="state" aria-live="polite">
    {#if sources}
      <span class="src"><span class="dot {sources.modrinth.state === 'ok' ? 'ok' : 'bad'}"></span>Modrinth</span>
      <span class="src" title={sources.curseforge.message ?? ''}><span class="dot {sources.curseforge.state === 'ok' ? 'ok' : sources.curseforge.state === 'off' ? '' : 'bad'}"></span>CurseForge</span>
      {#if page && page.total}<span class="muted">≈ {formatCount(page.total)}</span>{/if}
      {#if page?.stale}<span class="tag warn">Нет сети — показываем сохранённое</span>{/if}
      {#if sources.curseforge.state !== 'ok' && sources.curseforge.message}<span class="muted small">{sources.curseforge.message}</span>{/if}
    {/if}
  </div>

  {#if showFeatured}
    <FeaturedMods {target} {slug} {picked} {action} {onaction} {onopen} {extra} />
    <h3 class="lbl all">Все моды</h3>
  {/if}

  {#if weakGpu}
    <p class="gpuwarn" role="note"><Icon name="alert" size={15} /><span>Игра пойдёт на встроенной видеокарте ({weakGpu}). Тяжёлые шейдеры на ней часто роняют игру — бери лёгкие: <b>MakeUp Ultra Fast</b>, <b>Sildur's Vibrant Lite</b> или Complementary с профилем «Potato». Если игра всё же вылетит, лаунчер предложит выключить шейдеры.</span></p>
  {/if}
  {#if error}
    <div class="empty" role="alert"><Icon name="alert" size={22} /><b>Каталог не ответил</b><span>{error}</span><button class="btn sm fx" onclick={() => load()}>Обновить</button></div>
  {:else if !items.length && loading}
    <div class="grid">{#each Array(compact ? 4 : 8) as _, i (i)}<div class="skel"></div>{/each}</div>
  {:else if !items.length && !showOptiFine}
    <div class="empty"><Icon name="search" size={22} /><b>{page?.notice ?? 'Ничего не нашлось.'}</b>
      {#if target && only}<button class="btn sm fx" onclick={() => (only = false)}>Показать и неподходящие</button>{/if}
    </div>
  {:else}
    <div class="grid">
      {#if showOptiFine}<OptiFineHit {target} {slug} picked={optifinePicked} onpick={onoptifine} />{/if}
      {#each items as h (h.key)}
        <ContentCard hit={h} added={picked.includes(h.key)} {action} {onaction} {onopen} {extra} />
      {/each}
    </div>
    {#if page && page.page + 1 < page.pages}
      <button class="btn more fx" disabled={loading} onclick={() => load(true)}>{loading ? 'Загружаем…' : 'Показать ещё'}</button>
    {/if}
  {/if}
</section>

<style>
  .cb {
    display: grid;
    gap: 12px;
    align-content: start;
  }
  .qbar {
    display: flex;
    gap: 8px;
  }
  .search {
    flex: 1;
    display: flex;
    align-items: center;
    gap: 10px;
    height: 44px;
    padding: 0 6px 0 14px;
    border-radius: var(--r1);
    background: rgba(255, 255, 255, 0.05);
    border: 1px solid var(--line);
    color: var(--ink-3);
  }
  .search:focus-within {
    border-color: var(--ac-line);
  }
  .search input {
    flex: 1;
    min-width: 0;
    height: 100%;
    border: 0;
    background: none;
    color: var(--ink);
  }
  .sel {
    width: 210px;
    color-scheme: dark;
    background-color: rgba(20, 21, 28, 0.9);
  }
  .topics {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
  .target {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 14px;
    font-size: 13px;
  }
  .tgl {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    color: var(--ink-2);
    cursor: pointer;
  }
  .tgl input {
    accent-color: var(--ac);
  }
  .asked {
    display: flex;
    align-items: center;
    gap: 6px;
    margin: 0;
  }
  .state {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 12px;
    min-height: 20px;
    font-size: 12px;
    color: var(--ink-3);
  }
  .src {
    display: inline-flex;
    align-items: center;
    gap: 6px;
  }
  .small {
    font-size: 12px;
  }
  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(300px, 1fr));
    gap: 12px;
  }
  .compact .grid {
    grid-template-columns: repeat(auto-fill, minmax(270px, 1fr));
  }
  .skel {
    height: 168px;
    border-radius: var(--r2);
    background: linear-gradient(90deg, var(--fill) 0%, var(--fill-2) 50%, var(--fill) 100%);
    background-size: 200% 100%;
    animation: shimmer 1.4s linear infinite;
  }
  @keyframes shimmer {
    to {
      background-position: -200% 0;
    }
  }
  .empty {
    display: grid;
    justify-items: center;
    gap: 8px;
    padding: 40px 16px;
    text-align: center;
    color: var(--ink-3);
    border: 1px dashed var(--line-2);
    border-radius: var(--r2);
  }
  .empty b {
    color: var(--ink);
  }
  .empty span {
    max-width: 520px;
    font-size: 13px;
  }
  .more {
    justify-self: center;
  }
  .all {
    margin: 6px 0 -2px;
  }
  .gpuwarn {
    display: flex;
    gap: 8px;
    align-items: flex-start;
    margin: 0 0 12px;
    padding: 10px 12px;
    border-radius: var(--r2);
    border: 1px solid color-mix(in srgb, var(--warn) 45%, var(--line));
    background: var(--glass-solid);
    font-size: 13px;
    color: var(--ink-2);
  }
  .gpuwarn :global(svg) {
    flex: none;
    margin-top: 2px;
    color: var(--warn);
  }
</style>
