<script lang="ts">
  // Окно подтверждения по центру (покупка, обрезка аватара). Esc и клик мимо — закрыть (общий механизм use:layer,
  // пока идёт покупка или загрузка — не закрывается); фокус внутри.
  import type { Snippet } from 'svelte';
  import Icon from '../icons/Icon.svelte';
  import { layer } from '../actions/layer';

  let { title, onclose, children, width = 440, busy = false }: { title: string; onclose: () => void; children: Snippet; width?: number; busy?: boolean } = $props();
  let box: HTMLElement;
  $effect(() => {
    const prev = document.activeElement as HTMLElement | null;
    box.querySelector<HTMLElement>('[data-autofocus]')?.focus() ?? box.focus();
    return () => prev?.focus?.({ preventScroll: true });
  });
</script>

<div class="dim" role="presentation" onpointerdown={() => !busy && onclose()}></div>
<div class="dlg glass" role="dialog" aria-modal="true" aria-label={title} tabindex="-1" bind:this={box} use:layer={{ close: onclose, modal: true, canDismiss: () => !busy }} style:width="min({width}px, calc(100vw - 32px))">
  <header>
    <h2>{title}</h2>
    <button class="ibtn x" aria-label="Закрыть" onclick={onclose} disabled={busy}><Icon name="x" size={18} /></button>
  </header>
  {@render children()}
</div>

<style>
  .dim {
    position: fixed;
    inset: 0;
    z-index: var(--z-modal);
    background: rgba(4, 5, 8, 0.6);
    animation: fade var(--t-el) both;
  }
  .dlg {
    position: fixed;
    z-index: calc(var(--z-modal) + 1);
    left: 50%;
    top: 50%;
    translate: -50% -50%;
    max-height: calc(100vh - 48px);
    overflow: auto;
    padding: 20px;
    border-radius: var(--r3);
    border: 1px solid var(--line-2);
    background: var(--glass-solid);
    box-shadow: 0 30px 80px rgba(0, 0, 0, 0.6);
    display: grid;
    gap: 16px;
    animation: pop var(--t-panel) var(--ease-in) both;
    outline: none;
  }
  header {
    display: flex;
    align-items: center;
    gap: 12px;
  }
  h2 {
    flex: 1;
    font-family: var(--f-disp);
    font-size: 18px;
    font-weight: 700;
  }
  @keyframes fade {
    from {
      opacity: 0;
    }
  }
</style>
