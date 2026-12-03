<script lang="ts">
  // Чат с другом (state/chat.svelte.ts → /api/messages сайта): переписка пузырями, своё — справа, Enter — отправить,
  // Shift+Enter — новая строка. Пишет только друзьям, до 500 знаков; ссылки показываются текстом и не открываются.
  import Sheet from './Sheet.svelte';
  import Avatar from './Avatar.svelte';
  import Icon from '../icons/Icon.svelte';
  import { CHAT_MAX, isMine } from '../bridge';
  import { chat } from '../state/chat.svelte';
  import { sfx } from '../sound/audio';
  import { packLinkIn } from '../logic/sharedPack';
  import { links } from '../state/links.svelte';
  import { router } from '../state/router.svelte';

  let text = $state('');
  let list = $state<HTMLElement>();
  let input = $state<HTMLTextAreaElement>();
  const peer = $derived(chat.peer!);

  // новое сообщение — вниз, если читатель и так внизу
  let atBottom = true;
  $effect(() => {
    void chat.messages.length;
    const el = list;
    if (!el) return;
    if (atBottom) queueMicrotask(() => el.scrollTo({ top: el.scrollHeight }));
  });
  $effect(() => {
    if (!chat.loading) queueMicrotask(() => input?.focus({ preventScroll: true }));
  });

  const day = (iso: string) => new Date(iso).toLocaleDateString('ru-RU', { day: 'numeric', month: 'long' });
  const time = (iso: string) => new Date(iso).toLocaleTimeString('ru-RU', { hour: '2-digit', minute: '2-digit' });

  async function send() {
    if (await chat.send(text)) text = '';
  }
  function key(e: KeyboardEvent) {
    if (e.key === 'Enter' && !e.shiftKey && !e.isComposing) {
      e.preventDefault();
      void send();
    }
  }
  function close() {
    chat.close();
    sfx('close');
  }
</script>

<Sheet title="Чат" onclose={close} width={420}>
  {#snippet head()}
    <div class="who">
      <Avatar id={peer.avatar} user={peer.id} size={36} ring={peer.presence === 'online' || peer.presence === 'playing' ? 'ok' : null} />
      <span><b>{peer.nick}</b><span class="st">{peer.activity ?? (peer.presence === 'offline' ? 'Не в сети' : 'В сети')}</span></span>
    </div>
  {/snippet}
  <div class="ch">
    <div class="list scroll" bind:this={list} onscroll={() => list && (atBottom = list.scrollHeight - list.scrollTop - list.clientHeight < 40)} aria-live="polite" aria-label="Переписка с {peer.nick}">
      {#if chat.loading}
        <div class="sk" aria-busy="true"><span></span><span class="me"></span><span></span></div>
      {:else if !chat.messages.length}
        <div class="empty"><Icon name="message" size={28} /><b>Напиши первым</b></div>
      {:else}
        {#each chat.messages as m, i (m.id)}
          {#if i === 0 || day(m.createdAt) !== day(chat.messages[i - 1].createdAt)}<div class="day">{day(m.createdAt)}</div>{/if}
          <div class="msg" class:mine={isMine(m, peer.id)}>
            <p>{m.text}</p>
            <!-- 29.11: ссылка на сборку — кнопка, без браузера: окно «Друг поделился сборкой» → поставить и играть -->
            {#if packLinkIn(m.text)}{@const l = packLinkIn(m.text)!}
              <button class="btn sm fx tight open" onclick={() => (l.kind === 'share' ? (links.share = l.code) : router.go({ name: 'pack', id: l.id }))}><Icon name="download" size={14} />Открыть сборку</button>
            {/if}
            <span class="t">{time(m.createdAt)}{#if isMine(m, peer.id)}<Icon name={m.readAt ? 'check' : 'clock'} size={11} />{/if}</span>
          </div>
        {/each}
      {/if}
    </div>
    {#if chat.error}<p class="err" role="alert"><Icon name="alert" size={14} />{chat.error}</p>{/if}
    <form class="in" onsubmit={(e) => (e.preventDefault(), send())}>
      <textarea bind:this={input} class="input" rows="1" placeholder="Сообщение для {peer.nick}" maxlength={CHAT_MAX} bind:value={text} onkeydown={key} aria-label="Сообщение для {peer.nick}"></textarea>
      <button class="btn primary fx sq" disabled={!text.trim() || chat.sending} aria-label="Отправить" title="Отправить (Enter)"><Icon name="send" size={18} /></button>
    </form>
    {#if text.length > CHAT_MAX - 60}<span class="left mono">{CHAT_MAX - text.length}</span>{/if}
  </div>
</Sheet>

<style>
  .who {
    display: flex;
    gap: 10px;
    align-items: center;
    min-width: 0;
  }
  .who > span {
    display: grid;
    min-width: 0;
  }
  .st {
    font-size: 13px;
    color: var(--ink-3);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .ch {
    display: grid;
    grid-template-rows: 1fr auto auto;
    gap: 10px;
    height: 100%;
    min-height: 0;
  }
  .list {
    display: flex;
    flex-direction: column;
    gap: 6px;
    min-height: 0;
    overflow-y: auto;
    padding: 4px 2px 8px;
  }
  .day {
    align-self: center;
    margin: 8px 0 4px;
    font-size: 12px;
    color: var(--ink-4);
  }
  .msg {
    max-width: 82%;
    align-self: flex-start;
    padding: 8px 12px 6px;
    border-radius: 14px 14px 14px 4px;
    background: var(--bg-3);
    box-shadow: inset 0 0 0 1px var(--line);
  }
  .msg.mine {
    align-self: flex-end;
    border-radius: 14px 14px 4px 14px;
    background: var(--ac-soft);
    box-shadow: inset 0 0 0 1px var(--ac-line);
  }
  .msg .open {
    margin: 6px 0 2px;
  }
  .msg p {
    margin: 0;
    white-space: pre-wrap;
    overflow-wrap: anywhere;
    font-size: 15px;
    line-height: 1.4;
  }
  .t {
    display: flex;
    gap: 4px;
    align-items: center;
    justify-content: flex-end;
    margin-top: 2px;
    font-size: 11px;
    color: var(--ink-4);
  }
  .empty {
    margin: auto;
    display: grid;
    justify-items: center;
    gap: 6px;
    text-align: center;
    color: var(--ink-3);
    max-width: 260px;
  }
  .empty b {
    color: var(--ink);
  }
  .err {
    display: flex;
    gap: 6px;
    align-items: center;
    margin: 0;
    color: var(--bad, #ff7a7a);
    font-size: 13px;
  }
  .in {
    display: flex;
    gap: 8px;
    align-items: flex-end;
  }
  .in textarea {
    flex: 1;
    resize: none;
    min-height: 44px;
    max-height: 140px;
    field-sizing: content;
    font: inherit;
  }
  .left {
    justify-self: end;
    font-size: 12px;
    color: var(--ink-3);
  }
  .sk {
    display: grid;
    gap: 10px;
  }
  .sk span {
    width: 60%;
    height: 34px;
    border-radius: 14px;
    background: var(--line);
    animation: sk 1.4s ease-in-out infinite;
  }
  .sk .me {
    justify-self: end;
  }
  @keyframes sk {
    50% {
      opacity: 0.4;
    }
  }
  @media (prefers-reduced-motion: reduce) {
    .sk span {
      animation: none;
    }
  }
</style>
