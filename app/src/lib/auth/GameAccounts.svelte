<script lang="ts">
  // Игровые аккаунты (ТЗ §7.3, WAVE-3 H): три способа — Microsoft (лицензия), Ely.by, VORDA (без лицензии, под ником VORDA).
  // Аккаунтов может быть несколько; активный — тот, которым играем. Офлайн-ники, заведённые раньше, показываются
  // как аккаунт VORDA и не ломаются; если ник не совпадает с ником VORDA — предлагаем переключиться.
  import Icon from '../icons/Icon.svelte';
  import BrandMark from './BrandMark.svelte';
  import SkinHead from './SkinHead.svelte';
  import MicrosoftLogin from './MicrosoftLogin.svelte';
  import ElyLogin from './ElyLogin.svelte';
  import { call, type GameAccount, type GameAuthStatus } from '../bridge';
  import { app } from '../state/app.svelte';
  import { toasts } from '../state/toasts.svelte';
  import { KIND_LABEL, VORDA_HINT, offlineNote, playableNick, vordaAccount } from '../logic/gameAuth';
  import { sfx } from '../sound/audio';

  let { compact = false, ondone }: { compact?: boolean; ondone?: () => void } = $props();

  type Mode = 'list' | 'choose' | 'microsoft' | 'elyby';
  let mode = $state<Mode>(app.gameAccounts.length ? 'list' : 'choose');
  let status = $state<GameAuthStatus>({ microsoftReady: false, elybyReady: true });
  let relogin = $state('');
  const vordaNick = $derived(app.account?.nick ?? null);
  const vordaExisting = $derived(vordaAccount(app.gameAccounts, vordaNick));

  $effect(() => {
    call('game_account_status').then(
      (s) => (status = s),
      () => {},
    );
  });

  async function refresh() {
    app.gameAccounts = await call('game_accounts');
  }

  async function finished(title: string, text: string) {
    await refresh();
    toasts.ok(title, text);
    mode = 'list';
    relogin = '';
    ondone?.();
  }

  /** Играть без лицензии под ником VORDA: уже есть такой аккаунт — выбираем его, нет — добавляем. */
  async function playVorda() {
    if (!playableNick(vordaNick)) return;
    if (vordaExisting) {
      await select(vordaExisting.id);
      mode = 'list';
      ondone?.();
      return;
    }
    await call('game_account_add_offline', { name: vordaNick });
    sfx('ready');
    await finished(`Играем как ${vordaNick}`, 'Аккаунт VORDA выбран для игры. Сменить — в меню аватара.');
  }

  async function select(id: string) {
    app.gameAccounts = await call('game_account_select', { id });
    sfx('select');
  }
  async function remove(a: GameAccount) {
    app.gameAccounts = await call('game_account_remove', { id: a.id });
    toasts.show({ title: `${a.name} убран из лаунчера`, text: a.kind === 'offline' ? 'Миры и сборки на месте.' : 'Вход стёрт с этого ПК. Миры и сборки на месте.', icon: 'user' });
    if (!app.gameAccounts.length) mode = 'choose';
  }
  function reenter(a: GameAccount) {
    relogin = a.kind === 'elyby' ? a.name : '';
    mode = a.kind === 'microsoft' ? 'microsoft' : 'elyby';
  }
</script>

