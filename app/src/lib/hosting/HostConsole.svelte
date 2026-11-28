<script lang="ts">
  // Консоль сервера 24/7: последние строки лога Minecraft и ввод команд (без «/»). Лог приходит от агента на ВМ через
  // сайт; пока консоль открыта, лаунчер спрашивает новые строки раз в 2 с (сайт просит агента слать их чаще).
  import { untrack } from 'svelte';
  import Icon from '../icons/Icon.svelte';
  import { call, type ConsoleLine, type HostServer } from '../bridge';
  import { toasts } from '../state/toasts.svelte';
  import { CommandHistory } from './logic';

  let { s }: { s: HostServer } = $props();
  let lines = $state<ConsoleLine[]>([]);
  let last = 0;
  let cmd = $state('');
  let sending = $state(false);
  let failed = $state(false);
  let box: HTMLElement | undefined = $state();
  let input: HTMLInputElement | undefined = $state();
  let stick = true;
  const history = new CommandHistory();
  const QUICK: [string, string][] = [
    ['list', 'Кто в игре'],
    ['time set day', 'Сделать день'],
    ['weather clear', 'Ясная погода'],
    ['save-all', 'Сохранить мир'],
    ['say ', 'Написать всем…'],
    ['op ', 'Дать права (op)…'],
  ];
  const live = $derived(s.state === 'running');

  let pulling = false;
  async function pull() {
    // Один запрос за раз: опрос по таймеру и «спросить сразу после команды» не должны добавить строки дважды.
    if (pulling) return;
    pulling = true;
    const page = await call('hosting_console', { id: untrack(() => s.id), after: last }).catch(() => null);
    pulling = false;
    failed = !page;
    const fresh = page ? page.lines.filter((l) => l.seq > last) : [];
    if (!fresh.length) return;
    last = fresh[fresh.length - 1].seq;
    lines = [...lines, ...fresh].slice(-400);
    if (stick) requestAnimationFrame(() => box && (box.scrollTop = box.scrollHeight));
  }
  $effect(() => {
    void pull();
    const t = setInterval(() => document.visibilityState === 'visible' && void pull(), live ? 2000 : 6000);
    return () => clearInterval(t);
  });
  function scrolled() {
    if (box) stick = box.scrollHeight - box.scrollTop - box.clientHeight < 40;
  }

  async function send(e?: Event) {
    e?.preventDefault();
    const c = cmd.trim();
    if (!c || sending) return;
    sending = true;
    const r = await call('hosting_command', { id: s.id, command: c }).catch((x) => ({ ok: false as const, message: String(x?.message ?? x) }));
    sending = false;
    if (!r.ok) return toasts.error('Команда не отправилась', r.message);
    history.push(c);
    cmd = '';
    stick = true;
    // ответ сервера придёт строками лога; спросим чуть раньше обычного
    setTimeout(() => void pull(), 900);
  }
  function key(e: KeyboardEvent) {
    if (e.key === 'ArrowUp') {
      const v = history.up();
      if (v !== null) ((cmd = v), e.preventDefault());
    } else if (e.key === 'ArrowDown') {
      cmd = history.down();
      e.preventDefault();
    }
  }
  const time = (iso: string) => new Date(iso).toLocaleTimeString('ru-RU');
  const tone = (t: string) => (/\b(ERROR|SEVERE|Exception)\b/.test(t) ? 'bad' : /\bWARN\b/.test(t) ? 'warn' : /\[VORDA\]|\[Консоль\]/.test(t) ? 'ac' : '');
</script>

<div class="hc">
  <div class="log panel" bind:this={box} onscroll={scrolled} role="log" aria-live="polite" aria-label="Консоль сервера">
    {#if !lines.length}
      <p class="empty muted">
        {#if failed}Консоль не загрузилась — проверь интернет.{:else if s.state === 'sleeping'}Сервер спит. Разбуди его — и здесь появится лог Minecraft.{:else if s.state === 'starting'}Сервер запускается — строки появятся, как только Minecraft начнёт писать в лог.{:else}Пока пусто.{/if}
      </p>
    {/if}
    {#each lines as l (l.seq)}
      <div class="ln {tone(l.text)}" title={time(l.at)}>{l.text}</div>
    {/each}
  </div>
  <form class="in" onsubmit={send}>
    <span class="pr mono" aria-hidden="true">/</span>
    <input class="input mono" bind:this={input} bind:value={cmd} onkeydown={key} maxlength="256" disabled={!live} placeholder={live ? 'Команда сервера: list, say Привет, op Ник…  ↑ — прошлые' : 'Команды принимает только сервер в сети'} aria-label="Команда сервера" />
    <button class="btn sm primary fx" disabled={!live || sending || !cmd.trim()}><Icon name="send" size={16} />{sending ? '…' : 'Отправить'}</button>
  </form>
  <div class="quick">
    {#each QUICK as [c, label] (c)}
      <button
        class="chip fx"
        disabled={!live}
        onclick={() => {
          cmd = c;
          if (!c.endsWith(' ')) void send();
          else input?.focus();
        }}>{label}</button>
    {/each}
  </div>
  <p class="muted small">Выключать сервер командой не нужно — нажми «Усыпить»: мир сохранится, и оплата остановится.</p>
</div>

<style>
  .hc {
    display: grid;
    gap: 10px;
  }
  .log {
    height: min(52vh, 460px);
    overflow-y: auto;
    padding: 12px 14px;
    font-family: var(--f-mono);
    font-size: 12.5px;
    line-height: 1.55;
    background: rgba(6, 7, 10, 0.92);
    overscroll-behavior: contain;
  }
  .ln {
    white-space: pre-wrap;
    word-break: break-word;
    color: var(--ink-2);
  }
  .ln.warn {
    color: var(--warn);
  }
  .ln.bad {
    color: #ff9b9b;
  }
  .ln.ac {
    color: var(--ac);
  }
  .empty {
    font-family: var(--f-text);
    font-size: 13px;
  }
  .in {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .pr {
    color: var(--ink-4);
    font-size: 16px;
  }
  .in .input {
    flex: 1;
    height: 38px;
    font-size: 13px;
  }
  .quick {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
  .chip:disabled {
    opacity: 0.45;
  }
  .small {
    font-size: 12.5px;
  }
</style>
