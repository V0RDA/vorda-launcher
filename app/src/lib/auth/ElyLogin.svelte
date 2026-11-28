<script lang="ts">
  // Вход Ely.by: ник или почта + пароль; если включена 2FA — поле кода из приложения-аутентификатора.
  // Пароль уходит только на authserver.ely.by и не сохраняется: лаунчер хранит лишь ключ сессии (под DPAPI).
  import { untrack } from 'svelte';
  import Icon from '../icons/Icon.svelte';
  import BrandMark from './BrandMark.svelte';
  import SkinHead from './SkinHead.svelte';
  import { call, type GameAccount } from '../bridge';
  import { ELY, cleanTotp, elyProblem } from '../logic/gameAuth';
  import { sfx } from '../sound/audio';

  let { ondone, oncancel, relogin = '' }: { ondone: (a: GameAccount) => void; oncancel: () => void; relogin?: string } = $props();

  let login = $state(untrack(() => relogin));
  let password = $state('');
  let totp = $state('');
  let needTotp = $state(false);
  let show = $state(false);
  let busy = $state(false);
  let error = $state<string | null>(null);
  let done = $state<GameAccount | null>(null);
  let totpInput = $state<HTMLInputElement>();

  const problem = $derived(elyProblem(login, password));
  const ready = $derived(!problem && (!needTotp || cleanTotp(totp).length >= 6));

  async function submit(e: Event) {
    e.preventDefault();
    if (!ready || busy) return;
    busy = true;
    error = null;
    try {
      const r = await call('game_account_elyby_login', { login: login.trim(), password, totp: needTotp ? cleanTotp(totp) : undefined });
      if (r.ok) {
        password = '';
        totp = '';
        sfx('ready');
        done = r.account;
        setTimeout(() => done && ondone(done), 1100);
      } else if (r.code === 'totp') {
        needTotp = true;
        error = needTotp && totp ? r.error : null;
        queueMicrotask(() => totpInput?.focus());
      } else {
        sfx('error');
        error = r.error;
        if (needTotp) totp = '';
      }
    } catch (err) {
      error = err instanceof Error ? err.message : String(err);
    } finally {
      busy = false;
    }
  }
</script>

<section class="ely" aria-live="polite">
  <header>
    <BrandMark brand="elyby" size={26} />
    <h3>Вход через Ely.by</h3>
    <button class="ibtn fx tight" onclick={oncancel} aria-label="Закрыть вход Ely.by" title="Отмена"><Icon name="x" size={16} /></button>
  </header>

  {#if done}
    <div class="center">
      <SkinHead url={done.skinUrl} name={done.name} size={72} ring="ok" />
      <p><b>Готово, {done.name}!</b></p>
      <p class="muted">{done.skinUrl ? 'Скин Ely.by подтянулся — его увидят на серверах с Ely.by.' : 'Аккаунт подключён. Скин можно выбрать в каталоге Ely.by.'}</p>
    </div>
  {:else}
    <form onsubmit={submit} class="form">
      <label class="fld">
        <span>Ник или почта Ely.by</span>
        <input class="input" bind:value={login} autocomplete="username" maxlength="254" placeholder="Steve или steve@mail.ru" disabled={busy} data-autofocus />
      </label>
      <label class="fld">
        <span>Пароль</span>
        <span class="pw">
          <input class="input" type={show ? 'text' : 'password'} bind:value={password} autocomplete="current-password" maxlength="256" disabled={busy} />
          <button type="button" class="eye fx tight" onclick={() => (show = !show)} aria-label={show ? 'Скрыть пароль' : 'Показать пароль'}><Icon name="eye" size={16} /></button>
        </span>
      </label>
      {#if needTotp}
        <label class="fld totp">
          <span>Код двухфакторной защиты</span>
          <input
            class="input mono"
            bind:this={totpInput}
            value={totp}
            oninput={(e) => (totp = cleanTotp(e.currentTarget.value))}
            inputmode="numeric"
            autocomplete="one-time-code"
            placeholder="123456"
            maxlength="8"
            disabled={busy}
          />
          <small>6 цифр из приложения-аутентификатора</small>
        </label>
      {/if}
      {#if error}<p class="err" role="alert"><Icon name="alert" size={16} />{error}</p>{/if}
      <div class="row">
        <button type="button" class="link fx tight" onclick={() => call('open_url', { url: ELY.register })}>Нет аккаунта? Регистрация</button>
        <button type="button" class="link fx tight" onclick={() => call('open_url', { url: ELY.forgot })}>Забыл пароль</button>
        <span class="grow"></span>
        <button type="submit" class="btn primary fx" disabled={!ready || busy}>
          {#if busy}<span class="spin"></span>Входим…{:else}Войти{/if}
        </button>
      </div>
      <p class="note muted"><Icon name="lock" size={14} />Пароль уходит только на сервер Ely.by и не сохраняется в лаунчере.</p>
    </form>
  {/if}
</section>

<style>
  .ely {
    display: grid;
    gap: 16px;
    padding: 18px;
    border-radius: var(--r3);
    background: linear-gradient(160deg, rgba(32, 126, 92, 0.14), transparent 55%), rgba(255, 255, 255, 0.035);
    border: 1px solid var(--line);
    animation: pop var(--t-el) var(--ease-in) both;
  }
  header {
    display: flex;
    align-items: center;
    gap: 10px;
  }
  h3 {
    flex: 1;
    margin: 0;
    font-size: 16px;
  }
  .form {
    display: grid;
    gap: 12px;
  }
  .fld {
    display: grid;
    gap: 6px;
  }
  .fld > span:first-child {
    font-size: 12px;
    font-weight: 700;
    color: var(--ink-3);
  }
  .fld small {
    font-size: 12px;
    color: var(--ink-3);
  }
  .totp {
    animation: pop var(--t-el) var(--ease-in) both;
  }
  .totp .input {
    font-size: 22px;
    letter-spacing: 0.3em;
    max-width: 220px;
  }
  .pw {
    position: relative;
    display: block;
  }
  .pw .input {
    width: 100%;
    padding-right: 40px;
  }
  .eye {
    position: absolute;
    right: 6px;
    top: 50%;
    translate: 0 -50%;
    padding: 6px;
    border-radius: var(--r1);
    color: var(--ink-3);
  }
  .err {
    display: flex;
    gap: 8px;
    align-items: flex-start;
    margin: 0;
    padding: 10px 12px;
    border-radius: var(--r1);
    background: var(--bad-soft);
    color: #ffb4b4;
    font-size: 13px;
  }
  .row {
    display: flex;
    flex-wrap: wrap;
    gap: 12px;
    align-items: center;
  }
  .grow {
    flex: 1;
  }
  .link {
    font-size: 12.5px;
    font-weight: 700;
    color: #7fd6b2;
  }
  .note {
    display: flex;
    gap: 6px;
    align-items: center;
    margin: 0;
    font-size: 11.5px;
  }
  .center {
    display: grid;
    justify-items: center;
    gap: 10px;
    padding: 18px 0;
    text-align: center;
    animation: pop 0.4s var(--ease-in) both;
  }
  .center p {
    margin: 0;
  }
  .spin {
    width: 14px;
    height: 14px;
    border-radius: 50%;
    border: 2px solid currentColor;
    border-top-color: transparent;
    animation: spin 0.8s linear infinite;
  }
</style>
