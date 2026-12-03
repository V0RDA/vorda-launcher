<script lang="ts">
  // Вкладка «Чаты» в «Друзьях» (30.11, владелец: «когда заходишь во вкладку Друзья — пусть сразу чаты вылезают, и только
  // там уже приглашение»). Как мессенджер: слева друзья (сначала написавшие, потом играющие и в сети), справа переписка;
  // в шапке переписки — «Попросить приглашение» / «Позвать к себе» / звонок. Переписка та же, что везде (state/chat.svelte.ts).
  // 04.12 (правило владельца): к другу в мир — только по приглашению, прямого «Присоединиться» нет.
  import Avatar from './Avatar.svelte';
  import Icon from '../icons/Icon.svelte';
  import { CHAT_MAX, isMine, type Friend } from '../bridge';
  import { chat } from '../state/chat.svelte';

  let { friends, onask, oninvite, oncall }: { friends: Friend[]; onask: (f: Friend) => void; oninvite: (f: Friend) => void; oncall: (f: Friend) => void } = $props();

  let text = $state('');
  let q = $state('');
  let list = $state<HTMLElement>();
  const RANK = { playing: 1, online: 2, away: 3, offline: 4 } as const;
  const sorted = $derived(
    friends
      .filter((f) => !q.trim() || f.nick.toLowerCase().includes(q.trim().toLowerCase()))
      .slice()
      .sort((a, b) => (chat.unread[a.id] ? 0 : RANK[a.presence]) - (chat.unread[b.id] ? 0 : RANK[b.presence]) || a.nick.localeCompare(b.nick)),
  );
  const peer = $derived(chat.peer ? (friends.find((f) => f.id === chat.peer!.id) ?? null) : null);
  const status = (f: Friend) => (f.presence === 'playing' ? (f.activity ?? 'Играет') : f.presence === 'online' ? 'В сети' : f.presence === 'away' ? 'Отошёл' : 'Не в сети');
  const time = (iso: string) => new Date(iso).toLocaleTimeString('ru-RU', { hour: '2-digit', minute: '2-digit' });

  // открыли вкладку — сразу переписка: с тем, кто написал, иначе с первым в списке
  $effect(() => {
    if (!chat.peer && sorted.length) void chat.open(sorted[0]);
  });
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

