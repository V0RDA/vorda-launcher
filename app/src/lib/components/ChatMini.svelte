<script lang="ts">
  // Мини-окно чата поверх любого экрана (концепции быстрого чата, state/chatConcept.svelte.ts): та же переписка, что
  // в «Друзьях» (state/chat.svelte.ts), но маленьким окном в углу — не уходя с главной. Можно свернуть в шапку.
  import Avatar from './Avatar.svelte';
  import Icon from '../icons/Icon.svelte';
  import { CHAT_MAX, isMine } from '../bridge';
  import { chat } from '../state/chat.svelte';
  import { sfx } from '../sound/audio';

  let { side = 'right' }: { side?: 'right' | 'dock' } = $props();
  let text = $state('');
  let min = $state(false);
  let list = $state<HTMLElement>();
  const peer = $derived(chat.peer!);
  const time = (iso: string) => new Date(iso).toLocaleTimeString('ru-RU', { hour: '2-digit', minute: '2-digit' });

  $effect(() => {
    void chat.messages.length;
    const el = list;
    if (el) queueMicrotask(() => el.scrollTo({ top: el.scrollHeight }));
  });
  async function send() {
    if (await chat.send(text)) text = '';
  }
  function key(e: KeyboardEvent) {
    if (e.key === 'Enter' && !e.shiftKey && !e.isComposing) {
      e.preventDefault();
      void send();
    }
  }
</script>

<section class="cm" class:min class:dock={side === 'dock'} aria-label="Чат с {peer.nick}">
  <header>
    <button class="who fx" onclick={() => (min = !min)} title={min ? 'Развернуть' : 'Свернуть'}>
      <Avatar id={peer.avatar} user={peer.id} size={30} ring={peer.presence === 'online' || peer.presence === 'playing' ? 'ok' : null} />
      <span><b>{peer.nick}</b><small>{peer.activity ?? (peer.presence === 'offline' ? 'Не в сети' : 'В сети')}</small></span>
    </button>
    <button class="ib fx" onclick={() => (min = !min)} aria-label={min ? 'Развернуть' : 'Свернуть'}><Icon name={min ? 'up' : 'down'} size={16} /></button>
    <button class="ib fx" onclick={() => (chat.close(), sfx('close'))} aria-label="Закрыть чат"><Icon name="x" size={16} /></button>
  </header>
  {#if !min}
    <div class="list scroll" bind:this={list}>
      {#if chat.loading}
        <p class="muted small">Загружаем переписку…</p>
      {:else if !chat.messages.length}
        <p class="muted small">Напиши первым — {peer.nick} увидит сообщение в лаунчере.</p>
      {:else}
        {#each chat.messages as m (m.id)}
          <div class="msg" class:mine={isMine(m, peer.id)}><p>{m.text}</p><span>{time(m.createdAt)}</span></div>
        {/each}
      {/if}
    </div>
    <form class="in" onsubmit={(e) => (e.preventDefault(), send())}>
      <textarea rows="1" placeholder="Сообщение" maxlength={CHAT_MAX} bind:value={text} onkeydown={key} aria-label="Сообщение для {peer.nick}"></textarea>
      <button class="btn primary fx sq" disabled={!text.trim() || chat.sending} aria-label="Отправить"><Icon name="send" size={16} /></button>
    </form>
  {/if}
</section>

<style>
  .cm {
    position: fixed;
    z-index: 60;
    right: 20px;
    bottom: 20px;
    width: 320px;
    display: grid;
    grid-template-rows: auto 1fr auto;
    height: 380px;
    border-radius: 18px;
    background: rgba(16, 17, 23, 0.97);
    border: 1px solid rgba(255, 255, 255, 0.1);
    box-shadow: 0 24px 60px rgba(0, 0, 0, 0.55);
    animation: cm-in 200ms var(--ease) both;
    overflow: hidden;
  }
  .cm.dock {
    right: 84px;
  }
  .cm.min {
    height: auto;
  }
  @keyframes cm-in {
    from {
      opacity: 0;
      transform: translateY(10px);
    }
  }
  header {
    display: flex;
    gap: 4px;
    align-items: center;
    padding: 8px 8px 8px 10px;
    border-bottom: 1px solid var(--line);
  }
  .who {
    flex: 1;
    display: flex;
    gap: 10px;
    align-items: center;
    min-width: 0;
    text-align: left;
  }
  .who span {
    display: grid;
    min-width: 0;
    line-height: 1.2;
  }
  .who b {
    font-size: 13.5px;
  }
  .who small {
    font-size: 11.5px;
    color: var(--ink-2);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .ib {
    display: grid;
    place-items: center;
    width: 30px;
    height: 30px;
    border-radius: 9px;
    color: var(--ink-2);
  }
  .ib:hover {
    background: rgba(255, 255, 255, 0.07);
    color: var(--ink);
  }
  .list {
    display: flex;
    flex-direction: column;
    gap: 6px;
    padding: 10px 12px;
    overflow-y: auto;
  }
  .msg {
    max-width: 80%;
    align-self: flex-start;
    padding: 7px 10px;
    border-radius: 13px 13px 13px 4px;
    background: rgba(255, 255, 255, 0.07);
    font-size: 13px;
    line-height: 1.4;
  }
  .msg.mine {
    align-self: flex-end;
    border-radius: 13px 13px 4px 13px;
    background: color-mix(in srgb, var(--ac) 28%, transparent);
  }
  .msg p {
    margin: 0;
    white-space: pre-wrap;
    word-break: break-word;
  }
  .msg span {
    display: block;
    margin-top: 2px;
    font-size: 10.5px;
    color: var(--ink-2);
    text-align: right;
  }
  .in {
    display: flex;
    gap: 6px;
    padding: 8px;
    border-top: 1px solid var(--line);
  }
  textarea {
    flex: 1;
    resize: none;
    min-height: 36px;
    max-height: 90px;
    padding: 8px 10px;
    border-radius: 11px;
    color: var(--ink);
    font: inherit;
    font-size: 13px;
    background: rgba(255, 255, 255, 0.05);
    border: 1px solid var(--line);
  }
  .small {
    font-size: 12px;
  }
</style>
