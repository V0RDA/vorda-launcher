<script lang="ts">
  // «Для какой сборки» — карточками (обложка, имя, загрузчик и версия) вместо системного списка.
  // Узкая колонка: строки-карточки; пустой выбор — «Просто смотрю».
  import GenCover from '../components/GenCover.svelte';
  import Icon from '../icons/Icon.svelte';
  import type { Instance } from '../bridge/types';
  import { sfx } from '../sound/audio';

  let {
    packs,
    value = $bindable(''),
    emptyLabel = 'Просто смотрю',
    emptyText = 'Без проверки под сборку',
  }: { packs: Instance[]; value?: string; emptyLabel?: string | null; emptyText?: string } = $props();

  function pick(slug: string) {
    if (slug === value) return;
    value = slug;
    sfx('select');
  }
</script>

<div class="pc" role="radiogroup" aria-label="Сборка">
  {#if emptyLabel}
    <button class="row fx tight" class:on={!value} role="radio" aria-checked={!value} onclick={() => pick('')}>
      <span class="cv none"><Icon name="eye" size={18} /></span>
      <span class="t"><b>{emptyLabel}</b><span>{emptyText}</span></span>
    </button>
  {/if}
  {#each packs as i (i.slug)}
    <button class="row fx tight" class:on={value === i.slug} role="radio" aria-checked={value === i.slug} onclick={() => pick(i.slug)}>
      <span class="cv">
        {#if i.cover}<img src={i.cover} alt="" width="48" height="48" loading="lazy" decoding="async" />{:else}<GenCover name={i.name} loader={i.loader} version={i.version} compact />{/if}
      </span>
      <span class="t"><b>{i.name}</b><span>{i.loader === 'Vanilla' ? 'Без модов' : i.loader} {i.version}</span></span>
      {#if value === i.slug}<Icon name="check" size={16} />{/if}
    </button>
  {:else}
    <p class="muted small">В библиотеке пока нет сборок с модами.</p>
  {/each}
</div>

<style>
  .pc {
    display: grid;
    gap: 4px;
  }
  .row {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 6px 8px;
    border-radius: var(--r1);
    text-align: left;
    border: 1px solid transparent;
    transition:
      background-color var(--t-el),
      border-color var(--t-el);
  }
  .row:hover {
    background: var(--fill);
  }
  .row.on {
    background: var(--fill-2);
    border-color: var(--ac-line);
    color: var(--ac);
  }
  .cv {
    flex: none;
    width: 40px;
    height: 40px;
    border-radius: 8px;
    overflow: hidden;
    display: grid;
    place-items: center;
    background: var(--bg-3);
    color: var(--ink-3);
  }
  .cv img {
    width: 100%;
    height: 100%;
    object-fit: cover;
  }
  .t {
    flex: 1;
    display: grid;
    min-width: 0;
  }
  .t b {
    font-size: 13px;
    color: var(--ink);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .t span {
    font-size: 11px;
    color: var(--ink-3);
  }
  .small {
    font-size: 12px;
    margin: 4px 8px;
  }
</style>
