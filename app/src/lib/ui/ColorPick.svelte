<!-- Цвет: образец + hex, по щелчку — палитра цветов темы и «свой» (системный выбор и ввод hex). Значение
     '#RRGGBB' или '#AARRGGBB' (как в темах FTB Quests): формат и прозрачность сохраняются; alpha — ползунок
     прозрачности. Раскрывается в потоке, а не всплывашкой — не уезжает за край узкой панели. Общий контрол (lib/ui). -->
<script lang="ts">
  import Icon from '$lib/icons/Icon.svelte';
  import { onMount } from 'svelte';
  import { joinColor, splitColor } from './color';

  let {
    value,
    onchange,
    palette,
    alpha = false,
    label,
    disabled = false,
  }: {
    value: string;
    onchange: (v: string) => void;
    /** свои цвета вместо цветов темы */
    palette?: string[];
    alpha?: boolean;
    label?: string;
    disabled?: boolean;
  } = $props();

  /** цвета темы Студии (токены), читаются из CSS — при смене темы меняются и тут */
  const TOKENS = ['--ac', '--brand', '--brand-2', '--brand-3', '--ok', '--warn', '--bad', '--ink', '--ink-3', '--bg-3', '--bg'];
  let themeColors = $state<string[]>([]);
  onMount(() => {
    const cs = getComputedStyle(document.body);
    themeColors = [...new Set(TOKENS.map((t) => cs.getPropertyValue(t).trim()).filter((c) => /^#[0-9a-f]{6}$/i.test(c)))].concat('#ffffff', '#000000').slice(0, 12);
  });
  const colors = $derived(palette ?? themeColors);
  const c = $derived(splitColor(value));
  let open = $state(false);
  let hex = $state('');
  $effect(() => {
    hex = c ? c.rgb : '';
  });

  const put = (rgb: string, a = c?.a ?? null) => {
    const v = joinColor(rgb, a, value);
    if (v && v !== value) onchange(v);
  };
</script>

<div class="cp" class:disabled>
  {#if label}<span class="lb">{label}</span>{/if}
  <button type="button" class="cur" aria-expanded={open} {disabled} onclick={() => (open = !open)}>
    <span class="sw" style:--c={c ? c.css : 'transparent'}></span>
    <span class="mono hx">{value || '—'}</span>
    <Icon name={open ? 'up' : 'down'} size={12} />
  </button>
  {#if open}
    <div class="pal">
      <div class="grid" role="listbox" aria-label={label ?? 'Цвет'}>
        {#each colors as col (col)}
          <button type="button" role="option" aria-selected={c?.rgb === col.toLowerCase()} class="dot" class:on={c?.rgb === col.toLowerCase()} style:--c={col} title={col} aria-label={col} onclick={() => put(col.toLowerCase())}></button>
        {/each}
        <label class="dot own" title="Свой цвет">
          <Icon name="plus" size={12} />
          <input type="color" value={c?.rgb ?? '#ffffff'} oninput={(e) => put(e.currentTarget.value)} />
        </label>
      </div>
      <div class="row">
        <input
          class="input mono hexin"
          aria-label="Цвет в hex"
          bind:value={hex}
          onchange={() => {
            const h = hex.trim().replace(/^#?/, '#').toLowerCase();
            if (/^#[0-9a-f]{6}$/.test(h)) put(h);
            else hex = c?.rgb ?? '';
          }}
        />
        {#if alpha}
          <input
            class="al"
            type="range"
            min="0"
            max="255"
            aria-label="Непрозрачность"
            value={c?.a ?? 255}
            oninput={(e) => c && put(c.rgb, Number(e.currentTarget.value))}
          />
          <span class="mono pc">{Math.round(((c?.a ?? 255) / 255) * 100)}%</span>
        {/if}
      </div>
    </div>
  {/if}
</div>

<style>
  .cp {
    display: grid;
    gap: 6px;
    min-width: 0;
  }
  .lb {
    font-size: 12px;
    color: var(--ink-2);
  }
  .cur {
    display: flex;
    align-items: center;
    gap: 8px;
    min-width: 0;
    height: 32px;
    padding: 0 10px 0 6px;
    border: 0;
    border-radius: 9px;
    background: var(--fill);
    box-shadow: inset 0 0 0 1px var(--line-2);
    color: var(--ink-2);
    cursor: pointer;
  }
  .cur:hover {
    background: var(--fill-2);
  }
  .sw {
    flex: none;
    width: 22px;
    height: 22px;
    border-radius: 6px;
    background:
      linear-gradient(var(--c), var(--c)),
      repeating-conic-gradient(#888 0 25%, #555 0 50%) 0 0 / 8px 8px;
    box-shadow: inset 0 0 0 1px rgba(255, 255, 255, 0.18);
  }
  .hx {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    text-align: left;
    font-size: 12px;
    color: var(--ink);
  }
  .pal {
    display: grid;
    gap: 8px;
    padding: 8px;
    border-radius: 10px;
    background: var(--fill);
  }
  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(26px, 1fr));
    gap: 6px;
  }
  .dot {
    position: relative;
    aspect-ratio: 1;
    min-width: 0;
    border: 0;
    border-radius: 7px;
    background: var(--c);
    box-shadow: inset 0 0 0 1px rgba(255, 255, 255, 0.18);
    cursor: pointer;
  }
  .dot.on {
    box-shadow:
      0 0 0 2px var(--bg-2),
      0 0 0 4px var(--ac);
  }
  .own {
    display: grid;
    place-items: center;
    background: var(--fill-2);
    color: var(--ink-2);
  }
  .own input {
    position: absolute;
    inset: 0;
    opacity: 0;
    cursor: pointer;
  }
  .row {
    display: flex;
    align-items: center;
    gap: 8px;
    min-width: 0;
  }
  .hexin {
    flex: 1 1 90px;
    min-width: 0;
    height: 28px;
    font-size: 12px;
  }
  .al {
    flex: 1 1 80px;
    min-width: 0;
    accent-color: var(--ac);
  }
  .pc {
    flex: none;
    width: 36px;
    font-size: 11.5px;
    color: var(--ink-3);
    text-align: right;
  }
  .disabled {
    opacity: 0.6;
  }
</style>
