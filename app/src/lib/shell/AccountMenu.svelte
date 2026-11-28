<script lang="ts">
  // Меню аватара (ТЗ §4): Профиль, Мастерская, сменить игровой аккаунт, выйти.
  import Icon from '../icons/Icon.svelte';
  import Avatar from '../components/Avatar.svelte';
  import { me } from '../state/me.svelte';
  import SkinHead from '../auth/SkinHead.svelte';
  import { KIND_LABEL } from '../logic/gameAuth';
  import { ui } from '../state/ui.svelte';
  import { app } from '../state/app.svelte';
  import { go } from '../state/router.svelte';
  import { call } from '../bridge';
  import { sfx } from '../sound/audio';

  let menu: HTMLElement;
  $effect(() => {
    menu.querySelector<HTMLElement>('[role=menuitem], [role=menuitemradio]')?.focus();
  });
  function to(r: Parameters<typeof go>[0]) {
    ui.overlay = null;
    go(r);
  }
  async function pickGame(id: string) {
    app.gameAccounts = await call('game_account_select', { id });
    sfx('select');
  }
  function key(e: KeyboardEvent) {
    if (e.key !== 'ArrowDown' && e.key !== 'ArrowUp') return;
    e.preventDefault();
    const items = [...menu.querySelectorAll<HTMLElement>('[role=menuitem], [role=menuitemradio]')];
    const i = items.indexOf(document.activeElement as HTMLElement);
    items[(i + (e.key === 'ArrowDown' ? 1 : -1) + items.length) % items.length]?.focus();
    sfx('move');
  }
</script>

<div class="veil" onpointerdown={() => ui.close()} aria-hidden="true"></div>
<div class="menu panel" role="menu" aria-label="Меню профиля" tabindex="-1" bind:this={menu} onkeydown={key}>
  <div class="me">
    <Avatar id={me.avatar} src={me.avatarUrl} size={44} />
    <div><b>{app.account?.nick}</b><span class="muted">{app.account?.email}</span></div>
  </div>
  <button class="mi fx tight" role="menuitem" onclick={() => to({ name: 'profile' })}><Icon name="user" size={18} />Профиль</button>
  <button class="mi fx tight" role="menuitem" onclick={() => to({ name: 'workshop' })}><Icon name="shirt" size={18} />Мастерская</button>
  <button class="mi fx tight" role="menuitem" onclick={() => to({ name: 'settings' })}><Icon name="settings" size={18} />Настройки</button>

  <div class="sep"></div>
  <div class="lbl hd">Играть как</div>
  {#each app.gameAccounts as a (a.id)}
    <button class="mi fx tight" role="menuitemradio" aria-checked={a.active} onclick={() => pickGame(a.id)}>
      <SkinHead url={a.skinUrl} name={a.name} size={22} ring={a.stale ? 'warn' : null} />
      <span class="an">{a.name}<small>{a.stale ? 'Войди заново' : KIND_LABEL[a.kind]}</small></span>
      {#if a.active}<Icon name="check" size={16} />{/if}
    </button>
  {/each}
  <button class="mi fx tight" role="menuitem" onclick={() => to({ name: 'settings', group: 'account' })}><Icon name="plus" size={18} />Добавить Microsoft или Ely.by</button>

  <div class="sep"></div>
  <button class="mi fx tight bad" role="menuitem" onclick={() => ((ui.overlay = null), app.signOut())}><Icon name="logout" size={18} />Выйти из VORDA</button>
</div>

<style>
  .veil {
    position: fixed;
    inset: 0;
    z-index: var(--z-sheet);
  }
  .menu {
    position: fixed;
    z-index: calc(var(--z-sheet) + 1);
    top: calc(var(--top-h) - 4px);
    right: 100px;
    width: 300px;
    padding: 8px;
    display: grid;
    gap: 2px;
    box-shadow: 0 30px 80px rgba(0, 0, 0, 0.6);
    animation: pop var(--t-el) var(--ease-in) both;
    transform-origin: top right;
  }
  .me {
    display: flex;
    gap: 12px;
    align-items: center;
    padding: 8px 8px 12px;
  }
  .me div {
    display: grid;
    min-width: 0;
  }
  .me span {
    font-size: 12px;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .mi {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 9px 10px;
    border-radius: var(--r1);
    font-weight: 700;
    color: var(--ink-2);
  }
  .mi:hover,
  .mi:focus-visible {
    background: var(--fill);
    color: #fff;
  }
  .mi.bad {
    color: #ff9b9b;
  }
  .an {
    flex: 1;
    display: grid;
    text-align: left;
  }
  .an small {
    font-size: 11px;
    color: var(--ink-3);
    font-weight: 500;
  }
  .sep {
    height: 1px;
    background: var(--line);
    margin: 6px 4px;
  }
  .hd {
    padding: 4px 10px;
  }
</style>
