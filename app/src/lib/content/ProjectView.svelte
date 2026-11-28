<script lang="ts">
  // Страница проекта каталога: обложка, авторы и ссылки на площадки (атрибуция), совместимость с целью,
  // галерея, что делает проект по-русски, зависимости подходящей версии. Списка версий нет (23.11): версию под сборку
  // лаунчер выбирает сам, таблица только путала.
  import Icon from '../icons/Icon.svelte';
  import GenCover from '../components/GenCover.svelte';
  import Ribbon from '../components/Ribbon.svelte';
  import { layer } from '../actions/layer';
  import { call } from '../bridge';
  import { contentApi, type ContentHit, type ContentProject, type ContentTarget } from '../bridge/content';
  import { KIND_ONE, ago, compatBadge, decodeEntities, formatCount, formatSize, isRussian, loaderTitle, projectRu, sourcesLabel, topicLabel, versionRange } from './logic';

  let {
    hit,
    target = null,
    action = null,
    added = false,
    onaction,
  }: { hit: ContentHit; target?: ContentTarget | null; action?: string | null; added?: boolean; onaction?: (h: ContentHit) => void } = $props();

  let p = $state<ContentProject | null>(null);
  let error = $state<string | null>(null);
  let full = $state(false);
  let shot = $state<number | null>(null);

  $effect(() => {
    const key = hit.key;
    p = null;
    error = null;
    void contentApi()
      .then((api) => api.project(key, target))
      .then((r) => (p = r))
      .catch((e) => (error = (e as Error).message));
  });

  // У проектов организаций Modrinth список участников бывает пуст — тогда автор из карточки поиска.
  const view = $derived(p ? (p.authors.length ? p : { ...p, authors: hit.authors }) : hit);
  const badge = $derived(compatBadge(view.compat));
  const bestVersion = $derived(p?.versions.find((v) => v.id === p?.best) ?? null);
  const open = (url: string) => void call('open_url', { url }).catch(() => window.open(url, '_blank', 'noopener'));
  const text = $derived(p ? decodeEntities(p.body) : '');
  const body = $derived(full ? text : text.slice(0, 1400));
  // По-русски: ручное описание или заметка VORDA AI (у проекта или у карточки поиска), русский текст автора,
  // иначе — что это по темам площадки. Английский текст автора — свёрнут под кнопкой.
  const ru = $derived(p ? projectRu(p, hit.summaryRu) : null);
  const bodyRu = $derived(!!p && isRussian(p.body.slice(0, 600)));
  let author = $state(false);
  const WHAT: Record<string, string> = { mod: 'Что делает мод', world: 'Что за карта', shader: 'Какой это шейдер', resourcepack: 'Что меняет ресурспак', modpack: 'Что за сборка', datapack: 'Что меняет дополнение', plugin: 'Что делает плагин' };
</script>

