<script lang="ts">
  // Строка друга (концепт «А · Список»): голова со статусом, ник и занятие, во что играет, действия справа.
  // Правило владельца 04.12: у друга в игре нет «Зайти» — только «Попросить приглашение» (к другу в мир — по приглашению).
  import Icon from '../icons/Icon.svelte';
  import Avatar from '../components/Avatar.svelte';
  import BrandMark from '../auth/BrandMark.svelte';
  import type { Friend } from '../bridge';
  import { packCovers } from '../state/packCovers.svelte';
  import { chat } from '../state/chat.svelte';
  import { friendsHub } from './hub.svelte';
  import { activityText, packOf } from './list';

  let {
    f,
    inParty = false,
    hasParty = false,
    oninvite,
    onask,
    onchat,
    ongift,
    onmenu,
  }: {
    f: Friend;
    inParty?: boolean;
    hasParty?: boolean;
    oninvite: (f: Friend) => void;
    onask: (f: Friend) => void;
    onchat: (f: Friend) => void;
    ongift: (f: Friend) => void;
    onmenu: (f: Friend, el: HTMLElement) => void;
  } = $props();

  const fav = $derived(friendsHub.favs.has(f.id));
  const cover = $derived(f.presence === 'playing' ? packCovers.of(f.packId) : null);
  const asked = $derived(friendsHub.askedRecently(f.id));
  const unread = $derived(chat.unread[f.id] ?? 0);
  const asTitle = (k: 'microsoft' | 'elyby' | 'vorda') => (k === 'microsoft' ? 'лицензия Microsoft' : k === 'elyby' ? 'Ely.by' : 'без лицензии, ник VORDA');
</script>

<div class="frow {f.presence}" role="listitem">
  <Avatar id={f.avatar} src={f.avatarUrl ?? null} user={f.id} size={38} ring={f.presence === 'playing' || f.presence === 'online' ? 'ok' : f.presence === 'away' ? 'warn' : null} />
  <div class="nm">
    <b>
      <span class="nk">{f.nick}</span>
      {#if fav}<Icon name="star" size={12} />{/if}
      {#if f.playingAs && f.playingAs.name.toLowerCase() !== f.nick.toLowerCase()}<span class="pa" title="В Minecraft — {asTitle(f.playingAs.kind)}: {f.playingAs.name}"><BrandMark brand={f.playingAs.kind} size={12} />{f.playingAs.name}</span>{/if}
    </b>
    <span>{f.presence === 'playing' ? (f.joinable ? 'Открыл мир друзьям' : 'В игре') : activityText(f)}</span>
  </div>
  <div class="wh">
    {#if f.presence === 'playing'}
      {#if cover}<img class="cvm" src={cover} alt="" width="30" height="30" loading="lazy" decoding="async" />{:else}<span class="cvm gen" aria-hidden="true"><Icon name="gamepad" size={14} /></span>{/if}
      <span class="pk">{packOf(f)}</span>
    {/if}
  </div>
  <div class="acts">
    <span class="more">
      <button class="ibtn sm" onclick={() => onchat(f)} title="Написать" aria-label="Написать {f.nick}"><Icon name="message" size={16} /></button>
      <button class="ibtn sm" onclick={() => ongift(f)} title="Подарить" aria-label="Подарок для {f.nick}"><Icon name="gift" size={16} /></button>
    </span>
    {#if unread}<button class="ub mono" onclick={() => onchat(f)} title="Новые сообщения" aria-label="Новых сообщений от {f.nick}: {unread}">{unread}</button>{/if}
    {#if f.presence === 'playing'}
      <button class="btn xs glass fx tight" disabled={asked} onclick={() => onask(f)} title="Зайти к другу можно только по его приглашению — он получит запрос и позовёт тебя">
        {#if asked}<Icon name="check" size={13} />Попросили{:else}<Icon name="send" size={13} />Попросить приглашение{/if}
      </button>
    {:else if f.presence !== 'offline'}
      <button class="btn xs glass fx tight" disabled={inParty} onclick={() => oninvite(f)} title={hasParty ? 'Позвать в твою пати' : 'Позвать в одну из твоих сборок — у друга она поставится сама'}>
        {#if inParty}<Icon name="check" size={13} />В пати{:else}<Icon name="plus" size={13} />Позвать{/if}
      </button>
    {/if}
    <button class="ibtn sm" onclick={(e) => onmenu(f, e.currentTarget)} title="Ещё" aria-label="Действия с {f.nick}"><Icon name="more" size={16} /></button>
  </div>
</div>

<style>
  .frow {
    display: grid;
    grid-template-columns: 38px minmax(0, 1fr) minmax(0, 190px) auto;
    gap: 14px;
    align-items: center;
    height: 52px;
    margin: 2px 0;
    padding: 0 6px 0 10px;
    border-radius: 12px;
    transition: background-color var(--t-micro, 0.18s);
  }
  .frow:hover,
  .frow:focus-within {
    background: var(--fill);
  }
  .nm {
    min-width: 0;
  }
  .nm b {
    display: flex;
    align-items: center;
    gap: 6px;
    min-width: 0;
    font-size: 14.5px;
    font-weight: 700;
    line-height: 1.25;
  }
  .nk {
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .nm b :global(svg) {
    flex: none;
    color: #ffb84d;
  }
  .pa {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    font-size: 11.5px;
    font-weight: 600;
    color: var(--ink-3);
    white-space: nowrap;
  }
  .pa :global(svg) {
    color: inherit;
  }
  .nm > span {
    display: block;
    font-size: 12.5px;
    color: var(--ink-3);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .frow.playing .nm > span {
    color: var(--ink-2);
  }
  .frow.away :global(.av) {
    opacity: 0.85;
  }
  .wh {
    display: flex;
    align-items: center;
    gap: 8px;
    min-width: 0;
    font-size: 12.5px;
    color: var(--ink-3);
    white-space: nowrap;
  }
  .cvm {
    flex: none;
    width: 30px;
    height: 30px;
    border-radius: 8px;
    object-fit: cover;
  }
  .cvm.gen {
    display: grid;
    place-items: center;
    background: var(--fill-2);
    color: var(--ink-3);
  }
  .pk {
    overflow: hidden;
    text-overflow: ellipsis;
    color: var(--ink-2);
  }
  .acts {
    display: flex;
    justify-content: flex-end;
    align-items: center;
    gap: 2px;
  }
  .more {
    display: flex;
    gap: 2px;
    opacity: 0;
    transition: opacity var(--t-micro, 0.18s);
  }
  .frow:hover .more,
  .frow:focus-within .more {
    opacity: 1;
  }
  .ibtn.sm {
    width: 32px;
    height: 32px;
  }
  .btn.xs {
    height: 30px;
    padding: 0 11px;
    margin: 0 4px 0 6px;
    gap: 6px;
    font-size: 12.5px;
    font-weight: 700;
    border-radius: 9px;
  }
  .ub {
    min-width: 20px;
    height: 20px;
    padding: 0 6px;
    border: 0;
    border-radius: 99px;
    background: var(--ac);
    color: var(--ac-ink);
    font-size: 11px;
    font-weight: 800;
    cursor: pointer;
  }
</style>
