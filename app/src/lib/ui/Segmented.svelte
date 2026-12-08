<!-- Короткий выбор кнопками вместо выпадашки: «Квесты / Оформление», форма квеста, «показывать». Выбранное — мягкий
     акцент темы и полоска снизу. На узкой ширине переносится (wrap). item — своё содержимое кнопки (например, фигура).
     ← → — выбор с клавиатуры. Общий контрол Студии (lib/ui). -->
<script lang="ts" generics="T">
  import Icon from '$lib/icons/Icon.svelte';
  import type { Snippet } from 'svelte';
  import type { SegOption } from './types';

  let {
    options,
    value,
    onchange,
    label,
    wrap = true,
    full = false,
    size = 'md',
    disabled = false,
    item,
  }: {
    options: SegOption<T>[];
    value: T;
    onchange: (v: T) => void;
    label?: string;
    wrap?: boolean;
    /** растянуть кнопки на всю ширину */
    full?: boolean;
    size?: 'sm' | 'md';
    disabled?: boolean;
    item?: Snippet<[SegOption<T>, boolean]>;
  } = $props();

  let els: HTMLButtonElement[] = $state([]);
  function key(e: KeyboardEvent, i: number) {
    const d = e.key === 'ArrowRight' || e.key === 'ArrowDown' ? 1 : e.key === 'ArrowLeft' || e.key === 'ArrowUp' ? -1 : 0;
    if (!d) return;
    e.preventDefault();
    for (let k = 1; k <= options.length; k++) {
      const j = (i + d * k + options.length) % options.length;
      if (!options[j].disabled) {
        onchange(options[j].value);
        els[j]?.focus();
        return;
      }
    }
  }
</script>

<div class="sgw">
  {#if label}<span class="lb">{label}</span>{/if}
  <div class="sg {size}" class:wrap class:full role="radiogroup" aria-label={label}>
    {#each options as o, i (i)}
      {@const on = o.value === value}
      <button
        bind:this={els[i]}
        type="button"
        role="radio"
        aria-checked={on}
        aria-label={o.label ? undefined : o.title}
        tabindex={on ? 0 : -1}
        class:on
        title={o.title ?? o.label}
        disabled={disabled || o.disabled}
        onclick={() => !on && onchange(o.value)}
        onkeydown={(e) => key(e, i)}
      >
        {#if item}{@render item(o, on)}{:else}
          {#if o.icon}<Icon name={o.icon} size={14} />{/if}
          {#if o.label}<span class="t">{o.label}</span>{/if}
          {#if o.count !== undefined && o.count !== ''}<span class="cnt">{o.count}</span>{/if}
        {/if}
      </button>
    {/each}
  </div>
</div>

<style>
  .sgw {
    display: grid;
    gap: 4px;
    min-width: 0;
  }
  .lb {
    font-size: 12px;
    color: var(--ink-2);
  }
  .sg {
    display: inline-flex;
    gap: 3px;
    padding: 3px;
    max-width: 100%;
    min-width: 0;
    border-radius: 11px;
    background: var(--fill);
    box-shadow: inset 0 0 0 1px var(--line-2);
  }
  .sg.wrap {
    flex-wrap: wrap;
  }
  .sg.full {
    display: flex;
  }
  .sg.full button {
    flex: 1 1 0;
  }
  button {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 6px;
    min-width: 28px;
    height: 28px;
    padding: 0 10px;
    border: 0;
    border-radius: 8px;
    background: none;
    color: var(--ink-2);
    font-weight: 650;
    font-size: 12.5px;
    cursor: pointer;
    transition:
      background 0.15s,
      color 0.15s;
  }
  .sm button {
    height: 24px;
    padding: 0 8px;
    font-size: 12px;
  }
  .t {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .cnt {
    flex: none;
    min-width: 18px;
    padding: 0 5px;
    border-radius: 999px;
    background: var(--fill-2);
    color: var(--ink-2);
    font-size: 11px;
    line-height: 16px;
    text-align: center;
  }
  .on .cnt {
    background: var(--ac-soft);
    color: var(--ink);
  }
  button:hover:not(.on):not(:disabled) {
    background: var(--fill);
    color: var(--ink);
  }
  button.on {
    background: var(--ac-soft);
    color: var(--ink);
    box-shadow: inset 0 -2px 0 var(--ac);
  }
  button:disabled {
    opacity: 0.4;
    cursor: default;
  }
  button:focus-visible {
    outline: 2px solid var(--ac-line);
    outline-offset: 1px;
  }
</style>
