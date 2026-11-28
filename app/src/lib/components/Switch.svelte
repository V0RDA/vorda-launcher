<script lang="ts">
  import { sfx } from '../sound/audio';

  let {
    checked = $bindable(false),
    label,
    hint = '',
    disabled = false,
    onchange,
  }: { checked: boolean; label: string; hint?: string; disabled?: boolean; onchange?: (v: boolean) => void } = $props();

  function toggle() {
    if (disabled) return;
    checked = !checked;
    sfx(checked ? 'on' : 'off');
    onchange?.(checked);
  }
</script>

<button class="row fx" role="switch" aria-checked={checked} {disabled} onclick={toggle}>
  <span class="txt">
    <span class="name">{label}</span>
    {#if hint}<span class="hint">{hint}</span>{/if}
  </span>
  <span class="sw" class:y={checked} aria-hidden="true"><i></i></span>
</button>

<style>
  .row {
    display: flex;
    align-items: center;
    gap: 16px;
    width: 100%;
    padding: 12px 14px;
    border-radius: var(--r1);
    background: rgba(255, 255, 255, 0.035);
    transition: background-color var(--t-el);
  }
  .row:hover {
    background: rgba(255, 255, 255, 0.07);
  }
  .row:disabled {
    opacity: 0.5;
  }
  .txt {
    flex: 1;
    display: grid;
    gap: 2px;
    min-width: 0;
  }
  .name {
    font-weight: 700;
  }
  .hint {
    font-size: 12px;
    color: var(--ink-3);
  }
  .sw {
    position: relative;
    width: 44px;
    height: 24px;
    border-radius: 12px;
    background: rgba(255, 255, 255, 0.18);
    transition: background-color var(--t-el);
    flex: none;
  }
  .sw i {
    position: absolute;
    top: 3px;
    left: 3px;
    width: 18px;
    height: 18px;
    border-radius: 50%;
    background: #fff;
    transition: transform var(--t-el) var(--ease);
  }
  .sw.y {
    background: var(--ac);
  }
  .sw.y i {
    transform: translateX(20px);
  }
</style>
