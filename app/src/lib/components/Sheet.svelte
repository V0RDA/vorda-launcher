<script lang="ts">
  // Лист: справа (VORDA AI, уведомления) или снизу (Центр управления).
  // Одна backdrop-filter панель на экране — сам лист, подложка без blur.
  import type { Snippet } from 'svelte';
  import Icon from '../icons/Icon.svelte';
  import { layer } from '../actions/layer';

  let {
    side = 'right',
    title,
    width = 440,
    onclose,
    children,
    head,
  }: { side?: 'right' | 'bottom'; title: string; width?: number; onclose: () => void; children: Snippet; head?: Snippet } = $props();

  let panel: HTMLElement;
  let prev: Element | null = null;

  $effect(() => {
    prev = document.activeElement;
    const first = panel.querySelector<HTMLElement>('[data-autofocus]') ?? panel.querySelector<HTMLElement>('input, textarea, button:not(.x)');
    first?.focus({ preventScroll: true });
    return () => (prev as HTMLElement | null)?.focus?.({ preventScroll: true });
  });

  // Tab внутри листа не уводит фокус наружу
  function trap(e: KeyboardEvent) {
    if (e.key !== 'Tab' || side === 'bottom') return;
    const f = [...panel.querySelectorAll<HTMLElement>('button:not(:disabled), input, textarea, select, [tabindex="0"]')].filter((x) => x.offsetParent);
    if (!f.length) return;
    const i = f.indexOf(document.activeElement as HTMLElement);
    if (e.shiftKey && i <= 0) {
      e.preventDefault();
      f[f.length - 1].focus();
    } else if (!e.shiftKey && i === f.length - 1) {
      e.preventDefault();
      f[0].focus();
    }
  }
</script>

<div class="veil" onpointerdown={onclose} aria-hidden="true"></div>
<div
  class="sheet glass {side}"
  style:--w="{width}px"
  role="dialog"
  aria-modal="true"
  aria-label={title}
  tabindex="-1"
  bind:this={panel}
  onkeydown={trap}
  use:layer={{ close: onclose, modal: true }}
>
  <header class="hd">
    {#if head}{@render head()}{:else}<h2 class="disp">{title}</h2>{/if}
    <button class="ibtn x fx tight" onclick={onclose} aria-label="Закрыть" title="Закрыть (Esc)"><Icon name="x" /></button>
  </header>
  <div class="body scroll">
    {@render children()}
  </div>
</div>

<style>
  .veil {
    position: fixed;
    inset: 0;
    z-index: var(--z-sheet);
    background: rgba(3, 4, 6, 0.5);
    animation: fadeIn var(--t-el) both;
  }
  .sheet {
    position: fixed;
    z-index: calc(var(--z-sheet) + 1);
    display: flex;
    flex-direction: column;
    box-shadow: 0 30px 80px rgba(0, 0, 0, 0.6);
  }
  .right {
    top: 12px;
    right: 12px;
    bottom: 12px;
    width: min(var(--w), calc(100vw - 24px));
    border-radius: var(--r3);
    animation: sheetR var(--t-panel) var(--ease-in) both;
  }
  .bottom {
    left: 50%;
    bottom: 12px;
    width: min(980px, calc(100vw - 24px));
    max-height: min(560px, calc(100vh - 100px));
    margin-left: calc(min(980px, calc(100vw - 24px)) / -2);
    border-radius: var(--r3);
    animation: sheetB var(--t-panel) var(--ease-in) both;
  }
  .hd {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 18px 16px 10px 22px;
  }
  .hd h2 {
    flex: 1;
    font-size: 18px;
    font-weight: 700;
  }
  .hd .x {
    margin-left: auto;
  }
  .body {
    flex: 1;
    min-height: 0;
    padding: 6px 22px 22px;
  }
  @keyframes sheetR {
    from {
      transform: translateX(104%);
    }
    to {
      transform: none;
    }
  }
  @keyframes sheetB {
    from {
      transform: translateY(104%);
      opacity: 0.4;
    }
    to {
      transform: none;
      opacity: 1;
    }
  }
</style>
