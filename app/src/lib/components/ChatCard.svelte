<script lang="ts">
  // Концепция 3: карточка «Друзья и чаты» на главной — 3 друга (сначала написавшие и играющие) с кнопкой «Написать»;
  // клик — мини-окно чата в углу, «Все» — вкладка «Друзья».
  import Avatar from './Avatar.svelte';
  import Icon from '../icons/Icon.svelte';
  import { chat } from '../state/chat.svelte';
  import { chatConcept } from '../state/chatConcept.svelte';
  import { go } from '../state/router.svelte';
</script>

<section class="cc" aria-label="Друзья и чаты">
  <div class="h"><span class="k"><Icon name="message" size={13} />Друзья и чаты{#if chat.total}<em class="mono">{chat.total}</em>{/if}</span><button class="lk fx tight" onclick={() => go({ name: 'friends' })}>Все</button></div>
  {#each chatConcept.sorted.slice(0, 3) as f (f.id)}
    <div class="r">
      <Avatar id={f.avatar} user={f.id} size={30} ring={f.presence === 'online' || f.presence === 'playing' ? 'ok' : null} />
      <span class="t"><b>{f.nick}</b><small>{chat.unread[f.id] ? `Новых сообщений: ${chat.unread[f.id]}` : f.presence === 'playing' ? (f.activity ?? 'В игре') : f.presence === 'offline' ? 'Не в сети' : 'В сети'}</small></span>
      <button class="btn sm fx tight" class:primary={!!chat.unread[f.id]} onclick={() => void chat.open(f)}>{chat.unread[f.id] ? 'Ответить' : 'Написать'}</button>
    </div>
  {:else}
    <p class="muted small">Добавь друзей — и переписывайся прямо с главной.</p>
  {/each}
</section>

<style>
  .cc {
    display: grid;
    gap: 8px;
    align-content: start;
    padding: 12px 14px;
    border-radius: 18px;
    background: rgba(14, 15, 21, 0.78);
    border: 1px solid var(--line);
  }
  .h {
    display: flex;
    justify-content: space-between;
    align-items: center;
  }
  .k {
    display: inline-flex;
    gap: 6px;
    align-items: center;
    font-size: 11px;
    font-weight: 800;
    letter-spacing: 0.08em;
    text-transform: uppercase;
    color: var(--ink-2);
  }
  .k em {
    font-style: normal;
    padding: 0 6px;
    border-radius: 999px;
    color: #fff;
    background: var(--ac);
    letter-spacing: 0;
  }
  .lk {
    font-size: 12px;
    color: var(--ac);
  }
  .r {
    display: flex;
    gap: 10px;
    align-items: center;
  }
  .t {
    flex: 1;
    display: grid;
    min-width: 0;
    line-height: 1.2;
  }
  .t b {
    font-size: 13px;
  }
  .t small {
    font-size: 11.5px;
    color: var(--ink-2);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .small {
    font-size: 12px;
  }
</style>
