<script lang="ts">
  // Ползунок «Списать бонусных» (владелец 4.12): от 0 до min(бонусных на балансе, ⌊цена × 50 %⌋) и поле для своего
  // числа с проверкой границ; ниже — итог: обычных, бонусных и сколько останется. Расчёт — split.ts, проверка — на сайте.
  // value = null — «максимум» (по умолчанию, как раньше): идёт за потолком, пока баланс догружается.
  import type { Split } from './split';
  import { clampBonus } from './split';
  import { plural } from '../logic/text';

  let { split, value = $bindable(null), share = 50, disabled = false }: { split: Split; value?: number | null; share?: number; disabled?: boolean } = $props();

  const word = (n: number) => plural(n, ['ворд', 'ворда', 'вордов']);
  const pct = $derived(split.max > 0 ? (split.bonus / split.max) * 100 : 0);
  // Поле ввода: то, что набрал игрок, пока он набирает; после ухода фокуса — исправленное число
  let typed = $state<string | null>(null);
  let over = $state<string | null>(null);
  let overTimer: ReturnType<typeof setTimeout> | undefined;
  $effect(() => () => clearTimeout(overTimer));

  function take(n: number) {
    value = n >= split.max ? null : n;
  }
  function onRange(e: Event) {
    take(clampBonus((e.currentTarget as HTMLInputElement).value, split.max));
    typed = null;
  }
  function onType(e: Event) {
    const raw = (e.currentTarget as HTMLInputElement).value;
    typed = raw;
    const n = Number(raw.trim().replace(',', '.'));
    clearTimeout(overTimer);
    over = null;
    if (raw.trim() === '') return;
    if (!Number.isFinite(n)) over = 'Только целое число';
    else if (n < 0) over = 'Не меньше 0';
    else if (n > split.max) over = `Не больше ${split.max}`;
    else if (!Number.isInteger(n)) over = 'Только целые ворды';
    if (over) overTimer = setTimeout(() => (over = null), 2600);
    take(clampBonus(raw, split.max, split.bonus));
  }
  function onBlur() {
    typed = null;
  }
  function onKey(e: KeyboardEvent) {
    if (e.key === 'Enter') (e.currentTarget as HTMLInputElement).blur();
  }
</script>

