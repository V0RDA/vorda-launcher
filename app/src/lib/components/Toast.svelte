<script lang="ts">
  import Icon from '../icons/Icon.svelte';
  import { toasts } from '../state/toasts.svelte';
</script>

<div class="stack" aria-live="polite" aria-relevant="additions">
  {#each toasts.list as t (t.id)}
    <div class="toast {t.kind}" role={t.kind === 'error' ? 'alert' : 'status'}>
      <span class="ic"><Icon name={t.icon ?? 'info'} size={18} /></span>
      <div class="txt">
        <strong>{t.title}</strong>
        {#if t.text}<span>{t.text}</span>{/if}
      </div>
      {#if t.action}
        <button
          class="btn sm fx tight"
          onclick={() => {
            t.action!.run();
            toasts.close(t.id);
          }}>{t.action.label}</button
        >
      {/if}
      <button class="ibtn close" onclick={() => toasts.close(t.id)} aria-label="Скрыть уведомление"><Icon name="x" size={16} /></button>
      <i class="timer" style:animation-duration="{t.ms}ms"></i>
    </div>
  {/each}
</div>

<style>
  .stack {
    position: fixed;
    right: 20px;
    top: calc(var(--top-h) + 12px);
    z-index: var(--z-toast);
    display: flex;
    flex-direction: column;
    gap: 10px;
    width: min(400px, calc(100vw - 40px));
    pointer-events: none;
  }
  .toast {
    position: relative;
    pointer-events: auto;
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 12px 8px 12px 14px;
    border-radius: var(--r2);
    background: var(--glass-solid);
    border: 1px solid var(--line-2);
    box-shadow: 0 18px 50px rgba(0, 0, 0, 0.55);
    overflow: hidden;
    animation: toastIn var(--t-panel) var(--ease-in) both;
  }
  .ic {
    display: grid;
    place-items: center;
    width: 34px;
    height: 34px;
    border-radius: var(--r1);
    background: var(--ac-soft);
    color: var(--ac);
    flex: none;
  }
  .ok .ic {
    background: var(--ok-soft);
    color: var(--ok);
  }
  .error .ic {
    background: var(--bad-soft);
    color: var(--bad);
  }
  .txt {
    flex: 1;
    display: grid;
    gap: 2px;
    min-width: 0;
  }
  .txt span {
    font-size: 12.5px;
    color: var(--ink-3);
  }
  .close {
    width: 30px;
    height: 30px;
  }
  .timer {
    position: absolute;
    left: 0;
    right: 0;
    bottom: 0;
    height: 2px;
    background: var(--ac);
    opacity: 0.5;
    transform-origin: left;
    animation: drain linear both;
  }
  .error .timer {
    background: var(--bad);
  }
  @keyframes toastIn {
    from {
      opacity: 0;
      transform: translateX(34px);
    }
    to {
      opacity: 1;
      transform: none;
    }
  }
  @keyframes drain {
    from {
      transform: scaleX(1);
    }
    to {
      transform: scaleX(0);
    }
  }
</style>
