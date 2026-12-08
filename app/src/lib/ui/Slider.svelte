<!-- Ползунок с числом, по которому можно щёлкнуть и ввести значение. Сам ползунок — общий components/Slider
     (мышь, колесо, клавиши, ARIA); здесь только подпись и ввод числа. Общий контрол Студии (lib/ui). -->
<script lang="ts">
  import Base from '../components/Slider.svelte';
  import { tick } from 'svelte';
  import { clampNum, fmtNum, parseNum } from './num';

  let {
    value,
    onchange,
    min,
    max,
    step = 1,
    label,
    unit,
    disabled = false,
  }: {
    value: number;
    onchange: (v: number) => void;
    min: number;
    max: number;
    step?: number;
    label?: string;
    unit?: string;
    disabled?: boolean;
  } = $props();

  let editing = $state(false);
  let text = $state('');
  let input = $state<HTMLInputElement | null>(null);
  const int = $derived(Number.isInteger(step));

  async function edit() {
    if (disabled) return;
    text = fmtNum(value);
    editing = true;
    await tick();
    input?.focus();
    input?.select();
  }
  function commit() {
    const v = parseNum(text);
    editing = false;
    const x = v === null ? null : clampNum(v, { min, max, int });
    if (x !== null && x !== value) onchange(x);
  }
</script>

<div class="usl" class:disabled>
  <div class="hd">
    <span class="lb">{label ?? ''}</span>
    {#if editing}
      <input
        bind:this={input}
        class="v mono"
        inputmode="decimal"
        aria-label={label ?? 'Число'}
        bind:value={text}
        onblur={commit}
        onkeydown={(e) => {
          if (e.key === 'Enter') commit();
          else if (e.key === 'Escape') (e.stopPropagation(), (editing = false));
        }}
      />
    {:else}
      <button type="button" class="v mono" title="Щёлкни, чтобы ввести число" {disabled} onclick={edit}>{fmtNum(value)}{unit ?? ''}</button>
    {/if}
  </div>
  <Base {value} {min} {max} {step} label={label ?? ''} format={(v) => fmtNum(v) + (unit ?? '')} {disabled} oninput={(v) => v !== value && onchange(v)} />
</div>

<style>
  .usl {
    display: grid;
    gap: 2px;
    min-width: 0;
  }
  /* свою подпись и число рисуем сами (с вводом) — у общего ползунка их прячем */
  .usl :global(.head) {
    display: none;
  }
  .hd {
    display: flex;
    align-items: center;
    gap: 8px;
    min-width: 0;
  }
  .lb {
    flex: 1;
    min-width: 0;
    font-size: 12px;
    color: var(--ink-2);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .v {
    flex: none;
    min-width: 44px;
    height: 24px;
    padding: 0 8px;
    border: 0;
    border-radius: 6px;
    background: var(--fill);
    box-shadow: inset 0 0 0 1px var(--line-2);
    color: var(--ink);
    font-size: 12px;
    text-align: center;
    cursor: text;
  }
  input.v {
    width: 72px;
    outline: none;
    background: var(--fill-2);
  }
  .v:focus-visible {
    outline: 2px solid var(--ac-line);
  }
  .disabled {
    opacity: 0.6;
  }
</style>
