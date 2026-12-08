<!-- Подпись над полем (не слева: в узкой панели слева не влезает), подсказка под ним. inline — подпись слева,
     а когда не влезает — переносится наверх сама. Длинная подпись сокращается, целиком — в подсказке. -->
<script lang="ts">
  import type { Snippet } from 'svelte';

  let {
    label,
    hint,
    inline = false,
    children,
  }: {
    label: string;
    hint?: string;
    inline?: boolean;
    children: Snippet;
  } = $props();
</script>

<div class="fld" class:inline>
  <span class="lb" title={label}>{label}</span>
  <div class="ctl">{@render children()}</div>
  {#if hint}<small class="hint">{hint}</small>{/if}
</div>

<style>
  .fld {
    display: grid;
    gap: 4px;
    min-width: 0;
  }
  .inline {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    column-gap: 10px;
  }
  .inline .lb {
    flex: 1 1 110px;
  }
  .inline .ctl {
    flex: 1 1 160px;
  }
  .inline .hint {
    flex-basis: 100%;
  }
  .lb {
    min-width: 0;
    font-size: 12px;
    color: var(--ink-2);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .ctl {
    min-width: 0;
  }
  .hint {
    color: var(--ink-3);
    font-size: 11.5px;
    line-height: 1.35;
    overflow-wrap: anywhere;
  }
</style>
