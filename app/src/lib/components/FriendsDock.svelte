<script lang="ts">
  // Концепция 2: док друзей на правом краю — аватары тех, кто в сети или в игре (и кто написал), бейдж непрочитанных;
  // клик — мини-окно чата рядом с доком. «+» — вкладка «Друзья».
  import Avatar from './Avatar.svelte';
  import Icon from '../icons/Icon.svelte';
  import { chat } from '../state/chat.svelte';
  import { chatConcept } from '../state/chatConcept.svelte';
  import { go } from '../state/router.svelte';
</script>

<nav class="dock" aria-label="Друзья в сети">
  {#each chatConcept.online.slice(0, 7) as f (f.id)}
    <button class="fr fx" class:on={chat.peer?.id === f.id} onclick={() => (chat.peer?.id === f.id ? chat.close() : void chat.open(f))} title="{f.nick} — {f.presence === 'playing' ? (f.activity ?? 'в игре') : f.presence === 'offline' ? 'написал(а) тебе' : 'в сети'}">
      <Avatar id={f.avatar} user={f.id} size={40} ring={f.presence === 'online' || f.presence === 'playing' ? 'ok' : null} />
      {#if f.presence === 'playing'}<span class="pl" aria-hidden="true"><Icon name="gamepad" size={10} /></span>{/if}
      {#if chat.unread[f.id]}<span class="badge mono">{chat.unread[f.id]}</span>{/if}
    </button>
  {/each}
  <button class="add fx" onclick={() => go({ name: 'friends' })} title="Все друзья" aria-label="Все друзья"><Icon name="friends" size={18} /></button>
</nav>

<style>
  .dock {
    position: fixed;
    z-index: 55;
    right: 14px;
    top: 50%;
    transform: translateY(-50%);
    display: grid;
    gap: 10px;
    justify-items: center;
    padding: 10px 8px;
    border-radius: 22px;
    background: rgba(14, 15, 21, 0.82);
    border: 1px solid rgba(255, 255, 255, 0.09);
    box-shadow: 0 18px 44px rgba(0, 0, 0, 0.45);
  }
  .fr {
    position: relative;
    border-radius: 50%;
    transition: transform 140ms var(--ease);
  }
  .fr:hover {
    transform: scale(1.08);
  }
  .fr.on {
    outline: 2px solid var(--ac);
    outline-offset: 2px;
  }
  .pl {
    position: absolute;
    left: -3px;
    bottom: -3px;
    display: grid;
    place-items: center;
    width: 17px;
    height: 17px;
    border-radius: 50%;
    color: #0b0b0b;
    background: var(--ok);
    border: 2px solid rgba(14, 15, 21, 1);
  }
  .badge {
    position: absolute;
    top: -4px;
    right: -6px;
    min-width: 18px;
    padding: 0 5px;
    border-radius: 999px;
    font-size: 10.5px;
    line-height: 18px;
    color: #fff;
    background: var(--ac);
    border: 2px solid rgba(14, 15, 21, 1);
  }
  .add {
    display: grid;
    place-items: center;
    width: 40px;
    height: 40px;
    border-radius: 50%;
    color: var(--ink-2);
    background: rgba(255, 255, 255, 0.06);
  }
  .add:hover {
    color: var(--ink);
    background: rgba(255, 255, 255, 0.1);
  }
</style>
