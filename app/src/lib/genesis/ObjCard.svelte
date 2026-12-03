<script lang="ts">
  // Карточка объекта в превью: иконка 16×16 крупно (или мини-модель существа), чип тира, имя, особенность,
  // полосы чисел с отметкой ванильного соседа (style.md §6).
  import Pixel from './Pixel.svelte';
  import Creature3D from './Creature3D.svelte';
  import { TIER_RAMPS, TIER_NAMES } from './art.mjs';
  import { num, type Obj } from './describe';

  let { o, i = 0, onopen, active = false, changed = false }: { o: Obj; i?: number; onopen?: (o: Obj) => void; active?: boolean; changed?: boolean } = $props();
  const accent = $derived(o.tier !== undefined ? TIER_RAMPS[o.tier][4] : o.rarity === 'epic' ? '#b79cff' : o.rarity === 'rare' ? '#9cd3ff' : '#f2a36c');
  const model = $derived(o.creature ?? o.npc);
</script>

<button class="oc" class:active class:changed class:big={!!model} style:--acc={accent} style:--d="{Math.min(i, 14) * 45}ms" onclick={() => onopen?.(o)} type="button">
  <span class="art">
    {#if model?.geometry && model.animations}
      <Creature3D geometry={model.geometry} animations={model.animations} size={112} shadow={false} spin={false} yaw={-35} />
    {:else if o.block}
      <Pixel block={o.block} size={56} />
    {:else}
      <Pixel tex={o.tex} kind={o.kind} tier={o.tier ?? 2} size={56} />
    {/if}
  </span>
  <span class="tx">
    <span class="top">
      {#if o.tier !== undefined}<span class="tier mono" title={TIER_NAMES[o.tier]}>T{o.tier}</span>{/if}
      <b>{o.name}</b>
    </span>
    <span class="sub">{o.sub}</span>
    {#if o.stats}
      {#each o.stats as s (s.label)}
        <span class="st">
          <span class="sl">{s.label}<em class="mono">{num(s.value)}</em></span>
          <span class="bar">
            <span class="fill" style:width="{Math.min(100, (s.value / s.max) * 100)}%"></span>
            {#if s.ref}<span class="ref" style:left="{Math.min(100, (s.ref / s.max) * 100)}%" title="{s.refLabel}: {num(s.ref)}"></span>{/if}
          </span>
        </span>
      {/each}
    {/if}
    {#if o.chips?.length}
      <span class="chips">{#each o.chips as c (c)}<span class="ch">{c}</span>{/each}</span>
    {/if}
  </span>
  {#if changed}<span class="chg">изменено</span>{/if}
</button>

<style>
  .oc.changed { border-color: color-mix(in srgb, var(--acc, #f2a36c) 70%, transparent); box-shadow: 0 0 0 2px color-mix(in srgb, var(--acc, #f2a36c) 35%, transparent), 0 14px 34px -16px var(--acc, #f2a36c); animation: chgPulse 1.6s ease-out 2; }
  .chg { position: absolute; top: 8px; right: 8px; z-index: 2; padding: 3px 7px; border-radius: 99px; font: 700 10px/1 var(--font, sans-serif); color: #1a0f05; background: #ffc27a; }
  @keyframes chgPulse { 0% { box-shadow: 0 0 0 0 color-mix(in srgb, var(--acc, #f2a36c) 60%, transparent); } 100% { box-shadow: 0 0 0 14px transparent; } }
  @media (prefers-reduced-motion: reduce) { .oc.changed { animation: none; } }
  .oc {
    position: relative;
    display: flex;
    gap: 14px;
    align-items: flex-start;
    padding: 14px;
    text-align: left;
    border-radius: var(--r3);
    background:
      radial-gradient(120% 90% at 0% 0%, color-mix(in srgb, var(--acc) 12%, transparent), transparent 60%),
      linear-gradient(180deg, rgba(255, 255, 255, 0.06), rgba(255, 255, 255, 0.02));
    border: 1px solid var(--line);
    box-shadow: inset 0 1px 0 rgba(255, 255, 255, 0.06);
    animation: cardIn 0.55s var(--d) var(--ease-in) both;
    transition:
      transform var(--t-el) var(--ease),
      border-color var(--t-el),
      box-shadow var(--t-el);
  }
  .oc:hover,
  .oc.active {
    transform: translateY(-3px);
    border-color: color-mix(in srgb, var(--acc) 50%, transparent);
    box-shadow: 0 14px 36px -18px color-mix(in srgb, var(--acc) 70%, transparent), inset 0 1px 0 rgba(255, 255, 255, 0.1);
  }
  .art {
    display: grid;
    place-items: center;
    width: 76px;
    height: 76px;
    flex: none;
    border-radius: var(--r2);
    background: radial-gradient(closest-side, color-mix(in srgb, var(--acc) 18%, transparent), rgba(0, 0, 0, 0.35));
    box-shadow: inset 0 0 0 1px rgba(255, 255, 255, 0.05);
    overflow: hidden;
  }
  .big .art {
    width: 112px;
    height: 112px;
  }
  .oc:hover .art :global(canvas) {
    animation: bob 1.2s ease-in-out infinite;
  }
  .tx {
    display: grid;
    gap: 5px;
    min-width: 0;
    flex: 1;
  }
  .top {
    display: flex;
    align-items: center;
    gap: 7px;
  }
  .top b {
    font-size: 14px;
    font-weight: 700;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .tier {
    padding: 1px 6px;
    border-radius: 6px;
    font-size: 11px;
    font-weight: 700;
    color: var(--acc);
    background: color-mix(in srgb, var(--acc) 16%, transparent);
    border: 1px solid color-mix(in srgb, var(--acc) 40%, transparent);
  }
  .sub {
    font-size: 12.5px;
    color: var(--ink-3);
    line-height: 1.35;
  }
  .st {
    display: grid;
    gap: 3px;
    margin-top: 2px;
  }
  .sl {
    display: flex;
    justify-content: space-between;
    font-size: 11px;
    color: var(--ink-4);
  }
  .sl em {
    font-style: normal;
    color: var(--ink-2);
  }
  .bar {
    position: relative;
    height: 5px;
    border-radius: 3px;
    background: rgba(255, 255, 255, 0.07);
  }
  .fill {
    position: absolute;
    inset: 0 auto 0 0;
    border-radius: 3px;
    background: linear-gradient(90deg, color-mix(in srgb, var(--acc) 60%, #000), var(--acc));
    box-shadow: 0 0 10px color-mix(in srgb, var(--acc) 50%, transparent);
    animation: grow 0.9s calc(var(--d) + 200ms) var(--ease-in) both;
    transform-origin: left;
  }
  .ref {
    position: absolute;
    top: -3px;
    width: 2px;
    height: 11px;
    margin-left: -1px;
    border-radius: 1px;
    background: #f4f2ee;
    opacity: 0.75;
  }
  .chips {
    display: flex;
    flex-wrap: wrap;
    gap: 4px;
    margin-top: 2px;
  }
  .ch {
    padding: 2px 7px;
    border-radius: 999px;
    font-size: 11px;
    color: var(--ink-2);
    background: rgba(255, 255, 255, 0.06);
  }
  @keyframes cardIn {
    from {
      opacity: 0;
      transform: translateY(14px) scale(0.97);
    }
  }
  @keyframes grow {
    from {
      transform: scaleX(0);
    }
  }
  @keyframes bob {
    50% {
      transform: translateY(-3px) rotate(-4deg);
    }
  }
</style>
