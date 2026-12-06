<script lang="ts">
  // Вход и регистрация (ТЗ §7). Ошибки — человеческим языком и с кнопкой-действием.
  // Отдельный случай: ссылку из письма уже открыли — код не нужен, «просто войди».
  import Icon from '../icons/Icon.svelte';
  import Logo from '../components/Logo.svelte';
  import { call, type AuthErrorCode, type DeviceCode } from '../bridge';
  import { app } from '../state/app.svelte';
  import { sfx } from '../sound/audio';
  import { toasts } from '../state/toasts.svelte';
  import {
    authError,
    canAdvance,
    cleanCode,
    nextStep,
    nickProblem,
    passwordScore,
    prevStep,
    REG_LABEL,
    REG_STEPS,
    stepForError,
    validEmail,
    type AuthAction,
    type HumanError,
    type RegStep,
  } from '../logic/auth';

  type Screen = 'choose' | 'login' | 'device' | 'register';
  let screen = $state<Screen>('choose');
  let busy = $state(false);
  let err = $state<HumanError | null>(null);

  // Вход
  let email = $state('');
  let password = $state('');
  let showPass = $state(false);

  // Регистрация
  let step = $state<RegStep>('email');
  let reg = $state({ email: '', code: '', nick: '', password: '', consent: false, news: false });
  let resendIn = $state(0);
  let resendTimer: ReturnType<typeof setInterval> | null = null;

  // Вход через сайт
  let device = $state<DeviceCode | null>(null);
  let pollTimer: ReturnType<typeof setInterval> | null = null;

  function to(s: Screen) {
    err = null;
    screen = s;
    sfx('page');
    if (s !== 'device') stopPoll();
  }
  // Ядро отвечает строкой с причиной («не находится адрес… Код ошибки: DNS») — показываем её, а не общее «проверь интернет».
  // 06.12: call() бросает BridgeError, а не строку — раньше здесь всегда было undefined, и любая причина становилась «Нет связи».
  const coreText = (e: unknown) => {
    const t = typeof e === 'string' ? e : e instanceof Error ? e.message : '';
    return t && t.length < 400 && t !== 'Что-то пошло не так.' ? t : undefined;
  };
  function fail(code: AuthErrorCode, retryAfter?: number, message?: string) {
    err = authError(code, retryAfter);
    // Ядро присылает готовый русский текст — он точнее общего, кнопка-действие остаётся нашей
    if (message) err = { ...err, text: message };
    sfx('error');
  }

  async function login(e?: Event) {
    e?.preventDefault();
    if (!validEmail(email)) return fail('email_invalid');
    busy = true;
    err = null;
    try {
      const r = await call('auth_login', { email: email.trim(), password });
      if (r.ok) {
        sfx('ready');
        app.account = r.account;
        await app.afterLogin();
      } else fail(r.code, r.retryAfter, r.message);
    } catch (e) {
      fail('offline', undefined, coreText(e));
    } finally {
      busy = false;
    }
  }

  async function startDevice() {
    to('device');
    try {
      device = await call('auth_device_start');
      pollTimer = setInterval(poll, device.interval * 1000);
    } catch (e) {
      fail('offline', undefined, coreText(e));
    }
  }
  async function poll() {
    const r = await call('auth_device_poll').catch(() => null);
    if (!r) return;
    if (r.state === 'done') {
      stopPoll();
      sfx('ready');
      app.account = r.account;
      await app.afterLogin();
    } else if (r.state === 'expired') {
      stopPoll();
      fail('code_expired');
    }
  }
  function stopPoll() {
    if (pollTimer) clearInterval(pollTimer);
    pollTimer = null;
  }
  $effect(() => () => {
    stopPoll();
    if (resendTimer) clearInterval(resendTimer);
  });

  function startResendTimer() {
    resendIn = 60;
    if (resendTimer) clearInterval(resendTimer);
    resendTimer = setInterval(() => {
      if (--resendIn <= 0 && resendTimer) {
        clearInterval(resendTimer);
        resendTimer = null;
      }
    }, 1000);
  }

  async function regNext(e?: Event) {
    e?.preventDefault();
    if (!canAdvance(step, reg)) return;
    busy = true;
    err = null;
    try {
      if (step === 'consent') {
        // Почта, ник, пароль и согласие уходят разом — сайт присылает код (BRIDGE §11)
        const r = await call('auth_register_start', { email: reg.email.trim(), nick: reg.nick, password: reg.password, consent: reg.consent });
        if (!r.ok) {
          const back = stepForError(r.code);
          if (back) step = back;
          return fail(r.code, r.retryAfter, r.message);
        }
        startResendTimer();
      } else if (step === 'code') {
        const r = await call('auth_register_confirm', { email: reg.email.trim(), code: reg.code });
        if (!r.ok) {
          if (r.code === 'link_already_used') email = reg.email.trim();
          return fail(r.code, r.retryAfter, r.message);
        }
        sfx('ready');
        app.account = r.account;
        await app.afterLogin();
        return;
      }
      step = nextStep(step);
      sfx('select');
    } catch (e) {
      fail('offline', undefined, coreText(e));
    } finally {
      busy = false;
    }
  }

  async function act(a: AuthAction) {
    switch (a) {
      case 'resend':
        await call('auth_register_resend', { email: reg.email.trim() });
        startResendTimer();
        reg.code = '';
        err = null;
        toasts.ok('Новый код отправлен', `Проверь ${reg.email}, папку «Спам» тоже.`);
        break;
      case 'reset_password':
        await call('open_url', { url: await call('auth_reset_link') });
        break;
      case 'to_login':
        email = email || reg.email;
        to('login');
        break;
      case 'to_register':
        reg.email = email;
        step = 'email';
        to('register');
        break;
      case 'edit_email':
        err = null;
        if (screen === 'register') step = 'email';
        break;
      case 'device_login':
        void startDevice();
        break;
      case 'retry':
        err = null;
        if (screen === 'login') void login();
        else void regNext();
        break;
    }
  }

  const nickErr = $derived(nickProblem(reg.nick));
  const score = $derived(passwordScore(reg.password));
  const scoreLabel = ['Слишком короткий', 'Слабый', 'Нормальный', 'Надёжный'];
