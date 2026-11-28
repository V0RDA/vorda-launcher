<script lang="ts">
  // Карточка проекта каталога: обложка, автор (атрибуция), загрузки, обновление, источники, совместимость с целью.
  import Icon from '../icons/Icon.svelte';
  import GenCover from '../components/GenCover.svelte';
  import type { Snippet } from 'svelte';
  import type { ContentHit } from '../bridge/content';
  import { ago, compatBadge, formatCount, isRussian, loaderTitle, ruLine, sourcesLabel, topicLabel, versionRange } from './logic';

  let {
    hit,
    added = false,
    action = null,
    onopen,
    onaction,
    extra,
  }: {
    extra?: Snippet<[ContentHit]>;
    hit: ContentHit;
    added?: boolean;
    /** Подпись кнопки действия («Добавить», «Установить»); null — без кнопки */
    action?: string | null;
    onopen: (h: ContentHit) => void;
    onaction?: (h: ContentHit) => void;
  } = $props();

  const badge = $derived(compatBadge(hit.compat));
  const loaders = $derived(hit.loaders.filter((l) => !['minecraft', 'datapack'].includes(l)).slice(0, 4));
  const range = $derived(versionRange(hit.gameVersions));
  const blocked = $derived(hit.compat?.status === 'no');
  const line = $derived(ruLine(hit));
  const foreign = $derived(!!hit.summary && line !== hit.summary && !isRussian(hit.summary));
  let original = $state(false);
</script>

<article class="card fx" class:added>
  <button class="open" onclick={() => onopen(hit)} aria-label="Открыть {hit.title}">
    <span class="ico">
      {#if hit.icon}
        <img src={hit.icon} alt="" width="64" height="64" loading="lazy" decoding="async" />
      {:else}
        <GenCover name={hit.title} loader={loaders[0] ?? ''} compact />
      {/if}
    </span>
    <span class="txt">
      <b class="t">{hit.title}</b>
      <span class="by">{hit.authors.length ? hit.authors.slice(0, 2).join(', ') : 'автор не указан'} · {sourcesLabel(hit.sources)}</span>
      <span class="sum" lang={original ? undefined : 'ru'}>{original ? hit.summary : line}</span>
    </span>
  </button>
  {#if foreign}
    <button class="orig" onclick={() => (original = !original)} aria-pressed={original}>{original ? 'Коротко по-русски' : 'Описание автора'}</button>
  {/if}
  <div class="meta">
    <span title="Загрузки на всех площадках"><Icon name="download" size={13} />{formatCount(hit.downloads)}</span>
    {#if hit.updated}<span title="Обновление"><Icon name="clock" size={13} />{ago(hit.updated)}</span>{/if}
    {#if range}<span class="mono" title="Версии Minecraft">{range}</span>{/if}
  </div>
  <div class="foot">
    <div class="tags">
      {#if badge}
        <span class="tag {badge.cls === 'info' ? 'ac' : badge.cls}" title={hit.compat?.reason}>{badge.label}</span>
      {/if}
      {#if loaders.length}<span class="tag" title={loaders.map(loaderTitle).join(', ')}>{loaderTitle(loaders[0])}{loaders.length > 1 ? ` +${loaders.length - 1}` : ''}</span>{/if}
      {#if !badge && hit.categories[0]}<span class="tag">{topicLabel(hit.categories[0])}</span>{/if}
    </div>
    {#if action && onaction}
      <button class="btn sm act {added ? 'ghost' : ''} fx tight" disabled={blocked && !added} title={blocked ? hit.compat?.reason : undefined} onclick={() => onaction?.(hit)}>
        <Icon name={added ? 'check' : 'plus'} size={15} />{added ? 'В списке' : action}
      </button>
    {/if}
  </div>
  {#if blocked && hit.compat}<p class="why">{hit.compat.reason}</p>{/if}
  {@render extra?.(hit)}
</article>

<style>
  .card {
    display: grid;
    gap: 10px;
    padding: 14px;
    border-radius: var(--r2);
    background: var(--glass-solid);
    border: 1px solid var(--line);
    transition:
      transform 180ms var(--ease),
      border-color var(--t-el);
    contain: content;
  }
  .card:hover {
    transform: translateY(-3px);
    border-color: var(--line-2);
  }
  .card.added {
    border-color: var(--ac-line);
  }
  .open {
    display: flex;
    gap: 12px;
    text-align: left;
    min-width: 0;
  }
  .ico {
    flex: none;
    width: 64px;
    height: 64px;
    border-radius: var(--r1);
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
  .txt {
    display: grid;
    gap: 3px;
    min-width: 0;
  }
  .t {
    font-size: 15px;
    font-weight: 800;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .by {
    font-size: 12px;
    color: var(--ink-3);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .sum {
    font-size: 13px;
    color: var(--ink-2);
    display: -webkit-box;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    -webkit-box-orient: vertical;
    overflow: hidden;
  }
  .meta {
    display: flex;
    flex-wrap: wrap;
    gap: 12px;
    font-size: 12px;
    color: var(--ink-3);
  }
  .meta span {
    display: inline-flex;
    align-items: center;
    gap: 4px;
  }
  .foot {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
  }
  .tags {
    display: flex;
    flex-wrap: wrap;
    gap: 4px;
    min-width: 0;
  }
  .orig {
    justify-self: start;
    margin-top: -4px;
    font-size: 12px;
    font-weight: 600;
    color: var(--ink-3);
    text-decoration: underline dotted;
    text-underline-offset: 3px;
  }
  .orig:hover {
    color: var(--ink);
  }
  /* Медная — только у карточки под курсором или фокусом: одна главная кнопка на экране */
  .act:not(.ghost):not(:disabled) {
    background: var(--fill-2);
    color: var(--ink);
    transition:
      background-color var(--t-el),
      color var(--t-el);
  }
  .card:hover .act:not(.ghost):not(:disabled),
  .card:focus-within .act:not(.ghost):not(:disabled) {
    background: var(--ac);
    color: var(--ac-ink);
  }
  .why {
    font-size: 12px;
    color: #ffb3b3;
    margin: 0;
  }
</style>
