<script lang="ts">
  // Единый ползунок (ТЗ §4.8): мышь, колесо, клавиши, ARIA. onchange — значение принято.
  import { fraction, keyValue, pointerValue, wheelValue, type Range } from '../logic/slider';
  import { sfx } from '../sound/audio';

  let {
    value = $bindable(),
    min,
    max,
    step = 1,
    label,
    format = (v: number) => String(v),
    dangerFrom = null,
    marks = [],
    disabled = false,
    oninput,
    onchange,
  }: {
    value: number;
    min: number;
    max: number;
    step?: number;
    label: string;
    format?: (v: number) => string;
    dangerFrom?: number | null;
    marks?: { value: number; label: string }[];
    disabled?: boolean;
    oninput?: (v: number) => void;
    onchange?: (v: number) => void;
  } = $props();

  const range = $derived<Range>({ min, max, step });
  const frac = $derived(fraction(value, range));
  const dangerFrac = $derived(dangerFrom === null ? null : fraction(dangerFrom, range));
  const danger = $derived(dangerFrom !== null && value > dangerFrom);

  let track: HTMLDivElement;
  let dragging = $state(false);
  let commitTimer: ReturnType<typeof setTimeout> | null = null;

  function set(v: number, commit: 'now' | 'soon' | 'no') {
    if (v === value) return;
    value = v;
    oninput?.(v);
    sfx('move');
    if (commit === 'now') onchange?.(v);
    else if (commit === 'soon') {
      if (commitTimer) clearTimeout(commitTimer);
      commitTimer = setTimeout(() => onchange?.(value), 250);
    }
  }

  function fromPointer(e: PointerEvent) {
    const r = track.getBoundingClientRect();
    set(pointerValue(e.clientX, r.left, r.width, range), 'no');
  }
  function down(e: PointerEvent) {
    if (disabled || e.button !== 0) return;
    dragging = true;
    (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
    (e.currentTarget as HTMLElement).querySelector<HTMLElement>('[role=slider]')?.focus();
    fromPointer(e);
  }
  function move(e: PointerEvent) {
    if (dragging) fromPointer(e);
  }
  function up() {
    if (!dragging) return;
    dragging = false;
    onchange?.(value);
  }
  function key(e: KeyboardEvent) {
    if (disabled) return;
    const v = keyValue(e.key, value, range);
    if (v === null) return;
    e.preventDefault();
    e.stopPropagation();
    set(v, 'soon');
  }

  // Колесо: только над самим ползунком, чтобы не мешать прокрутке страницы
  function wheel(node: HTMLElement) {
    const h = (e: WheelEvent) => {
      if (disabled) return;
      e.preventDefault();
      set(wheelValue(e.deltaY || -e.deltaX, value, range), 'soon');
    };
    node.addEventListener('wheel', h, { passive: false });
    return { destroy: () => node.removeEventListener('wheel', h) };
  }
</script>

<div class="sl" class:disabled class:danger class:dragging>
  <div class="head">
    <span class="name">{label}</span>
    <span class="val mono" aria-hidden="true">{format(value)}</span>
  </div>
  <div class="hit" role="presentation" use:wheel onpointerdown={down} onpointermove={move} onpointerup={up} onpointercancel={up} bind:this={track}>
    <div class="track">
      {#if dangerFrac !== null}
        <div class="zone" style:left="{dangerFrac * 100}%"></div>
      {/if}
      <div class="fill" style:transform="scaleX({frac})"></div>
    </div>
    <div class="rail" style:transform="translateX({frac * 100}%)">
    <div
      class="thumb fx tight"
      role="slider"
      tabindex={disabled ? -1 : 0}
      aria-label={label}
      aria-valuemin={min}
      aria-valuemax={max}
      aria-valuenow={value}
      aria-valuetext={format(value)}
      aria-disabled={disabled}
      onkeydown={key}
    ></div>
    </div>
  </div>
  {#if marks.length}
    <div class="marks">
      {#each marks as m (m.value)}
        <button class="mark mono" class:on={m.value === value} style:left="{fraction(m.value, range) * 100}%" onclick={() => set(m.value, 'now')} {disabled} tabindex="-1">{m.label}</button>
      {/each}
    </div>
  {/if}
</div>

<style>
  .sl {
    --c: var(--ac);
    display: grid;
    gap: 8px;
    min-width: 0;
  }
  .sl.danger {
    --c: var(--bad);
  }
  .head {
    display: flex;
    justify-content: space-between;
    align-items: baseline;
    gap: 12px;
  }
  .name {
    font-weight: 700;
  }
  .val {
    font-size: 13px;
    font-weight: 700;
    color: var(--c);
    transition: color var(--t-el);
  }
  .hit {
    position: relative;
    height: 28px;
    cursor: pointer;
    touch-action: none;
    /* .rail шириной во весь ползунок сдвигается transform'ом — без обрезки он вылезал вправо и давал
       горизонтальную прокрутку странице (L21, «Звук» на 100 %). clip не делает контейнер прокрутки,
       а поля хватает на ручку с кольцом и тенью. */
    overflow: clip;
    overflow-clip-margin: 14px;
  }
  .disabled .hit {
    cursor: default;
    opacity: 0.45;
  }
  .track {
    position: absolute;
    left: 0;
    right: 0;
    top: 12px;
    height: 4px;
    border-radius: 2px;
    background: rgba(255, 255, 255, 0.12);
    overflow: hidden;
  }
  .zone {
    position: absolute;
    top: 0;
    bottom: 0;
    right: 0;
    background: repeating-linear-gradient(90deg, rgba(255, 107, 107, 0.45) 0 6px, transparent 6px 9px);
  }
  .fill {
    position: absolute;
    inset: 0;
    background: var(--c);
    transform-origin: left;
    transition: transform var(--t-micro) var(--ease);
  }
  .dragging .fill,
  .dragging .thumb {
    transition: none;
  }
  .rail {
    position: absolute;
    inset: 0;
    pointer-events: none;
    transition: transform var(--t-micro) var(--ease);
  }
  .dragging .rail {
    transition: none;
  }
  .thumb {
    pointer-events: auto;
    position: absolute;
    left: 0;
    top: 6px;
    width: 16px;
    height: 16px;
    margin-left: -8px;
    border-radius: 50%;
    background: #fff;
    box-shadow:
      0 0 0 4px color-mix(in srgb, var(--c) 30%, transparent),
      0 2px 8px rgba(0, 0, 0, 0.5);
    transition: transform var(--t-micro) var(--ease);
  }
  .hit:hover .thumb,
  .dragging .thumb {
    transform: scale(1.15);
  }
  .marks {
    position: relative;
    height: 18px;
  }
  .mark {
    position: absolute;
    transform: translateX(-50%);
    font-size: 11px;
    color: var(--ink-3);
    padding: 0 4px;
    border-radius: 4px;
  }
  .mark:hover {
    color: #fff;
  }
  .mark.on {
    color: var(--c);
    font-weight: 700;
  }
</style>
