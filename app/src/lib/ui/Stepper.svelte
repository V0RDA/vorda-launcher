<!-- Число: «− значение +». Протяжка по числу влево-вправо — шаг (Shift ×10, Alt ×0,1), щелчок — ввод с клавиатуры
     (Enter — принять, Esc — отмена), ↑↓ — шаг. base — исходное значение: подсветка правки и «как было».
     Ширина — по контейнеру, без горизонтального переполнения. Общий контрол Студии (lib/ui). -->
<script lang="ts">
  import Icon from '$lib/icons/Icon.svelte';
  import { tick } from 'svelte';
  import { clampNum, dragSteps, fmtNum, parseNum, pctNum, stepMul } from './num';

  let {
    value,
    onchange,
    step = 1,
    min,
    max,
    int = false,
    base,
    quick = false,
    label,
    unit,
    hint,
    size = 'md',
    disabled = false,
  }: {
    value: number;
    onchange: (v: number) => void;
    step?: number;
    min?: number;
    max?: number;
    int?: boolean;
    /** исходное значение: правка подсвечивается, есть «как было» */
    base?: number;
    /** кнопки −10% / +10% */
    quick?: boolean;
    label?: string;
    unit?: string;
    hint?: string;
    size?: 'sm' | 'md';
    disabled?: boolean;
  } = $props();

  let editing = $state(false);
  let text = $state('');
  let input = $state<HTMLInputElement | null>(null);
  let drag: { x: number; v: number; moved: boolean } | null = null;
  const changed = $derived(base !== undefined && value !== base);

  function set(v: number) {
    const x = clampNum(v, { min, max, step, int });
    if (x !== null && x !== value) onchange(x);
  }
  const bump = (dir: number, e?: MouseEvent | KeyboardEvent) => set(value + dir * step * stepMul(e));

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
    if (v !== null) set(v);
  }

  function down(e: PointerEvent) {
    if (disabled || e.button !== 0) return;
    drag = { x: e.clientX, v: value, moved: false };
    try {
      (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
    } catch {
      /* указатель уже отпущен */
    }
  }
  function move(e: PointerEvent) {
    if (!drag) return;
    const dx = e.clientX - drag.x;
    if (!drag.moved && Math.abs(dx) < 4) return;
    drag.moved = true;
    set(drag.v + dragSteps(dx) * step * stepMul(e));
  }
  function up() {
    const d = drag;
    drag = null;
    if (d && !d.moved) void edit();
  }
  function key(e: KeyboardEvent) {
    if (e.key === 'ArrowUp' || e.key === 'ArrowRight') (e.preventDefault(), bump(1, e));
    else if (e.key === 'ArrowDown' || e.key === 'ArrowLeft') (e.preventDefault(), bump(-1, e));
    else if (e.key === 'Enter' || e.key === 'F2') (e.preventDefault(), void edit());
  }
</script>

<div class="st {size}" class:changed class:disabled>
  {#if label}
    <span class="lb">{label}{#if hint}<small>{hint}</small>{/if}</span>
  {/if}
  <div class="box">
    <button class="b" type="button" aria-label="Меньше" tabindex="-1" disabled={disabled || (min !== undefined && value <= min)} onclick={(e) => bump(-1, e)}><Icon name="minus" size={12} /></button>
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
      <button
        class="v mono"
        type="button"
        role="spinbutton"
        aria-label={label ?? 'Число'}
        aria-valuenow={value}
        aria-valuemin={min}
        aria-valuemax={max}
        title="Тяни влево-вправо или щёлкни и введи число"
        {disabled}
        onpointerdown={down}
        onpointermove={move}
        onpointerup={up}
        onpointercancel={() => (drag = null)}
        onkeydown={key}
      >
        <span class="n">{fmtNum(value)}</span>{#if unit}<span class="u">{unit}</span>{/if}
      </button>
    {/if}
    <button class="b" type="button" aria-label="Больше" tabindex="-1" disabled={disabled || (max !== undefined && value >= max)} onclick={(e) => bump(1, e)}><Icon name="plus" size={12} /></button>
  </div>
  {#if quick || changed}
    <div class="q">
      {#if quick}
        <button type="button" {disabled} onclick={() => set(pctNum(value, -1, { step, int }))}>−10%</button>
        <button type="button" {disabled} onclick={() => set(pctNum(value, 1, { step, int }))}>+10%</button>
      {/if}
      {#if changed}
        <button type="button" class="back" {disabled} title="Было: {fmtNum(base!)}" onclick={() => set(base!)}><Icon name="undo" size={11} />как было</button>
      {/if}
    </div>
  {/if}
</div>

<style>
  .st {
    display: grid;
    gap: 4px;
    min-width: 0;
  }
  .lb {
    display: flex;
    align-items: baseline;
    gap: 6px;
    min-width: 0;
    font-size: 12px;
    color: var(--ink-2);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .lb small {
    color: var(--ink-4);
    font-size: 11px;
  }
  .box {
    display: flex;
    align-items: stretch;
    min-width: 0;
    height: 32px;
    border-radius: 9px;
    background: var(--fill);
    box-shadow: inset 0 0 0 1px var(--line-2);
  }
  .sm .box {
    height: 28px;
  }
  .changed .box {
    box-shadow: inset 0 0 0 1px var(--ac-line);
  }
  .b {
    flex: none;
    width: 28px;
    display: grid;
    place-items: center;
    border: 0;
    background: none;
    color: var(--ink-2);
    cursor: pointer;
    border-radius: 9px;
  }
  .b:hover:not(:disabled) {
    background: var(--fill);
    color: var(--ink);
  }
  .b:disabled {
    opacity: 0.35;
    cursor: default;
  }
  .v {
    flex: 1;
    min-width: 0;
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 3px;
    padding: 0 4px;
    border: 0;
    background: none;
    color: var(--ink);
    font-size: 13px;
    text-align: center;
    cursor: ew-resize;
    touch-action: none;
    user-select: none;
  }
  .sm .v {
    font-size: 12px;
  }
  input.v {
    cursor: text;
    user-select: text;
    outline: none;
    background: var(--fill-2);
  }
  .v:focus-visible {
    outline: 2px solid var(--ac-line);
    outline-offset: -2px;
    border-radius: 6px;
  }
  .n {
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .u {
    color: var(--ink-3);
    font-size: 0.9em;
  }
  .q {
    display: flex;
    flex-wrap: wrap;
    gap: 4px;
  }
  .q button {
    display: inline-flex;
    align-items: center;
    gap: 3px;
    height: 22px;
    padding: 0 8px;
    border: 0;
    border-radius: 6px;
    background: var(--fill);
    color: var(--ink-2);
    font-size: 11.5px;
    cursor: pointer;
  }
  .q button:hover {
    background: var(--fill-2);
    color: var(--ink);
  }
  .q .back {
    color: var(--ac);
  }
  .disabled {
    opacity: 0.6;
  }
</style>
