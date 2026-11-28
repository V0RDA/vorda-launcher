<script lang="ts" generics="T extends string">
  // Вкладки: капсула, активная — «пилюля» с подсветкой (без подчёркивания, владелец 26.11), плавно переезжает и меняет ширину.
  // Значок активной вкладки в цвете акцента, счётчики — яркие кружки. ← → — переключение с клавиатуры.
  import Icon from '../icons/Icon.svelte';
  import type { IconName } from '../icons/icons';
  import { sfx } from '../sound/audio';

  let {
    tabs,
    value = $bindable(),
    label,
    onchange,
  }: { tabs: { id: T; label: string; icon?: IconName; badge?: number }[]; value: T; label: string; onchange?: (v: T) => void } = $props();

  let els: HTMLButtonElement[] = $state([]);
  let ind = $state({ x: 0, w: 0, ready: false });
  let relayout = $state(0);
  $effect(() => {
    const r = () => relayout++;
    void document.fonts?.ready.then(r);
    addEventListener('resize', r);
    return () => removeEventListener('resize', r);
  });
  $effect(() => {
    relayout;
    const i = tabs.findIndex((t) => t.id === value);
    const el = els[i];
    if (el) ind = { x: el.offsetLeft, w: el.offsetWidth, ready: true };
  });

  function pick(id: T) {
    if (id === value) return;
    value = id;
    sfx('select');
    onchange?.(id);
  }
  function key(e: KeyboardEvent, i: number) {
    const d = e.key === 'ArrowRight' ? 1 : e.key === 'ArrowLeft' ? -1 : 0;
    if (!d) return;
    e.preventDefault();
    const n = (i + d + tabs.length) % tabs.length;
    els[n]?.focus();
    pick(tabs[n].id);
  }
</script>

<div class="tabs" role="tablist" aria-label={label}>
  <span class="thumb" class:ready={ind.ready} style:transform="translateX({ind.x}px)" style:width="{ind.w}px" aria-hidden="true"></span>
  {#each tabs as t, i (t.id)}
    <button
      bind:this={els[i]}
      class="tab fx tight"
      class:on={t.id === value}
      role="tab"
      aria-selected={t.id === value}
      tabindex={t.id === value ? 0 : -1}
      onclick={() => pick(t.id)}
      onkeydown={(e) => key(e, i)}
    >
      {#if t.icon}<Icon name={t.icon} size={17} />{/if}
      <span>{t.label}</span>
      {#if t.badge}<span class="badge mono">{t.badge > 99 ? '99+' : t.badge}</span>{/if}
    </button>
  {/each}
</div>

<style>
  .tabs {
    position: relative;
    display: inline-flex;
    align-items: center;
    gap: 2px;
    max-width: 100%;
    padding: 4px;
    border-radius: 14px;
    background: rgba(8, 10, 14, 0.55);
    border: 1px solid rgba(255, 255, 255, 0.07);
    box-shadow: inset 0 1px 2px rgba(0, 0, 0, 0.35);
    overflow-x: auto;
    scrollbar-width: none;
  }
  .tabs::-webkit-scrollbar {
    display: none;
  }
  /* активная вкладка — «пилюля», переезжает под выбранную */
  .thumb {
    position: absolute;
    left: 0;
    top: 4px;
    bottom: 4px;
    border-radius: 10px;
    background:
      radial-gradient(120% 160% at 50% 130%, color-mix(in srgb, var(--ac) 32%, transparent), transparent 70%),
      linear-gradient(180deg, rgba(255, 255, 255, 0.12), rgba(255, 255, 255, 0.05));
    box-shadow:
      inset 0 1px 0 rgba(255, 255, 255, 0.14),
      0 4px 14px rgba(0, 0, 0, 0.35);
    opacity: 0;
    pointer-events: none;
  }
  .thumb.ready {
    opacity: 1;
    transition:
      transform var(--t-panel) var(--ease),
      width var(--t-panel) var(--ease);
  }
  .tab {
    position: relative;
    z-index: 1;
    display: inline-flex;
    align-items: center;
    gap: 8px;
    height: 38px;
    padding: 0 16px;
    border-radius: 10px;
    font-size: 13.5px;
    font-weight: 700;
    white-space: nowrap;
    color: var(--ink-3);
    transition: color var(--t-el);
  }
  .tab :global(svg) {
    transition:
      color var(--t-el),
      transform var(--t-micro) var(--ease);
  }
  .tab:hover {
    color: #fff;
  }
  .tab:hover :global(svg) {
    transform: translateY(-1px);
  }
  /* цветные иконки (L2b): у неактивной вкладки приглушены, у наведённой и выбранной — в полный цвет */
  .tab:not(.on):not(:hover) :global(svg.vc) {
    opacity: 0.72;
    filter: saturate(0.55);
  }
  .tab.on {
    color: #fff;
  }
  .tab.on :global(svg:not(.vc)) {
    color: var(--ac);
  }
  .tab.on::after {
    display: none;
  }
  .tab.on:focus-visible::after {
    display: block;
  }
  .badge {
    min-width: 19px;
    height: 19px;
    padding: 0 5px;
    border-radius: 10px;
    background: var(--ac);
    color: var(--ac-ink);
    font-size: 10.5px;
    font-weight: 800;
    display: grid;
    place-items: center;
    box-shadow: 0 0 10px color-mix(in srgb, var(--ac) 45%, transparent);
  }
</style>