<div class="bs" class:off={split.max === 0}>
  {#if split.max > 0}
    <div class="hd">
      <label for="bs-num">Списать бонусных</label>
      <span class="field" class:bad={!!over}>
        <input
          id="bs-num"
          class="mono"
          inputmode="numeric"
          autocomplete="off"
          value={typed ?? String(split.bonus)}
          oninput={onType}
          onblur={onBlur}
          onkeydown={onKey}
          {disabled}
          aria-describedby="bs-hint"
        />
        <small class="muted">из {split.max}</small>
      </span>
    </div>
    <input
      class="rng"
      type="range"
      min="0"
      max={split.max}
      step="1"
      value={split.bonus}
      oninput={onRange}
      style:--p="{pct}%"
      aria-label="Сколько бонусных вордов списать"
      aria-valuetext="{split.bonus} {word(split.bonus)}"
      {disabled}
    />
    <div class="ends" id="bs-hint">
      <button type="button" class="chip" class:on={split.bonus === 0} onclick={() => ((value = 0), (typed = null))} {disabled}>0</button>
      {#if over}<span class="warn" role="status">{over} — поставили {split.bonus}</span>{:else}<span class="muted">бонусными — до {share}% цены</span>{/if}
      <button type="button" class="chip" class:on={split.bonus === split.max} onclick={() => ((value = null), (typed = null))} {disabled}>максимум {split.max}</button>
    </div>
  {/if}

  <div class="sum" aria-live="polite">
    <div class="part own"><i></i><span>Обычных</span><b class="mono">{split.paid}</b></div>
    <div class="part bon"><i></i><span>Бонусных</span><b class="mono">{split.bonus}</b></div>
  </div>
  {#if split.max === 0}
    <p class="muted small">{share <= 0 ? 'Здесь платят только обычными вордами — бонусные не тратятся.' : split.leftBonus <= 0 ? 'Бонусных вордов на балансе нет — оплата обычными.' : 'Оплата обычными вордами.'}</p>
  {/if}
  <p class="after muted small">
    {#if split.short}
      Ничего не спишется, пока не хватает обычных.
    {:else}
      Останется: обычных <b class="mono">{split.leftPaid}</b>, бонусных <b class="mono">{split.leftBonus}</b>
    {/if}
  </p>
</div>

<style>
  .bs {
    --own: #5be3b5;
    --bon: #ffd36b;
    display: grid;
    gap: 10px;
    padding: 14px;
    border-radius: var(--r2);
    background: var(--fill);
    border: 1px solid var(--line);
  }
  .hd {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
  }
  .hd label {
    font-weight: 600;
  }
  .field {
    display: inline-flex;
    align-items: baseline;
    gap: 6px;
    padding: 4px 10px;
    border-radius: var(--r1);
    background: var(--fill-2);
    border: 1px solid var(--line-2);
    transition: border-color var(--t-micro) var(--ease);
  }
  .field:focus-within {
    border-color: var(--bon);
  }
  .field.bad {
    border-color: var(--warn);
  }
  .field input {
    width: 5ch;
    border: 0;
    outline: 0;
    background: none;
    color: var(--bon);
    font-size: 17px;
    font-weight: 700;
    text-align: right;
  }
  .rng {
    appearance: none;
    width: 100%;
    height: 22px;
    margin: 0;
    background: none;
    cursor: pointer;
  }
  .rng:disabled {
    cursor: default;
    opacity: 0.6;
  }
  .rng::-webkit-slider-runnable-track {
    height: 8px;
    border-radius: 99px;
    background: linear-gradient(90deg, var(--bon) 0 var(--p), color-mix(in srgb, var(--own) 55%, transparent) var(--p) 100%);
  }
  .rng::-moz-range-track {
    height: 8px;
    border-radius: 99px;
    background: linear-gradient(90deg, var(--bon) 0 var(--p), color-mix(in srgb, var(--own) 55%, transparent) var(--p) 100%);
  }
  .rng::-webkit-slider-thumb {
    appearance: none;
    width: 20px;
    height: 20px;
    margin-top: -6px;
    border-radius: 50%;
    background: #fff;
    border: 3px solid var(--bon);
    box-shadow: 0 2px 10px rgba(0, 0, 0, 0.45);
    transition: transform var(--t-micro) var(--ease);
  }
  .rng::-moz-range-thumb {
    width: 14px;
    height: 14px;
    border-radius: 50%;
    background: #fff;
    border: 3px solid var(--bon);
  }
  .rng:hover::-webkit-slider-thumb,
  .rng:focus-visible::-webkit-slider-thumb {
    transform: scale(1.12);
  }
  .rng:focus-visible {
    outline: none;
  }
  .rng:focus-visible::-webkit-slider-runnable-track {
    box-shadow: 0 0 0 2px color-mix(in srgb, var(--bon) 40%, transparent);
  }
  .ends {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    font-size: 12px;
  }
  .ends .warn {
    color: var(--warn);
  }
  .chip {
    padding: 2px 10px;
    border-radius: 99px;
    border: 1px solid var(--line-2);
    background: none;
    color: var(--ink-2);
    font: inherit;
    cursor: pointer;
    transition:
      background var(--t-micro) var(--ease),
      color var(--t-micro) var(--ease);
  }
  .chip:hover:not(:disabled) {
    background: var(--fill-2);
    color: var(--ink);
  }
  .chip.on {
    border-color: color-mix(in srgb, var(--bon) 55%, transparent);
    color: var(--bon);
  }
  .sum {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 8px;
  }
  .part {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 8px 10px;
    border-radius: var(--r1);
    background: var(--fill-2);
  }
  .part i {
    width: 8px;
    height: 8px;
    border-radius: 50%;
    flex: none;
  }
  .part.own i {
    background: var(--own);
  }
  .part.bon i {
    background: var(--bon);
  }
  .part span {
    flex: 1;
    color: var(--ink-2);
  }
  .part b {
    font-size: 16px;
  }
  .after b {
    color: var(--ink);
  }
  p {
    margin: 0;
  }
</style>