<div class="ga" class:compact>
  {#if mode === 'list'}
    <div class="list" role="radiogroup" aria-label="Игровой аккаунт">
      {#each app.gameAccounts as a (a.id)}
        <div class="acc" class:on={a.active}>
          <button class="pick fx tight" role="radio" aria-checked={a.active} onclick={() => select(a.id)}>
            <span class="face">
              <SkinHead url={a.skinUrl} name={a.name} size={40} ring={a.stale ? 'warn' : a.active ? 'ok' : null} />
              <span class="badge"><BrandMark brand={a.kind === 'offline' ? 'vorda' : a.kind} size={16} /></span>
            </span>
            <span class="nm">
              <b>{a.name}</b>
              <span>
                {#if a.active && !a.stale}<em>Играем этим</em>{' · '}{/if}{a.stale ? 'Вход устарел — войди заново' : a.kind === 'offline' ? offlineNote(a, vordaNick) : KIND_LABEL[a.kind]}
              </span>
            </span>
          </button>
          {#if a.stale}
            <button class="btn sm fx" onclick={() => reenter(a)}><Icon name="refresh" size={14} />Войти</button>
          {:else if a.kind === 'offline' && !vordaExisting && playableNick(vordaNick)}
            <button class="btn sm fx swap" onclick={playVorda} title="Играть под ником аккаунта VORDA: {vordaNick}"><Icon name="swap" size={14} />Ник VORDA</button>
          {/if}
          <button class="ibtn fx tight" onclick={() => remove(a)} aria-label="Убрать аккаунт {a.name}" title="Убрать и стереть вход"><Icon name="trash" size={16} /></button>
        </div>
      {/each}
    </div>
    <button class="add fx" onclick={() => (mode = 'choose')}><Icon name="plus" size={18} />Добавить игровой аккаунт</button>
  {:else if mode === 'choose'}
    <div class="choose">
      <div class="opts">
        <button class="opt fx" onclick={() => (mode = 'microsoft')} disabled={!status.microsoftReady}>
          <BrandMark brand="microsoft" size={28} />
          <span class="txt">
            <b>Лицензия Microsoft {#if !status.microsoftReady}<span class="tag">Скоро</span>{/if}</b>
            <span>{status.microsoftReady ? 'Купленный Minecraft: свой скин и любые серверы, включая лицензионные' : 'Вход Microsoft скоро — VORDA ждёт одобрения Microsoft'}</span>
          </span>
        </button>
        <button class="opt fx" onclick={() => (mode = 'elyby')}>
          <BrandMark brand="elyby" size={28} />
          <span class="txt">
            <b>Ely.by</b>
            <span>Бесплатный аккаунт: свой скин и плащ, их видно на серверах с Ely.by</span>
          </span>
        </button>
        <button class="opt fx fast" onclick={playVorda} disabled={!playableNick(vordaNick)}>
          <BrandMark brand="vorda" size={28} />
          <span class="txt">
            <b>Без лицензии {#if playableNick(vordaNick)}<span class="hl">{vordaNick}</span>{/if}</b>
            <span>{playableNick(vordaNick) ? VORDA_HINT : 'Ник VORDA не подходит для Minecraft (3–16 символов: латиница, цифры, «_») — смени его на сайте или войди через Microsoft или Ely.by'}</span>
          </span>
          {#if playableNick(vordaNick)}<span class="tag ac">{vordaExisting ? 'Выбрать' : 'Быстрее всего'}</span>{/if}
        </button>
      </div>
      {#if app.gameAccounts.length}<button class="btn ghost fx back" onclick={() => (mode = 'list')}><Icon name="back" size={16} />К списку аккаунтов</button>{/if}
    </div>
  {:else if mode === 'microsoft'}
    <MicrosoftLogin
      ondone={(a) => finished(`Лицензия ${a.name} подключена`, 'Аккаунт Microsoft выбран для игры.')}
      oncancel={() => (mode = app.gameAccounts.length ? 'list' : 'choose')}
      vordaNick={playableNick(vordaNick) ? vordaNick : null}
      onvorda={playVorda}
      onely={() => (mode = 'elyby')}
    />
  {:else}
    <ElyLogin {relogin} ondone={(a) => finished(`Ely.by: ${a.name} подключён`, 'Скин Ely.by будет в игре и на серверах с Ely.by.')} oncancel={() => (mode = app.gameAccounts.length ? 'list' : 'choose')} />
  {/if}
</div>

<style>
  .ga {
    display: grid;
    gap: 12px;
  }
  .list {
    display: grid;
    gap: 6px;
  }
  .acc {
    display: flex;
    align-items: center;
    gap: 6px;
    border-radius: var(--r2);
    background: rgba(255, 255, 255, 0.035);
    padding-right: 6px;
    transition: background var(--t-el) var(--ease);
  }
  .acc.on {
    background: var(--ok-soft);
  }
  .pick {
    flex: 1;
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 10px 12px;
    border-radius: var(--r2);
    min-width: 0;
    text-align: left;
  }
  .face {
    position: relative;
    flex: none;
  }
  .badge {
    position: absolute;
    right: -5px;
    bottom: -5px;
    display: grid;
    padding: 2px;
    border-radius: 6px;
    background: var(--bg-2);
  }
  .nm {
    flex: 1;
    display: grid;
    min-width: 0;
  }
  .nm b {
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .nm span {
    font-size: 12px;
    color: var(--ink-3);
  }
  .nm em {
    font-style: normal;
    font-weight: 700;
    color: var(--ok);
  }
  .swap {
    flex: none;
    white-space: nowrap;
  }
  .add {
    display: flex;
    gap: 10px;
    align-items: center;
    justify-content: center;
    padding: 12px;
    border-radius: var(--r2);
    border: 1px dashed var(--line-2);
    color: var(--ink-2);
    font-weight: 700;
  }
  .add:hover {
    background: var(--fill);
    color: #fff;
  }
  .choose {
    display: grid;
    gap: 12px;
  }
  .opts {
    display: grid;
    gap: 8px;
  }
  .opt {
    display: flex;
    gap: 14px;
    align-items: center;
    padding: 16px;
    border-radius: var(--r2);
    background: rgba(255, 255, 255, 0.045);
    border: 1px solid var(--line);
    text-align: left;
    transition:
      background var(--t-el) var(--ease),
      border-color var(--t-el) var(--ease),
      transform var(--t-el) var(--ease);
  }
  .opt:not(:disabled):hover {
    background: rgba(255, 255, 255, 0.08);
    border-color: var(--line-2);
    transform: translateY(-1px);
  }
  .opt.fast:not(:disabled) {
    border-color: color-mix(in srgb, var(--ac) 45%, transparent);
    background: linear-gradient(120deg, var(--ac-soft), rgba(255, 255, 255, 0.04) 60%);
  }
  .opt .tag {
    flex: none;
  }
  .opt:disabled {
    opacity: 0.55;
    cursor: default;
  }
  .txt {
    flex: 1;
    display: grid;
    gap: 3px;
    min-width: 0;
  }
  .txt > b {
    display: flex;
    gap: 8px;
    align-items: center;
    color: #fff;
  }
  .txt > span {
    font-size: 12px;
    line-height: 1.4;
    color: var(--ink-3);
  }
  .hl {
    display: inline;
    color: var(--ac);
  }
  .back {
    justify-self: start;
  }
</style>
