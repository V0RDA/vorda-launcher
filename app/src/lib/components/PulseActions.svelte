<script lang="ts">
  // Советы Пульса сборки (docs/features/pulse.md): одна главная (медная) кнопка, остальные — стеклянные.
  // Выключение мода, который может добавлять блоки, — с подтверждением; после применения — «Откатить».
  import Icon from '../icons/Icon.svelte';
  import type { IconName } from '../icons/icons';
  import { call, type PulseAction, type PulseAdvice } from '../bridge';
  import { app } from '../state/app.svelte';
  import { sfx } from '../sound/audio';

  // copper: главная кнопка медная (карточка); на странице сборки медная уже «Играть» — там все стеклянные.
  let { slug, advice, canUndo = false, compact = false, copper = true, onchange }: { slug: string; advice: PulseAdvice; canUndo?: boolean; compact?: boolean; copper?: boolean; onchange?: () => void } = $props();

  let confirm = $state<PulseAction['id'] | null>(null);
  let busy = $state<PulseAction['id'] | 'undo' | null>(null);
  let result = $state<{ ok: boolean; text: string } | null>(null);
  let undoable = $state(false);
  $effect(() => {
    undoable = canUndo;
  });

  const icon: Record<PulseAction['id'], IconName> = { disable: 'x', replace: 'swap', boost: 'bolt', memory: 'memory' };

  async function apply(a: PulseAction) {
    if ((a.id === 'disable' || a.id === 'replace') && confirm !== a.id) {
      confirm = a.id;
      return;
    }
    confirm = null;
    busy = a.id;
    result = null;
    try {
      const r = await call('pulse_apply', { slug, action: a.id });
      result = { ok: r.ok, text: r.message };
      undoable = true;
      sfx(r.ok ? 'ready' : 'error');
      void app.refreshLibrary();
      onchange?.();
    } catch (e) {
      result = { ok: false, text: (e as Error).message };
      sfx('error');
    } finally {
      busy = null;
    }
  }

  async function undo() {
    busy = 'undo';
    try {
      await call('pulse_undo', { slug });
      result = { ok: true, text: 'Вернул сборку как было до Пульса.' };
      undoable = false;
      sfx('back');
      void app.refreshLibrary();
      onchange?.();
    } catch (e) {
      result = { ok: false, text: (e as Error).message };
    } finally {
      busy = null;
    }
  }
</script>

<div class="pa" class:compact>
  {#each advice.actions as a (a.id)}
    <div class="act" class:primary={a.primary}>
      <span class="ai"><Icon name={icon[a.id]} size={16} /></span>
      <div class="at">
        <b>{a.title}</b>
        {#if !compact || confirm === a.id}<span>{a.detail}</span>{/if}
      </div>
      {#if busy === a.id}
        <span class="muted small">Делаю…</span>
      {:else if confirm === a.id}
        <span class="cf">{a.worldRisk ? 'Сначала снимок сборки и мира.' : 'Можно будет откатить.'}</span>
        <button class="btn sm {a.primary && copper ? 'primary' : 'glass'} fx tight" onclick={() => apply(a)}>Да</button>
        <button class="btn sm ghost fx tight" onclick={() => (confirm = null)}>Нет</button>
      {:else}
        <button class="btn sm {a.primary && copper ? 'primary' : 'glass'} fx tight" disabled={busy !== null} onclick={() => apply(a)}>{a.id === 'boost' ? 'Включить' : a.id === 'memory' ? 'Дать' : a.id === 'replace' ? 'Заменить' : 'Выключить'}</button>
      {/if}
    </div>
  {/each}
  {#if result}
    <p class="res" class:bad={!result.ok} role="status"><Icon name={result.ok ? 'check' : 'alert'} size={14} />{result.text}</p>
  {/if}
  {#if undoable}
    <button class="btn sm ghost fx tight undo" disabled={busy !== null} onclick={undo}><Icon name="undo" size={14} />{busy === 'undo' ? 'Откатываю…' : 'Откатить изменения Пульса'}</button>
  {/if}
</div>

<style>
  .pa {
    display: grid;
    gap: 8px;
  }
  .act {
    display: flex;
    align-items: center;
    gap: 10px;
    flex-wrap: wrap;
    padding: 10px 12px;
    border-radius: var(--r1);
    background: rgba(255, 255, 255, 0.04);
  }
  .act.primary {
    background: var(--ac-soft);
  }
  .ai {
    display: grid;
    place-items: center;
    width: 28px;
    height: 28px;
    border-radius: 9px;
    background: rgba(255, 255, 255, 0.06);
    color: var(--ink-2);
    flex: none;
  }
  .primary .ai {
    color: var(--ac);
  }
  .at {
    flex: 1 1 200px;
    display: grid;
    gap: 2px;
    min-width: 0;
  }
  .at b {
    font-size: 14px;
  }
  .at span {
    font-size: 12.5px;
    line-height: 1.45;
    color: var(--ink-3);
  }
  .cf {
    font-size: 12.5px;
    color: var(--warn);
  }
  .small {
    font-size: 12.5px;
  }
  .res {
    display: flex;
    gap: 6px;
    align-items: center;
    margin: 0;
    font-size: 13px;
    color: var(--ok);
  }
  .res.bad {
    color: #ff9b9b;
  }
  .undo {
    justify-self: start;
  }
</style>
