<script lang="ts">
  // Концепция 1: «Сообщения» в шапке — список переписок (непрочитанные сверху), клик — мини-окно чата в углу.
  import Avatar from './Avatar.svelte';
  import Icon from '../icons/Icon.svelte';
  import { chat } from '../state/chat.svelte';
  import { chatConcept } from '../state/chatConcept.svelte';
  import { go } from '../state/router.svelte';
  import { layer } from '../actions/layer';

  let { onclose, opener }: { onclose: () => void; opener?: HTMLElement } = $props();
  const status = (p: string, a: string | null) => (p === 'playing' ? (a ?? 'В игре') : p === 'online' ? 'В сети' : p === 'away' ? 'Отошёл' : 'Не в сети');
</script>

<div class="ib panel" role="dialog" aria-label="Сообщения" use:layer={{ close: onclose, opener }}>
  <div class="h"><b>Сообщения</b><button class="lk fx tight" onclick={() => (onclose(), go({ name: 'friends' }))}>Все друзья</button></div>
  {#if !chatConcept.friends.length}
    <p class="muted small">Добавь друзей во вкладке «Друзья» — переписки появятся здесь.</p>
  {:else}
    <ul>
      {#each chatConcept.sorted.slice(0, 8) as f (f.id)}
        <li>
          <button class="row fx" onclick={() => (onclose(), void chat.open(f))}>
            <Avatar id={f.avatar} user={f.id} size={36} ring={f.presence === 'online' || f.presence === 'playing' ? 'ok' : null} />
            <span class="t"><b>{f.nick}</b><small class:play={f.presence === 'playing'}>{status(f.presence, f.activity)}</small></span>
            {#if chat.unread[f.id]}<span class="badge mono">{chat.unread[f.id]}</span>{:else}<Icon name="message" size={16} />{/if}
          </button>
        </li>
      {/each}
    </ul>
  {/if}
</div>

<style>
  .ib {
    position: absolute;
    z-index: 70;
    top: calc(100% + 8px);
    right: 0;
    width: 300px;
    padding: 10px;
    border-radius: 18px;
    background: rgba(16, 17, 23, 0.98);
    border: 1px solid rgba(255, 255, 255, 0.1);
    box-shadow: 0 24px 60px rgba(0, 0, 0, 0.55);
    animation: ib-in 160ms var(--ease) both;
  }
  @keyframes ib-in {
    from {
      opacity: 0;
      transform: translateY(-6px);
    }
  }
  .h {
    display: flex;
    justify-content: space-between;
    align-items: center;
    padding: 2px 6px 8px;
  }
  .lk {
    font-size: 12px;
    color: var(--ac);
  }
  ul {
    display: grid;
    gap: 2px;
    margin: 0;
    padding: 0;
    list-style: none;
  }
  .row {
    display: flex;
    gap: 10px;
    align-items: center;
    width: 100%;
    padding: 7px 8px;
    border-radius: 12px;
    text-align: left;
    color: var(--ink-2);
  }
  .row:hover {
    background: rgba(255, 255, 255, 0.06);
    color: var(--ink);
  }
  .t {
    flex: 1;
    display: grid;
    min-width: 0;
    line-height: 1.25;
  }
  .t b {
    font-size: 13.5px;
    color: var(--ink);
  }
  .t small {
    font-size: 11.5px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .t small.play {
    color: var(--ok);
  }
  .badge {
    min-width: 20px;
    padding: 1px 6px;
    border-radius: 999px;
    font-size: 11px;
    text-align: center;
    color: #fff;
    background: var(--ac);
  }
  .small {
    font-size: 12px;
    padding: 4px 6px 8px;
  }
</style>
