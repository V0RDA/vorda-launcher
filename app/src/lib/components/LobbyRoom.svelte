<script lang="ts">
  // Комната пати из «Поиска пати» (владелец 29.11: «сразу можно было зайти в пати, видеть игроков, сборку, чат и
  // голосовой канал — сделать логичнее»). После «Вступить» открывается сама; опрос сайта раз в 3 с (lobbies/<id>),
  // сообщения — lobbies/<id>/message, голос — комната лобби (voice.joinLobby).
  import { onDestroy, tick } from 'svelte';
  import Icon from '$lib/icons/Icon.svelte';
  import Avatar from '$lib/components/Avatar.svelte';
  import { call, type LobbyRoom } from '$lib/bridge';
  import { app } from '$lib/state/app.svelte';
  import { toasts } from '$lib/state/toasts.svelte';
  import { go } from '$lib/state/router.svelte';
  import { sfx } from '$lib/sound/audio';
  import { loadVoice } from '$lib/voice/flag';
  import type * as VoiceMod from '$lib/voice/voice.svelte';

  let { id, onleft }: { id: string; onleft: () => void } = $props();
  let room = $state.raw<LobbyRoom | null>(null);
  let text = $state('');
  let sending = $state(false);
  let gone = $state(false);
  let list = $state<HTMLDivElement | null>(null);
  let V = $state.raw<typeof VoiceMod | null>(null);
  void loadVoice?.().then((m) => (V = m));

  const meId = $derived(app.account?.id ?? '');
  const host = $derived(room?.members.find((m) => m.id === room?.ownerId) ?? null);
  const local = $derived(room ? app.library.find((i) => i.name.toLowerCase() === room!.pack.name.toLowerCase()) ?? null : null);
  const inVoice = $derived(!!V && V.voice.inRoom && V.voice.room?.kind === 'lobby');
  const time = (iso: string) => { const d = new Date(iso); return isNaN(+d) ? '' : d.toLocaleTimeString('ru-RU', { hour: '2-digit', minute: '2-digit' }); };

  let lastCount = 0;
  async function load(first = false) {
    try {
      const r = await call('party_lobby_get', { id });
      room = r;
      if (r.messages.length !== lastCount) {
        if (!first && r.messages.length > lastCount && r.messages.at(-1)?.userId !== meId) sfx('notify', true);
        lastCount = r.messages.length;
        await tick();
        list?.scrollTo({ top: list.scrollHeight, behavior: first ? 'instant' : 'smooth' });
      }
    } catch {
      if (!gone) { gone = true; toasts.show({ title: 'Пати закрыто', text: 'Хост распустил пати или вышел из лаунчера.', icon: 'party' }); onleft(); }
    }
  }
  void load(true);
  const timer = setInterval(() => { if (!document.hidden) void load(); }, 3000);
  onDestroy(() => clearInterval(timer));

  async function send(e: SubmitEvent) {
    e.preventDefault();
    const t = text.trim();
    if (!t || sending) return;
    sending = true;
    try { room = await call('party_lobby_say', { id, text: t }); text = ''; lastCount = room.messages.length; await tick(); list?.scrollTo({ top: list.scrollHeight, behavior: 'smooth' }); }
    catch (err) { toasts.error('Не отправилось', err instanceof Error ? err.message : String(err)); }
    finally { sending = false; }
  }
  async function leave() {
    if (inVoice) await V?.voice.leave().catch(() => undefined);
    await call('party_lobby_leave', { id }).catch(() => undefined);
    sfx('back');
    onleft();
  }
  function voice() {
    if (!V) return toasts.show({ title: 'Голосовой скоро', text: 'Голос пати появится в обновлении лаунчера.', icon: 'phone' });
    if (inVoice) return void V.voice.leave();
    void V.voice.joinLobby(id);
  }
  function openPack() {
    if (local) return go({ name: 'instance', slug: local.slug });
    if (room?.pack.projectId && room.pack.source === 'vorda') return go({ name: 'pack', id: room.pack.projectId });
    go({ name: 'packs' });
    toasts.show({ title: `Найди «${room?.pack.name}»`, text: 'Сборки нет в библиотеке — поставь её из каталога, и можно играть вместе.', icon: 'search' });
  }