<div class="cp">
  <aside class="side" aria-label="Переписки">
    <input class="input srch" placeholder="Найти друга" bind:value={q} aria-label="Найти друга" />
    <ul class="scroll">
      {#each sorted as f (f.id)}
        <li>
          <button class="fr fx" class:on={chat.peer?.id === f.id} onclick={() => void chat.open(f)}>
            <Avatar id={f.avatar} src={f.avatarUrl ?? null} size={38} ring={f.presence === 'online' || f.presence === 'playing' ? 'ok' : f.presence === 'away' ? 'warn' : null} />
            <span class="t"><b>{f.nick}</b><small class:play={f.presence === 'playing'}>{chat.unread[f.id] ? `Новых сообщений: ${chat.unread[f.id]}` : status(f)}</small></span>
            {#if chat.unread[f.id]}<span class="badge mono">{chat.unread[f.id]}</span>{/if}
          </button>
        </li>
      {:else}
        <li class="muted small pad">Никого не нашли.</li>
      {/each}
    </ul>
  </aside>

  <section class="conv" aria-label={peer ? `Чат с ${peer.nick}` : 'Чат'}>
    {#if peer}
      <header>
        <Avatar id={peer.avatar} src={peer.avatarUrl ?? null} size={40} ring={peer.presence === 'online' || peer.presence === 'playing' ? 'ok' : null} />
        <span class="t"><b>{peer.nick}</b><small class:play={peer.presence === 'playing'}>{status(peer)}</small></span>
        <div class="acts">
          {#if peer.presence === 'playing'}<button class="btn sm glass fx tight" onclick={() => onask(peer)} title="Зайти к другу можно только по его приглашению — он получит запрос"><Icon name="send" size={14} />Попросить приглашение</button>{/if}
          <button class="btn sm fx tight" class:glass={peer.presence === 'playing'} onclick={() => oninvite(peer)} title="Позвать в одну из твоих сборок — у друга она поставится сама"><Icon name="userPlus" size={14} />Позвать к себе</button>
          {#if peer.presence !== 'offline'}<button class="ibtn fx tight" onclick={() => oncall(peer)} aria-label="Позвонить {peer.nick}" title="Звонок"><Icon name="phone" size={17} /></button>{/if}
        </div>
      </header>
      <div class="msgs scroll" bind:this={list}>
        {#if chat.loading}
          <p class="muted small">Загружаем переписку…</p>
        {:else if !chat.messages.length}
          <p class="empty muted">Напиши первым — {peer.nick} увидит сообщение в лаунчере и в Telegram.</p>
        {:else}
          {#each chat.messages as m (m.id)}
            <div class="msg" class:mine={isMine(m, peer.id)}><p>{m.text}</p><span>{time(m.createdAt)}</span></div>
          {/each}
        {/if}
      </div>
      <form class="in" onsubmit={(e) => (e.preventDefault(), send())}>
        <textarea rows="1" placeholder="Сообщение для {peer.nick}" maxlength={CHAT_MAX} bind:value={text} onkeydown={key} aria-label="Сообщение для {peer.nick}"></textarea>
        <button class="btn primary fx sq" disabled={!text.trim() || chat.sending} aria-label="Отправить"><Icon name="send" size={16} /></button>
      </form>
    {:else}
      <p class="muted empty">Выбери друга слева — переписка откроется здесь.</p>
    {/if}
  </section>
</div>

<style>
  .cp {
    display: grid;
    grid-template-columns: minmax(220px, 280px) 1fr;
    gap: 12px;
    height: min(640px, calc(100vh - 260px));
    min-height: 380px;
  }
  .side,
  .conv {
    display: grid;
    min-height: 0;
    border-radius: 18px;
    background: rgba(14, 15, 21, 0.72);
    border: 1px solid var(--line);
  }
  .side {
    grid-template-rows: auto 1fr;
    gap: 8px;
    padding: 10px;
  }
  .srch {
    width: 100%;
  }
  ul {
    display: grid;
    align-content: start;
    gap: 2px;
    margin: 0;
    padding: 0;
    list-style: none;
    overflow-y: auto;
  }
  .fr {
    display: flex;
    gap: 10px;
    align-items: center;
    width: 100%;
    padding: 7px 8px;
    border-radius: 12px;
    text-align: left;
  }
  .fr:hover {
    background: rgba(255, 255, 255, 0.05);
  }
  .fr.on {
    background: color-mix(in srgb, var(--ac) 18%, transparent);
  }
  .t {
    flex: 1;
    display: grid;
    min-width: 0;
    line-height: 1.25;
  }
  .t b {
    font-size: 13.5px;
  }
  .t small {
    font-size: 11.5px;
    color: var(--ink-2);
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
  .conv {
    grid-template-rows: auto 1fr auto;
  }
  header {
    display: flex;
    gap: 12px;
    align-items: center;
    padding: 10px 12px;
    border-bottom: 1px solid var(--line);
  }
  .acts {
    display: flex;
    gap: 6px;
    align-items: center;
    flex-wrap: wrap;
    justify-content: flex-end;
  }
  .ibtn {
    display: grid;
    place-items: center;
    width: 34px;
    height: 34px;
    border-radius: 10px;
    color: var(--ink-2);
  }
  .ibtn:hover {
    background: rgba(255, 255, 255, 0.07);
    color: var(--ink);
  }
  .msgs {
    display: flex;
    flex-direction: column;
    gap: 6px;
    padding: 12px 14px;
    overflow-y: auto;
    min-height: 0;
  }
  .msg {
    max-width: 72%;
    align-self: flex-start;
    padding: 8px 11px;
    border-radius: 14px 14px 14px 4px;
    background: rgba(255, 255, 255, 0.07);
    font-size: 13.5px;
    line-height: 1.4;
  }
  .msg.mine {
    align-self: flex-end;
    border-radius: 14px 14px 4px 14px;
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
    gap: 8px;
    padding: 10px;
    border-top: 1px solid var(--line);
  }
  textarea {
    flex: 1;
    resize: none;
    min-height: 38px;
    max-height: 110px;
    padding: 9px 11px;
    border-radius: 12px;
    color: var(--ink);
    font: inherit;
    font-size: 13.5px;
    background: rgba(255, 255, 255, 0.05);
    border: 1px solid var(--line);
  }
  .empty {
    margin: auto;
    padding: 24px;
    text-align: center;
  }
  .small {
    font-size: 12px;
  }
  .pad {
    padding: 8px;
  }
  @media (max-width: 760px) {
    .cp {
      grid-template-columns: 1fr;
      height: auto;
    }
    .side {
      max-height: 220px;
    }
    .conv {
      min-height: 420px;
    }
  }
</style>