</script>

<div class="auth">
  <div class="card panel">
    <div class="brand">
      <Logo size={40} assemble />
      <div>
        <div class="disp wm">VORDA</div>
        <div class="muted small">Лаунчер Minecraft со сборками, мирами и друзьями</div>
      </div>
    </div>

    {#if screen === 'choose'}
      <div class="stack">
        <h1 class="disp">Войди, чтобы играть</h1>
        <p class="muted">Лицензия Minecraft не обязательна.</p>
        <button class="btn big primary fx" onclick={() => to('login')} data-autofocus><Icon name="user" />У меня есть аккаунт</button>
        <button class="btn big fx" onclick={() => ((step = 'email'), to('register'))}><Icon name="userPlus" />Создать аккаунт</button>
        <button class="link fx tight" onclick={startDevice}><Icon name="globe" size={16} />Войти через сайт playvorda.ru</button>
      </div>
    {:else if screen === 'login'}
      <form class="stack" onsubmit={login} novalidate>
        <button type="button" class="back fx tight" onclick={() => to('choose')}><Icon name="back" size={16} />Назад</button>
        <h1 class="disp">Вход</h1>
        <label class="fld">
          <span>Почта</span>
          <input class="input" class:bad={err?.title.includes('Почта')} type="email" autocomplete="email" bind:value={email} placeholder="name@mail.ru" />
        </label>
        <label class="fld">
          <span>Пароль</span>
          <span class="pw">
            <input class="input" type={showPass ? 'text' : 'password'} autocomplete="current-password" bind:value={password} />
            <button type="button" class="ibtn" onclick={() => (showPass = !showPass)} aria-label={showPass ? 'Скрыть пароль' : 'Показать пароль'}><Icon name="eye" size={18} /></button>
          </span>
        </label>
        {@render errBox()}
        <button class="btn big primary fx" type="submit" disabled={busy || !email || !password}>{#if busy}<span class="spin"></span>Входим…{:else}Войти{/if}</button>
        <div class="row2">
          <button type="button" class="link fx tight" onclick={() => act('reset_password')}>Забыли пароль?</button>
          <button type="button" class="link fx tight" onclick={startDevice}><Icon name="globe" size={16} />Войти через сайт</button>
        </div>
      </form>
    {:else if screen === 'device'}
      <div class="stack">
        <button type="button" class="back fx tight" onclick={() => to('choose')}><Icon name="back" size={16} />Назад</button>
        <h1 class="disp">Вход через сайт</h1>
        <ol class="steps">
          <li>Открой <b>{device?.verifyUrl ?? 'playvorda.ru/link'}</b> в браузере, где ты уже вошёл.</li>
          <li>Введи код.</li>
        </ol>
        <div class="code mono" aria-live="polite">{device?.userCode ?? '••••-••••'}</div>
        <div class="row2">
          <button class="btn fx" onclick={() => device && call('open_url', { url: device.verifyUrl })}><Icon name="external" size={16} />Открыть сайт</button>
          <button class="btn fx" onclick={() => device && navigator.clipboard?.writeText(device.userCode).then(() => (sfx('copy'), toasts.ok('Код скопирован')))}><Icon name="copy" size={16} />Скопировать код</button>
        </div>
        {#if !err}<p class="wait muted"><span class="spin"></span>Ждём подтверждения на сайте…</p>{/if}
        {@render errBox()}
      </div>
    {:else}
      <form class="stack" onsubmit={regNext} novalidate>
        <button
          type="button"
          class="back fx tight"
          onclick={() => {
            const p = prevStep(step);
            err = null;
            if (p) step = p;
            else to('choose');
          }}><Icon name="back" size={16} />Назад</button
        >
        <h1 class="disp">Создание аккаунта</h1>
        <div class="prog" aria-label="Шаг {REG_STEPS.indexOf(step) + 1} из {REG_STEPS.length}: {REG_LABEL[step]}">
          {#each REG_STEPS as s, i (s)}
            <span class="ps" class:done={REG_STEPS.indexOf(step) > i} class:on={s === step}><i></i>{REG_LABEL[s]}</span>
          {/each}
        </div>

        {#if step === 'email'}
          <label class="fld">
            <span>Почта</span>
            <input class="input" type="email" autocomplete="email" bind:value={reg.email} placeholder="name@mail.ru" data-autofocus />
          </label>
        {:else if step === 'code'}
          <p class="muted">Письмо ушло на <b class="ink">{reg.email}</b>.</p>
          <label class="fld">
            <span>Код из письма</span>
            <input class="input mono codein" inputmode="numeric" autocomplete="one-time-code" value={reg.code} oninput={(e) => (reg.code = cleanCode(e.currentTarget.value))} placeholder="000000" />
          </label>
          <div class="row2">
            <button type="button" class="link fx tight" disabled={resendIn > 0} onclick={() => act('resend')}>{resendIn > 0 ? `Отправить ещё раз через ${resendIn} с` : 'Отправить код ещё раз'}</button>
            <button type="button" class="link fx tight" onclick={() => act('edit_email')}>Другая почта</button>
          </div>
        {:else if step === 'nick'}
          <label class="fld">
            <span>Ник</span>
            <input class="input" class:bad={!!nickErr} autocomplete="username" maxlength="16" bind:value={reg.nick} placeholder="Steve_2026" />
            <small class:bad={!!nickErr}>{nickErr ?? '3–16 символов: латиница, цифры и «_»'}</small>
          </label>
        {:else if step === 'password'}
          <label class="fld">
            <span>Пароль</span>
            <span class="pw">
              <input class="input" type={showPass ? 'text' : 'password'} autocomplete="new-password" bind:value={reg.password} />
              <button type="button" class="ibtn" onclick={() => (showPass = !showPass)} aria-label={showPass ? 'Скрыть пароль' : 'Показать пароль'}><Icon name="eye" size={18} /></button>
            </span>
            <span class="meter s{score}"><i></i><i></i><i></i></span>
            <small>{reg.password ? scoreLabel[score] : 'Минимум 8 символов, буквы и цифры'}</small>
          </label>
        {:else if step === 'consent'}
          <label class="check fx tight">
            <input type="checkbox" bind:checked={reg.consent} />
            <span>Согласен на обработку персональных данных по 152-ФЗ и с <a href="https://playvorda.ru/terms" onclick={(e) => (e.preventDefault(), call('open_url', { url: 'https://playvorda.ru/terms' }))}>правилами VORDA</a></span>
          </label>
          <label class="check fx tight">
            <input type="checkbox" bind:checked={reg.news} />
            <span>Присылать новости о сборках (можно отключить)</span>
          </label>
        {/if}

        {@render errBox()}
        <button class="btn big primary fx" type="submit" disabled={busy || !canAdvance(step, reg)}>
          {#if busy}<span class="spin"></span>Секунду…{:else if step === 'consent'}Получить код на почту{:else if step === 'code'}Создать аккаунт{:else}Дальше{/if}
        </button>
      </form>
    {/if}
  </div>
  <p class="foot muted">Нужна помощь? <a href="https://playvorda.ru/support" onclick={(e) => (e.preventDefault(), call('open_url', { url: 'https://playvorda.ru/support' }))}>Поддержка VORDA</a></p>
</div>

{#snippet errBox()}
  {#if err}
    <div class="err" role="alert">
      <Icon name="alert" size={18} />
      <div>
        <b>{err.title}</b>
        <span>{err.text}</span>
        {#if err.action}<button type="button" class="btn sm fx tight" onclick={() => act(err!.action!.id)}>{err.action.label}</button>{/if}
      </div>
    </div>
  {/if}
{/snippet}

<style>
  .auth {
    position: relative;
    z-index: var(--z-page);
    height: 100%;
    display: grid;
    place-items: center;
    align-content: center;
    gap: 16px;
    padding: 24px;
    user-select: text;
  }
  .card {
    width: min(460px, 100%);
    padding: 28px;
    border-radius: var(--r3);
    background: rgba(11, 12, 17, 0.9);
    box-shadow: 0 40px 100px rgba(0, 0, 0, 0.6);
    animation: up var(--t-panel) var(--ease-in) both;
  }
  .brand {
    display: flex;
    align-items: center;
    gap: 14px;
    margin-bottom: 22px;
  }
  .wm {
    font-size: 18px;
    font-weight: 800;
    letter-spacing: 0.12em;
  }
  .small {
    font-size: 12px;
  }
  .stack {
    display: grid;
    gap: 12px;
    animation: fadeIn var(--t-el) both;
  }
  h1 {
    font-size: 24px;
    font-weight: 700;
  }
  .ink {
    color: #fff;
  }
  .back {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    justify-self: start;
    padding: 4px 6px;
    margin-left: -6px;
    border-radius: 6px;
    color: var(--ink-3);
    font-weight: 700;
    font-size: 13px;
  }
  .back:hover {
    color: #fff;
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
  .fld small.bad {
    color: #ff9b9b;
  }
  .pw {
    position: relative;
  }
  .pw .ibtn {
    position: absolute;
    right: 2px;
    top: 2px;
  }
  .codein {
    font-size: 24px;
    letter-spacing: 0.4em;
    height: 56px;
    text-align: center;
  }
  .link {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    padding: 6px 8px;
    border-radius: 6px;
    color: var(--ac);
    font-weight: 700;
    font-size: 13px;
    justify-self: center;
  }
  .link:disabled {
    color: var(--ink-4);
  }
  .row2 {
    display: flex;
    justify-content: space-between;
    gap: 8px;
    flex-wrap: wrap;
  }
  .steps {
    margin: 0;
    padding-left: 20px;
    display: grid;
    gap: 6px;
    color: var(--ink-2);
  }
  .code {
    padding: 16px;
    border-radius: var(--r2);
    background: var(--ac-soft);
    color: var(--ac);
    font-size: 32px;
    font-weight: 700;
    text-align: center;
    letter-spacing: 0.12em;
  }
  .wait {
    display: flex;
    align-items: center;
    gap: 10px;
    justify-content: center;
  }
  .prog {
    display: flex;
    gap: 4px;
  }
  .ps {
    flex: 1;
    display: grid;
    gap: 6px;
    font-size: 10px;
    font-weight: 700;
    color: var(--ink-4);
  }
  .ps i {
    height: 3px;
    border-radius: 2px;
    background: var(--fill-2);
  }
  .ps.done i,
  .ps.on i {
    background: var(--ac);
  }
  .ps.on {
    color: #fff;
  }
  .meter {
    display: flex;
    gap: 4px;
  }
  .meter i {
    flex: 1;
    height: 4px;
    border-radius: 2px;
    background: var(--fill-2);
  }
  .meter.s1 i:nth-child(1) {
    background: var(--bad);
  }
  .meter.s2 i:nth-child(-n + 2) {
    background: var(--warn);
  }
  .meter.s3 i {
    background: var(--ok);
  }
  .check {
    display: flex;
    gap: 10px;
    align-items: flex-start;
    padding: 10px;
    border-radius: var(--r1);
    background: rgba(255, 255, 255, 0.035);
    cursor: pointer;
  }
  .check input {
    width: 18px;
    height: 18px;
    accent-color: var(--ac);
    flex: none;
    margin: 1px 0 0;
  }
  .err {
    display: flex;
    gap: 10px;
    padding: 12px;
    border-radius: var(--r1);
    background: var(--bad-soft);
    border: 1px solid rgba(255, 107, 107, 0.3);
    color: #ffb3b3;
    animation: pop var(--t-el) var(--ease-in) both;
  }
  .err > div {
    display: grid;
    gap: 4px;
    justify-items: start;
  }
  .err b {
    color: #fff;
  }
  .err span {
    font-size: 13px;
    color: var(--ink-2);
  }
  .err .btn {
    margin-top: 6px;
  }
  .spin {
    width: 16px;
    height: 16px;
    border-radius: 50%;
    border: 2px solid currentColor;
    border-top-color: transparent;
    animation: spin 0.8s linear infinite;
    opacity: 0.8;
  }
  .foot {
    font-size: 12px;
  }
</style>
