<script lang="ts">
  // Приглашение от друга (ТЗ §4.5): всплывающая карточка на 30 с со звуком уведомления.
  // Полоса времени — CSS-анимация (transform), таймер один и снимается при ответе.
  import Icon from '../icons/Icon.svelte';
  import Avatar from '../components/Avatar.svelte';
  import { app } from '../state/app.svelte';
  import { toasts } from '../state/toasts.svelte';
  import { call, type Invite } from '../bridge';
  import { sfx } from '../sound/audio';

  let { invite }: { invite: Invite } = $props();
  const left = $derived(Math.max(0, invite.expiresAt - Date.now()));
  const has = $derived(app.library.some((i) => i.packId === invite.packId));
  let btn: HTMLButtonElement;

  $effect(() => {
    const id = invite.id;
    const t = setTimeout(() => {
      app.dropInvite(id);
      toasts.show({ title: `Приглашение от ${invite.from.nick} истекло`, text: 'Можно присоединиться из «Друзей», пока он в игре.', icon: 'clock' });
    }, left);
    btn?.focus({ preventScroll: true });
    return () => clearTimeout(t);
  });

  async function answer(accept: boolean) {
    app.dropInvite(invite.id);
    await call('invite_answer', { id: invite.id, accept });
    if (!accept) return sfx('back');
    sfx('select');
    // Вход в мир друга — через VORDA Link с linkHost = id друга (BRIDGE 1.6, гостевой тикет)
    if (has) void app.joinFriend(invite.from);
    else {
      toasts.show({ title: `Ставим ${invite.packName}`, text: 'После установки сразу зайдём к другу.', icon: 'download' });
      app.installThenJoin(invite.packId, invite.packName, invite.from);
    }
  }
  function key(e: KeyboardEvent) {
    if (e.key === 'Escape') {
      e.stopPropagation();
      void answer(false);
    }
  }
</script>

<div class="inv panel" role="alertdialog" aria-labelledby="inv-t" aria-describedby="inv-d" tabindex="-1" onkeydown={key}>
  <div class="row">
    <Avatar id={invite.from.avatar} size={48} ring="ok" />
    <div class="t">
      <b id="inv-t">{invite.from.nick} зовёт играть</b>
      <span id="inv-d">{invite.packName}{invite.world ? ` · мир «${invite.world}»` : ''}{has ? '' : ' · сборку поставим'}</span>
    </div>
  </div>
  <div class="acts">
    <button bind:this={btn} class="btn primary fx" onclick={() => answer(true)}><Icon name="play" size={16} />{has ? 'Присоединиться' : 'Поставить и зайти'}</button>
    <button class="btn fx" onclick={() => answer(false)}>Не сейчас <span class="kbd">Esc</span></button>
  </div>
  <span class="timer" style:animation-duration="{left}ms" aria-hidden="true"></span>
</div>

<style>
  .inv {
    position: fixed;
    z-index: var(--z-toast);
    right: 20px;
    bottom: 64px;
    width: 380px;
    padding: 16px;
    display: grid;
    gap: 14px;
    border-color: var(--ac-line);
    box-shadow:
      0 30px 80px rgba(0, 0, 0, 0.6),
      0 0 0 1px var(--ac-line);
    overflow: hidden;
    animation: inv var(--t-panel) var(--ease-in) both;
  }
  .row {
    display: flex;
    gap: 12px;
    align-items: center;
  }
  .t {
    display: grid;
    gap: 2px;
  }
  .t span {
    font-size: 13px;
    color: var(--ink-3);
  }
  .acts {
    display: flex;
    gap: 8px;
  }
  .acts .btn:first-child {
    flex: 1;
  }
  .timer {
    position: absolute;
    left: 0;
    right: 0;
    bottom: 0;
    height: 3px;
    background: var(--ac);
    transform-origin: left;
    animation: drain linear both;
  }
  @keyframes drain {
    from {
      transform: scaleX(1);
    }
    to {
      transform: scaleX(0);
    }
  }
  @keyframes inv {
    from {
      opacity: 0;
      transform: translateY(24px) scale(0.96);
    }
    to {
      opacity: 1;
      transform: none;
    }
  }
</style>