<div class="pv">
  <header class="hd">
    <span class="ico">{#if view.icon}<img src={view.icon} alt="" width="88" height="88" decoding="async" />{:else}<GenCover name={view.title} loader={view.loaders.find((l) => l !== 'minecraft') ?? ''} compact />{/if}</span>
    <div class="ht">
      <span class="lbl">{KIND_ONE[view.kind]} · {sourcesLabel(view.sources)}</span>
      <h2 class="disp">{view.title}</h2>
      <span class="by">Автор{view.authors.length > 1 ? 'ы' : ''}: {view.authors.join(', ') || 'не указан'}</span>
      <div class="stats">
        <span><Icon name="download" size={14} />{formatCount(view.downloads)} загрузок</span>
        {#if view.updated}<span><Icon name="clock" size={14} />обновлён {ago(view.updated)}</span>{/if}
        {#if p?.license}<span><Icon name="shield" size={14} />{p.license}</span>{/if}
        {#if versionRange(view.gameVersions)}<span class="mono">MC {versionRange(view.gameVersions)}</span>{/if}
      </div>
    </div>
  </header>

  {#if badge && view.compat}
    <div class="compat {badge.cls}">
      <Icon name={badge.cls === 'ok' ? 'check' : badge.cls === 'bad' ? 'alert' : 'info'} size={18} />
      <div>
        <b>{badge.label}{target ? ` для Minecraft ${target.minecraft} · ${loaderTitle(target.loader)}` : ''}</b>
        {#if view.compat.reason && view.compat.reason !== badge.label}<span>{view.compat.reason}</span>{/if}
        {#if bestVersion?.size}<span>≈ {formatSize(bestVersion.size)}</span>{/if}
      </div>
    </div>
  {/if}

  <div class="acts">
    {#if action && onaction}
      <button class="btn primary fx" disabled={view.compat?.status === 'no' && !added} onclick={() => onaction?.(hit)}>
        <Icon name={added ? 'check' : 'plus'} size={16} />{added ? 'В списке' : action}
      </button>
    {/if}
    {#each view.sources as s (s.source)}
      <button class="btn ghost fx" onclick={() => open(s.url)}><Icon name="external" size={15} />Страница на {s.source === 'modrinth' ? 'Modrinth' : 'CurseForge'}</button>
    {/each}
  </div>

  {#if error}
    <p class="err" role="alert">{error}</p>
  {:else if !p}
    <p class="muted"><span class="spin"></span>Загружаем страницу проекта…</p>
  {:else}
    {#if p.gallery.length}
      <Ribbon label="Галерея">
      {#snippet children(track)}
      <div class="gal" role="list" aria-label="Галерея" use:track>
        {#each p?.gallery ?? [] as g, i (`${i}:${g.url}`)}
          <div role="listitem">
            <button class="shot fx tight" onclick={() => (shot = i)} aria-label={g.title ?? `Снимок ${i + 1}`}>
              <img src={g.url} alt={g.title ?? ''} width="240" height="135" loading="lazy" decoding="async" />
            </button>
          </div>
        {/each}
      </div>
      {/snippet}
      </Ribbon>
    {/if}

    {#if p.categories.length || p.loaders.length}
      <div class="tags">
        {#each p.loaders.filter((l) => l !== 'minecraft') as l (l)}<span class="tag">{loaderTitle(l)}</span>{/each}
        {#each p.categories as c (c)}<span class="tag">{topicLabel(c)}</span>{/each}
      </div>
    {/if}

    {#if p.dependencies.length}
      <section>
        <h3 class="lbl">Что ещё нужно этому моду</h3>
        <ul class="deps">
          {#each p.dependencies as d, i (`${i}:${d.key}`)}
            <li>
              <span class="tag {d.kind === 'required' ? 'ac' : d.kind === 'incompatible' ? 'bad' : ''}">{d.kind === 'required' ? 'Нужен — добавим сами' : d.kind === 'incompatible' ? 'Несовместим' : 'По желанию'}</span>
              {d.title}
            </li>
          {/each}
        </ul>
      </section>
    {/if}

    <section>
      <h3 class="lbl">{WHAT[p.kind] ?? 'Описание'}</h3>
      {#if ru}<p class="ru">{ru}</p>{/if}
      {#if p.body && (bodyRu || !ru || author)}
        <div class="body">{body}{#if text.length > 1400 && !full}…{/if}</div>
        {#if text.length > 1400}<button class="btn sm ghost fx" onclick={() => (full = !full)}>{full ? 'Свернуть' : 'Показать полностью'}</button>{/if}
      {/if}
      {#if !bodyRu && p.body}
        {#if ru}
          <button class="btn sm ghost fx" aria-expanded={author} onclick={() => ((author = !author), (full = false))}><Icon name="translate" size={14} />{author ? 'Скрыть описание автора' : 'Описание автора (на английском)'}</button>
        {:else}
          <p class="muted small">Русского описания пока нет</p>
        {/if}
      {/if}
    </section>


    {#if p.links.length}
      <div class="links">
        {#each p.links as l, i (`${i}:${l.url}`)}<button class="btn sm ghost fx" onclick={() => open(l.url)}><Icon name="link" size={14} />{l.label}</button>{/each}
      </div>
    {/if}
  {/if}
</div>

{#if shot !== null && p}
  <button class="lightbox" onclick={() => (shot = null)} aria-label="Закрыть снимок" use:layer={{ close: () => (shot = null) }}>
    <img src={p.gallery[shot].url} alt={p.gallery[shot].title ?? ''} />
    {#if p.gallery[shot].title}<span>{p.gallery[shot].title}</span>{/if}
  </button>
{/if}

<style>
  .pv {
    display: grid;
    gap: 16px;
  }
  .hd {
    display: flex;
    gap: 16px;
  }
  .ico {
    flex: none;
    width: 88px;
    height: 88px;
    border-radius: var(--r2);
    overflow: hidden;
    display: grid;
    place-items: center;
    background: var(--bg-3);
    color: var(--ac);
  }
  .ico img {
    width: 100%;
    height: 100%;
    object-fit: cover;
  }
  .ht {
    display: grid;
    gap: 4px;
    min-width: 0;
  }
  .ht h2 {
    margin: 0;
    font-size: 24px;
    line-height: 1.15;
  }
  .by {
    color: var(--ink-2);
    font-size: 13px;
  }
  .stats {
    display: flex;
    flex-wrap: wrap;
    gap: 14px;
    font-size: 12px;
    color: var(--ink-3);
  }
  .stats span {
    display: inline-flex;
    align-items: center;
    gap: 5px;
  }
  .compat {
    display: flex;
    gap: 10px;
    padding: 12px 14px;
    border-radius: var(--r1);
    background: var(--fill);
  }
  .compat div {
    display: grid;
    gap: 2px;
    font-size: 13px;
  }
  .compat span {
    color: var(--ink-2);
  }
  .compat.ok {
    background: var(--ok-soft);
    color: var(--ok);
  }
  .compat.warn {
    background: var(--warn-soft);
    color: var(--warn);
  }
  .compat.bad {
    background: var(--bad-soft);
    color: #ffb3b3;
  }
  .compat.info {
    background: var(--ac-soft);
    color: var(--ac);
  }
  .acts,
  .links,
  .tags {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
  }
  .gal {
    display: flex;
    gap: 8px;
    overflow-x: auto;
    scrollbar-width: none;
    padding-bottom: 4px;
  }
  .shot {
    flex: none;
    width: 240px;
    height: 135px;
    border-radius: var(--r1);
    overflow: hidden;
    background: var(--bg-3);
  }
  .shot img {
    width: 100%;
    height: 100%;
    object-fit: cover;
  }
  section {
    display: grid;
    gap: 8px;
  }
  h3 {
    margin: 0;
  }
  .ru {
    margin: 0;
    font-size: 15px;
    color: var(--ink);
  }
  .body {
    white-space: pre-line;
    font-size: 14px;
    line-height: 1.55;
    color: var(--ink-2);
  }
  .deps {
    list-style: none;
    margin: 0;
    padding: 0;
    display: grid;
    gap: 6px;
    font-size: 14px;
  }
  .deps li {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .err {
    color: #ffb3b3;
  }
  .small {
    font-size: 12px;
    margin: 0;
  }
  .lightbox {
    position: fixed;
    inset: 0;
    z-index: calc(var(--z-sheet) + 5);
    display: grid;
    place-items: center;
    align-content: center;
    gap: 10px;
    background: rgba(3, 4, 6, 0.88);
    animation: fadeIn var(--t-el) both;
  }
  .lightbox img {
    max-width: 92vw;
    max-height: 82vh;
    border-radius: var(--r2);
  }
</style>
