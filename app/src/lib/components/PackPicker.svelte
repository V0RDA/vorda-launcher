<script lang="ts">
  // Выбор сборки карточками вместо системного списка: кнопка показывает выбранную (обложка, имя, версия),
  // по нажатию — панель с карточками всех сборок и вариантом «без сборки». Закрывается кликом мимо, Esc, сменой раздела.
  import Icon from '../icons/Icon.svelte';
  import GenCover from './GenCover.svelte';
  import { layer } from '../actions/layer';

  export interface PickItem {
    slug: string;
    name: string;
    cover: string | null;
    loader: string;
    version: string;
  }

  let {
    value = $bindable(null),
    items,
    none = 'Без сборки',
    noneHint = 'Вопрос не про конкретную сборку',
    label = 'Сборка',
    compact = false,
  }: { value?: string | null; items: PickItem[]; none?: string; noneHint?: string; label?: string; compact?: boolean } = $props();

  let open = $state(false);
  let btn = $state<HTMLButtonElement>();
  const cur = $derived(items.find((i) => i.slug === value) ?? null);

  function pick(slug: string | null) {
    value = slug;
    open = false;
    btn?.focus({ preventScroll: true });
  }
</script>

<div class="pp" class:compact>
  <button bind:this={btn} type="button" class="cur fx tight" aria-haspopup="listbox" aria-expanded={open} aria-label="{label}: {cur?.name ?? none}" onclick={() => (open = !open)}>
    <span class="th">{#if cur?.cover}<img src={cur.cover} alt="" />{:else if cur}<GenCover name={cur.name} loader={cur.loader} compact />{:else}<Icon name="globe" size={16} />{/if}</span>
    <span class="nm"><b>{cur?.name ?? none}</b>{#if cur && !compact}<small class="mono">{cur.loader} {cur.version}</small>{/if}</span>
    <span class="chev" class:up={open}><Icon name="next" size={14} /></span>
  </button>

  {#if open}
    <div class="pop glass" role="listbox" aria-label={label} use:layer={{ close: () => (open = false), opener: btn }}>
      <button type="button" class="it none" role="option" aria-selected={value === null} class:on={value === null} onclick={() => pick(null)}>
        <span class="ic"><Icon name="globe" size={18} /></span>
        <span class="nm"><b>{none}</b><small>{noneHint}</small></span>
      </button>
      <div class="grid">
        {#each items as i (i.slug)}
          <button type="button" class="card fx" role="option" aria-selected={value === i.slug} class:on={value === i.slug} onclick={() => pick(i.slug)}>
            <span class="cv">{#if i.cover}<img src={i.cover} alt="" loading="lazy" />{:else}<GenCover name={i.name} loader={i.loader} compact />{/if}</span>
            <b>{i.name}</b>
            <small class="mono">{i.loader} {i.version}</small>
            {#if value === i.slug}<span class="ok"><Icon name="check" size={12} /></span>{/if}
          </button>
        {/each}
      </div>
    </div>
  {/if}
</div>

<style>
  .pp {
    position: relative;
    flex: 1;
    min-width: 0;
  }
  .cur {
    width: 100%;
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 4px 10px 4px 4px;
    border-radius: 10px;
    text-align: left;
    transition: background 120ms var(--ease);
  }
  .cur:hover,
  .cur[aria-expanded='true'] {
    background: rgba(255, 255, 255, 0.05);
  }
  .th {
    display: grid;
    place-items: center;
    flex: none;
    width: 44px;
    height: 28px;
    border-radius: 7px;
    overflow: hidden;
    background: rgba(255, 255, 255, 0.06);
    color: var(--ink-3);
  }
  .th img,
  .th > :global(:not(svg)) {
    width: 100%;
    height: 100%;
    object-fit: cover;
  }
  .nm {
    flex: 1;
    min-width: 0;
    display: grid;
    line-height: 1.15;
  }
  .nm b {
    font-size: 13px;
    color: #fff;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .nm small {
    font-size: 11px;
    color: var(--ink-3);
  }
  .chev {
    display: grid;
    color: var(--ink-3);
    transform: rotate(90deg);
    transition: transform 180ms var(--ease);
  }
  .chev.up {
    transform: rotate(-90deg);
  }
  .pop {
    position: absolute;
    z-index: 30;
    left: -8px;
    right: -8px;
    top: calc(100% + 8px);
    display: grid;
    gap: 8px;
    max-height: 340px;
    overflow: auto;
    padding: 8px;
    border-radius: 16px;
    background: rgba(16, 17, 23, 0.97);
    border: 1px solid rgba(255, 255, 255, 0.09);
    box-shadow: 0 20px 50px rgba(0, 0, 0, 0.55);
    animation: pop-in 180ms var(--ease) both;
  }
  @keyframes pop-in {
    from {
      opacity: 0;
      transform: translateY(-6px);
    }
  }
  .it {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 8px 10px;
    border-radius: 12px;
    text-align: left;
    border: 1px solid transparent;
  }
  .it:hover {
    background: rgba(255, 255, 255, 0.05);
  }
  .ic {
    display: grid;
    place-items: center;
    width: 34px;
    height: 34px;
    border-radius: 10px;
    background: rgba(255, 255, 255, 0.06);
    color: var(--ink-2);
  }
  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(124px, 1fr));
    gap: 8px;
  }
  .card {
    position: relative;
    display: grid;
    gap: 3px;
    padding: 6px 6px 8px;
    border-radius: 12px;
    text-align: left;
    background: rgba(255, 255, 255, 0.03);
    border: 1px solid rgba(255, 255, 255, 0.06);
    transition:
      transform 120ms var(--ease),
      border-color 120ms var(--ease);
  }
  .card:hover {
    transform: translateY(-2px);
    border-color: rgba(255, 255, 255, 0.14);
  }
  .card b {
    font-size: 12.5px;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .card small {
    font-size: 10.5px;
    color: var(--ink-3);
  }
  .cv {
    display: block;
    aspect-ratio: 16 / 9;
    border-radius: 8px;
    overflow: hidden;
    margin-bottom: 3px;
  }
  .cv img,
  .cv > :global(*) {
    width: 100%;
    height: 100%;
    object-fit: cover;
  }
  .on {
    border-color: var(--ac) !important;
    background: var(--ac-soft);
  }
  .ok {
    position: absolute;
    top: 10px;
    right: 10px;
    display: grid;
    place-items: center;
    width: 20px;
    height: 20px;
    border-radius: 50%;
    background: var(--ac);
    color: #1a0f06;
  }
</style>
