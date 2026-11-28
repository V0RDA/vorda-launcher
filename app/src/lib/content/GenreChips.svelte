<script lang="ts">
  // Жанры ресурспаков, шейдеров и карт — чипы с иконками (23.11). «Все» снимает выбор; повторный клик по жанру — тоже.
  // recommended — жанры, которые подходят выбранной сборке (у карт): помечены и стоят первыми.
  import Icon from '../icons/Icon.svelte';
  import type { ContentGenre } from './logic';
  import { sfx } from '../sound/audio';

  let {
    genres,
    value = $bindable(null),
    recommended = [],
    label = 'Жанры',
    column = false,
  }: { genres: ContentGenre[]; value?: string | null; recommended?: string[]; label?: string; column?: boolean } = $props();

  const ordered = $derived([...genres].sort((a, b) => Number(recommended.includes(b.id)) - Number(recommended.includes(a.id))));
  function pick(id: string | null) {
    value = value === id ? null : id;
    sfx(value ? 'on' : 'off');
  }
</script>

<div class="gc" class:column role="radiogroup" aria-label={label}>
  <button class="g fx tight" class:on={!value} role="radio" aria-checked={!value} onclick={() => pick(null)}>
    <span class="gi"><Icon name="layers" size={15} /></span>Все
  </button>
  {#each ordered as g (g.id)}
    {@const rec = recommended.includes(g.id)}
    <button class="g fx tight" class:on={value === g.id} class:rec role="radio" aria-checked={value === g.id} title={rec ? 'Подходит к выбранной сборке' : undefined} onclick={() => pick(g.id)}>
      <span class="gi"><Icon name={g.icon} size={15} /></span>
      <span class="gl">{g.label}</span>
      {#if rec}<span class="star" aria-label="подходит к сборке"><Icon name="star" size={11} /></span>{/if}
    </button>
  {/each}
</div>

<style>
  .gc {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
  .gc.column {
    display: grid;
    grid-template-columns: 1fr;
    gap: 4px;
  }
  .g {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    min-height: 34px;
    padding: 3px 12px 3px 4px;
    border-radius: 999px;
    border: 1px solid var(--line);
    background: rgba(255, 255, 255, 0.03);
    color: var(--ink-2);
    font-size: 13px;
    font-weight: 650;
    white-space: nowrap;
    transition:
      background-color var(--t-el),
      border-color var(--t-el),
      color var(--t-el);
  }
  .column .g {
    border-radius: var(--r1);
    border-color: transparent;
    background: none;
    width: 100%;
  }
  .g:hover {
    background: var(--fill);
    color: var(--ink);
  }
  .g.on {
    background: var(--ac-soft);
    border-color: var(--ac-line);
    color: #fff;
  }
  .gi {
    display: grid;
    place-items: center;
    flex: none;
    width: 26px;
    height: 26px;
    border-radius: 999px;
    background: var(--fill);
    color: var(--ink-3);
    transition:
      background-color var(--t-el),
      color var(--t-el);
  }
  .column .gi {
    border-radius: 7px;
  }
  .g.on .gi {
    background: var(--ac);
    color: var(--ac-ink);
  }
  .gl {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .star {
    display: grid;
    margin-left: auto;
    color: var(--warn);
  }
  .g.fx:focus-visible {
    outline-offset: -2px;
  }
</style>