</script>

<section class="room" aria-label="Пати {room?.title ?? ''}">
  {#if room}
    <header class="top">
      <div class="cover" aria-hidden="true">{#if room.pack.logo}<img src={room.pack.logo} alt="" />{:else}<Icon name="party" size={28} />{/if}</div>
      <div class="tt">
        <span class="lbl">Ты в пати · {room.members.length}/{room.size}</span>
        <b class="disp">{room.title}</b>
        <span class="meta"><Icon name="cube" size={13} />{room.pack.name}{room.pack.minecraft ? ` · ${room.pack.minecraft}` : ''}{room.pack.loader ? ` · ${room.pack.loader}` : ''}{room.pack.mods ? ` · ${room.pack.mods} модов` : ''}</span>
      </div>
      <div class="acts">
        <button class="btn primary fx tight" onclick={openPack}><Icon name={local ? 'play' : 'download'} size={16} />{local ? 'Открыть сборку' : 'Поставить сборку'}</button>
        {#if room.voice}<button class="btn fx tight" class:live={inVoice} onclick={voice} disabled={V?.voice.busy}><Icon name="phone" size={16} />{inVoice ? 'Выйти из голоса' : V?.voice.busy ? 'Подключаемся…' : 'Голос пати'}</button>{/if}
        <button class="btn ghost fx tight" onclick={leave}><Icon name="logout" size={16} />Выйти</button>
      </div>
    </header>
    {#if room.note || room.tags.length}<p class="note">{#each room.tags as t (t)}<span class="tag">{t}</span>{/each}{room.note}</p>{/if}

    <div class="body">
      <ul class="mem" aria-label="Участники">
        {#each room.members as m (m.id)}
          {@const talking = !!V && inVoice && V.voice.speaking[m.id]}
          <li class:talk={talking}>
            <Avatar id={m.avatar as never} user={m.id} size={40} ring={m.id === room.ownerId ? 'ok' : null} />
            <span><b>{m.nick}{m.id === meId ? ' (ты)' : ''}</b><small>{m.id === room.ownerId ? 'Хост · открывает мир' : m.friend ? 'Твой друг' : 'Участник'}{talking ? ' · говорит' : ''}</small></span>
            {#if m.id === room.ownerId}<Icon name="crown" size={14} />{/if}
          </li>
        {/each}
        {#each Array(Math.max(0, room.size - room.members.length)) as _, k (k)}<li class="free"><span class="slot"></span><small>Свободное место</small></li>{/each}
      </ul>

      <div class="chat">
        <div class="msgs" bind:this={list}>
          {#if !room.messages.length}<p class="empty">Напиши первым — например, когда будешь готов. {host ? `${host.nick} откроет мир через VORDA Link, приглашение придёт само.` : ''}</p>{/if}
          {#each room.messages as m (m.id)}
            <div class="msg" class:me={m.userId === meId}><b>{m.nick}</b><span>{m.text}</span><time>{time(m.at)}</time></div>
          {/each}
        </div>
        <form class="say" onsubmit={send}>
          <input class="input" bind:value={text} maxlength="300" placeholder="Сообщение в пати…" aria-label="Сообщение в пати" />
          <button class="btn primary fx tight" disabled={!text.trim() || sending} aria-label="Отправить"><Icon name="send" size={16} /></button>
        </form>
      </div>
    </div>
  {:else}
    <p class="muted loading">Заходим в пати…</p>
  {/if}
</section>

<style>
  .room { display: grid; gap: 12px; margin-bottom: 22px; max-width: 1100px; padding: 16px; border-radius: 22px; background: rgba(14, 15, 21, 0.92); border: 1px solid var(--ac-line); box-shadow: 0 18px 40px -26px var(--ac); animation: rin 0.4s ease both; }
  @keyframes rin { from { opacity: 0; transform: translateY(8px); } }
  .top { display: flex; flex-wrap: wrap; align-items: center; gap: 14px; }
  .cover { display: grid; place-items: center; width: 64px; height: 64px; flex: none; border-radius: 16px; overflow: hidden; background: color-mix(in srgb, var(--ac) 16%, #0b0d14); color: var(--ac); }
  .cover img { width: 100%; height: 100%; object-fit: cover; }
  .tt { display: grid; gap: 3px; min-width: 0; flex: 1; }
  .lbl { font-size: 11.5px; letter-spacing: 0.08em; text-transform: uppercase; color: var(--ac); font-weight: 700; }
  .tt b { font-size: 20px; overflow-wrap: anywhere; }
  .meta { display: flex; align-items: center; gap: 6px; font-size: 13px; color: var(--ink-2); }
  .acts { display: flex; flex-wrap: wrap; gap: 8px; }
  .btn.live { border-color: #5df09a; color: #b9ffd5; background: color-mix(in srgb, #5df09a 14%, transparent); }
  .note { margin: 0; font-size: 13.5px; color: var(--ink-2); display: flex; flex-wrap: wrap; gap: 6px; align-items: center; }
  .tag { padding: 3px 8px; border-radius: 99px; font-size: 11.5px; background: rgba(255, 255, 255, 0.06); color: var(--ink); }
  .body { display: grid; grid-template-columns: 280px 1fr; gap: 12px; min-height: 260px; }
  .mem { list-style: none; margin: 0; padding: 8px; display: grid; gap: 6px; align-content: start; border-radius: 16px; background: rgba(255, 255, 255, 0.025); border: 1px solid rgba(255, 255, 255, 0.06); }
  .mem li { display: flex; align-items: center; gap: 10px; padding: 6px 8px; border-radius: 12px; transition: background 0.2s, box-shadow 0.2s; }
  .mem li span { display: grid; min-width: 0; flex: 1; }
  .mem li b { font-size: 14px; overflow-wrap: anywhere; }
  .mem li small { font-size: 11.5px; color: var(--ink-3, #8a90a0); }
  .mem li.talk { background: color-mix(in srgb, #5df09a 10%, transparent); box-shadow: inset 0 0 0 1px color-mix(in srgb, #5df09a 50%, transparent); }
  .mem li.free { opacity: 0.55; }
  .slot { width: 40px; height: 40px; flex: none; border-radius: 12px; border: 1.5px dashed rgba(255, 255, 255, 0.2); }
  .chat { display: grid; grid-template-rows: 1fr auto; gap: 8px; min-height: 0; border-radius: 16px; background: rgba(255, 255, 255, 0.025); border: 1px solid rgba(255, 255, 255, 0.06); padding: 8px; }
  .msgs { display: grid; gap: 6px; align-content: start; max-height: 300px; overflow-y: auto; padding: 4px; }
  .msg { display: grid; grid-template-columns: auto 1fr auto; gap: 8px; align-items: baseline; padding: 6px 10px; border-radius: 12px; background: rgba(255, 255, 255, 0.04); font-size: 13.5px; }
  .msg.me { background: color-mix(in srgb, var(--ac) 14%, transparent); }
  .msg b { color: var(--ac); font-size: 12.5px; }
  .msg span { overflow-wrap: anywhere; }
  .msg time { font-size: 11px; color: var(--ink-3, #8a90a0); }
  .empty { margin: 8px; color: var(--ink-2); font-size: 13.5px; }
  .say { display: flex; gap: 8px; }
  .say .input { flex: 1; min-width: 0; }
  .loading { margin: 8px; }
  @media (max-width: 820px) { .body { grid-template-columns: 1fr; } }
  @media (prefers-reduced-motion: reduce) { .room { animation: none; } }
</style>
