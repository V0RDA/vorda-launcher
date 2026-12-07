<script lang="ts">
  // Конфликт: оба меняли одно и то же. Ничего не пропадает молча — выбирает тот, чья правка не прошла.
  import Icon from '$lib/icons/Icon.svelte';
  import { colorOf, conflictText, MODULE_TITLE } from './logic';
  import type { DuoSession } from './session.svelte';
  import type { ConflictView } from './types';

  let { c, s }: { c: ConflictView; s: DuoSession } = $props();
  const t = $derived(conflictText(c));
  let busy = $state(false);

  async function pick(keepMine: boolean) {
    busy = true;
    try {
      await s.resolve(c, keepMine);
    } finally {
      busy = false;
    }
  }
</script>

<div class="cf" role="alert">
  <div class="hd">
    <Icon name="swap" size={16} />
    <b>{t.title}</b>
    <span class="mod">{MODULE_TITLE[c.op.m]}</span>
  </div>
  <div class="two">
    <div class="side">
      <small>У тебя</small>
      <span class="v">{t.mine}</span>
    </div>
    <div class="side">
      <small>У <i style:color={colorOf(t.who)}>{t.who}</i></small>
      <span class="v">{t.theirs}</span>
    </div>
  </div>
  <div class="act">
    <button class="btn sm primary" disabled={busy} onclick={() => pick(true)}>Оставить моё</button>
    <button class="btn sm" disabled={busy} onclick={() => pick(false)}>Взять у {t.who}</button>
  </div>
</div>

<style>
  .cf {
    border: 1px solid color-mix(in srgb, var(--warn) 40%, transparent);
    background: color-mix(in srgb, var(--warn) 7%, var(--bg-2));
    border-radius: var(--r2);
    padding: 12px 14px;
    display: grid;
    gap: 10px;
  }
  .hd {
    display: flex;
    align-items: center;
    gap: 8px;
    color: var(--warn);
  }
  .hd b {
    color: var(--ink);
    font-weight: 600;
    font-size: 13.5px;
    flex: 1;
    min-width: 0;
  }
  .mod {
    font-size: 11.5px;
    color: var(--ink-4);
  }
  .two {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 8px;
  }
  .side {
    background: var(--fill);
    border-radius: var(--r1);
    padding: 8px 10px;
    display: grid;
    gap: 2px;
    min-width: 0;
  }
  .side small {
    color: var(--ink-4);
    font-size: 11.5px;
  }
  .side i {
    font-style: normal;
    font-weight: 600;
  }
  .v {
    font-size: 13.5px;
    overflow-wrap: anywhere;
  }
  .act {
    display: flex;
    gap: 8px;
  }
</style>
