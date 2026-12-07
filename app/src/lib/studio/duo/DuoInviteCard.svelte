<script lang="ts">
  // Приглашение в Студию друга — карточка для входящих (friends/Inbox) и для лаборатории.
  // Принять: своя копия сборки (моды качаются у тебя) → вход в Студию. Ход — строкой под кнопками.
  import Avatar from '$lib/components/Avatar.svelte';
  import Icon from '$lib/icons/Icon.svelte';
  import type { FriendRef } from '$lib/bridge';
  import type { Step } from './guest';

  let {
    from,
    packName,
    step = null,
    onaccept,
    ondecline,
  }: { from: FriendRef; packName: string; step?: Step | null; onaccept: () => void; ondecline: () => void } = $props();

  const busy = $derived(step !== null && step.phase !== 'error' && step.phase !== 'done');
</script>

<div class="card">
  <Avatar id={from.avatar} src={from.avatarUrl ?? null} size={40} />
  <div class="tx">
    <b>{from.nick} зовёт в Студию</b>
    <span>Сборка «{packName}» — будете править вместе: квесты, мир, рецепты, перевод, выпуск.</span>
    {#if step}
      <small class:err={step.phase === 'error'} class:ok={step.phase === 'done'}>
        {#if step.phase === 'error'}<Icon name="alert" size={12} />{/if}{step.text}
      </small>
      {#if step.progress !== null && busy}<span class="bar"><i style:width="{Math.round(step.progress * 100)}%"></i></span>{/if}
    {/if}
  </div>
  <div class="act">
    <button class="btn sm primary" disabled={busy} onclick={onaccept}>{step?.phase === 'error' ? 'Ещё раз' : 'Войти'}</button>
    <button class="btn sm ghost" disabled={busy} onclick={ondecline}>Не сейчас</button>
  </div>
</div>

<style>
  .card {
    display: flex;
    gap: 12px;
    align-items: flex-start;
    padding: 12px 14px;
    background: var(--bg-2);
    border: 1px solid var(--ac-line);
    border-radius: var(--r2);
  }
  .tx {
    flex: 1;
    min-width: 0;
    display: grid;
    gap: 3px;
  }
  .tx b {
    font-weight: 600;
    font-size: 14px;
  }
  .tx span {
    color: var(--ink-3);
    font-size: 12.5px;
    line-height: 1.45;
  }
  small {
    display: inline-flex;
    gap: 6px;
    align-items: center;
    color: var(--ink-3);
    font-size: 12px;
    margin-top: 4px;
  }
  small.err {
    color: var(--bad);
  }
  small.ok {
    color: var(--ok);
  }
  .bar {
    height: 4px;
    background: var(--fill-2);
    border-radius: 2px;
    overflow: hidden;
  }
  .bar i {
    display: block;
    height: 100%;
    background: var(--ac);
  }
  .act {
    display: grid;
    gap: 6px;
  }
</style>
