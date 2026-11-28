<script lang="ts">
  // Вход Microsoft кодом устройства: ядро открывает microsoft.com/link и само опрашивает Microsoft;
  // здесь — крупный код, копирование в один клик, QR для телефона и таймер жизни кода.
  // Без своего client id (L20) ядро вместо кода открывает окно login.live.com — тогда показываем «войди в окне».
  // Окно может не дойти до конца (802B9F31: «зависло после пароля») — через 45 с предлагаем вход кодом тем же клиентом,
  // ядро само закрывает окно через 10 минут с ошибкой «window».
  import Icon from '../icons/Icon.svelte';
  import BrandMark from './BrandMark.svelte';
  import QrCode from './QrCode.svelte';
  import SkinHead from './SkinHead.svelte';
  import { call, type DeviceCode, type GameAccount, type GameAuthFailureCode } from '../bridge';
  import { WINDOW_HINT_AFTER_MS, failureActions, formatLeft, shortUrl, splitCode, type FailureAction } from '../logic/gameAuth';
  import { sfx } from '../sound/audio';

  let {
    ondone,
    oncancel,
    onvorda,
    onely,
    vordaNick = null,
  }: { ondone: (a: GameAccount) => void; oncancel: () => void; onvorda: () => void; onely: () => void; vordaNick?: string | null } = $props();

  type View =
    | { s: 'starting' }
    | { s: 'code'; code: DeviceCode; until: number }
    | { s: 'done'; account: GameAccount }
    | { s: 'failed'; error: string; code?: GameAuthFailureCode };
  let view = $state<View>({ s: 'starting' });
  let now = $state(Date.now());
  let copied = $state(false);
  let flow = 0;
  /** Последний вход шёл в окне Microsoft — после ошибки предложить вход кодом. */
  let wasWindow = $state(false);
  let windowSince = $state(0);
  const stuck = $derived(view.s === 'code' && !!view.code.window && now - windowSince > WINDOW_HINT_AFTER_MS);

  const total = $derived(view.s === 'code' ? Math.max(1, view.code.expiresIn * 1000) : 1);
  const left = $derived(view.s === 'code' ? Math.max(0, view.until - now) : 0);

  async function start(mode?: 'code') {
    const my = ++flow;
    view = { s: 'starting' };
    copied = false;
    try {
      const code = await call('game_account_microsoft_start', mode ? { mode } : undefined);
      if (my !== flow) return;
      wasWindow = !!code.window;
      windowSince = Date.now();
      view = { s: 'code', code, until: Date.now() + code.expiresIn * 1000 };
      poll(my, code.interval);
    } catch (e) {
      if (my === flow) view = { s: 'failed', error: e instanceof Error ? e.message : String(e), code: 'config' };
    }
  }

  async function poll(my: number, interval: number) {
    await new Promise((r) => setTimeout(r, Math.max(1, Math.min(interval, 5)) * 1000));
    if (my !== flow) return;
    let r;
    try {
      r = await call('game_account_microsoft_poll');
    } catch {
      return poll(my, interval);
    }
    if (my !== flow) return;
    if (r.state === 'pending') return poll(my, interval);
    if (r.state === 'done') {
      sfx('ready');
      view = { s: 'done', account: r.account };
      setTimeout(() => my === flow && ondone(r.account), 1100);
    } else if (r.state === 'expired') {
      view = { s: 'failed', error: 'Код устарел — Microsoft даёт на вход 15 минут. Получи новый, это мгновенно.', code: 'expired' };
    } else {
      sfx('error');
      view = { s: 'failed', error: r.error, code: r.code };
    }
  }

  async function cancel() {
    flow++;
    await call('game_account_microsoft_cancel').catch(() => {});
    oncancel();
  }

  async function copy(text: string) {
    try {
      await navigator.clipboard.writeText(text);
    } catch {
      const area = Object.assign(document.createElement('textarea'), { value: text });
      document.body.append(area);
      area.select();
      document.execCommand('copy');
      area.remove();
    }
    copied = true;
    sfx('select');
    setTimeout(() => (copied = false), 1800);
  }

  function act(a: FailureAction) {
    if (a.kind === 'retry') return void start();
    if (a.kind === 'code') return void start('code');
    if (a.kind === 'vorda') return onvorda();
    if (a.kind === 'elyby') return onely();
    void call('open_url', { url: a.url });
  }

  $effect(() => {
    void start();
    const tick = setInterval(() => (now = Date.now()), 500);
    return () => {
      clearInterval(tick);
      flow++;
    };
  });
  $effect(() => {
    if (view.s === 'code' && !view.code.window && left <= 0) view = { s: 'failed', error: 'Код устарел — Microsoft даёт на вход 15 минут. Получи новый, это мгновенно.', code: 'expired' };
  });
</script>

<section class="ms" aria-live="polite">
  <header>
    <BrandMark brand="microsoft" size={22} />
    <h3>Вход через Microsoft</h3>
    <button class="ibtn fx tight" onclick={cancel} aria-label="Закрыть вход Microsoft" title="Отмена"><Icon name="x" size={16} /></button>
  </header>

  {#if view.s === 'starting'}
    <div class="center"><span class="spin big"></span><p class="muted">Готовим вход Microsoft…</p></div>
  {:else if view.s === 'code' && view.code.window}
    <!-- Без своего client id VORDA: ядро открыло отдельное окно login.live.com (L20). -->
    <ol class="steps">
      <li>
        <b>Войди в окне Microsoft</b>
        <span>Пароль вводится только на странице Microsoft.</span>
        <button class="link fx tight" onclick={() => start()}><Icon name="refresh" size={14} />Открыть окно заново</button>
      </li>
      <li>
        <b>Разреши доступ</b>
        <span>Окно закроется само, и аккаунт появится здесь.</span>
      </li>
    </ol>
    {#if stuck}
      <div class="stuck">
        <p><b>Окно зависло или пустое?</b> Войди кодом: откроется microsoft.com/link в твоём браузере — там всё как на сайте Microsoft, можно и с телефона.</p>
        <button class="btn primary fx" onclick={() => start('code')}><Icon name="external" size={16} />Войти кодом</button>
      </div>
    {/if}
    <div class="timer">
      <span class="wait"><span class="spin"></span>Ждём вход в окне Microsoft…</span>
      {#if !stuck}<button class="link fx tight" onclick={() => start('code')}>Не открывается окно? Войти кодом</button>{/if}
    </div>
  {:else if view.s === 'code'}
    {@const groups = splitCode(view.code.userCode)}
    <div class="grid">
      <ol class="steps">
        <li>
          <b>Открой {shortUrl(view.code.verifyUrl)}</b>
          <span>Мы уже открыли страницу в браузере — код подставлен.</span>
          <button class="link fx tight" onclick={() => view.s === 'code' && call('open_url', { url: view.code.verifyUrl })}><Icon name="external" size={14} />Открыть ещё раз</button>
        </li>
        <li>
          <b>Проверь код</b>
          <button class="code fx" onclick={() => view.s === 'code' && copy(view.code.userCode)} title="Скопировать код" aria-label="Код {view.code.userCode}, нажми, чтобы скопировать">
            {#each groups as g, i (i)}<span class="grp mono">{g}</span>{#if i < groups.length - 1}<span class="dash">–</span>{/if}{/each}
            <span class="cp" class:on={copied}><Icon name={copied ? 'check' : 'copy'} size={16} />{copied ? 'Скопировано' : 'Копировать'}</span>
          </button>
        </li>
        <li>
          <b>Войди и разреши доступ</b>
          <span>Пароль вводится только на сайте Microsoft — VORDA его не видит.</span>
        </li>
      </ol>
      <div class="qrbox">
        <QrCode text={view.code.verifyUrl} label="QR-код ссылки входа Microsoft" />
        <span>С телефона — наведи камеру</span>
      </div>
    </div>
    <div class="timer" class:warn={left < 60_000}>
      <div class="track"><div class="fill" style:transform="scaleX({left / total})"></div></div>
      <span class="wait"><span class="spin"></span>Ждём подтверждения · код действует ещё <b class="mono">{formatLeft(left)}</b></span>
    </div>
  {:else if view.s === 'done'}
    <div class="center done">
      <SkinHead url={view.account.skinUrl} name={view.account.name} size={72} ring="ok" />
      <p><b>Готово, {view.account.name}!</b></p>
      <p class="muted">Лицензия подключена и выбрана для игры.</p>
    </div>
  {:else}
    {@const base = failureActions(view.code)}
    <!-- После окна «Получить новый код» не к месту: предлагаем вход кодом и окно заново. -->
    {@const actions = (wasWindow && base[0]?.kind === 'retry' ? failureActions('window') : base).filter((a) => a.kind !== 'vorda' || vordaNick)}
    <div class="fail">
      <span class="ico"><Icon name="alert" size={22} /></span>
      <p>{view.error}</p>
    </div>
    <div class="row">
      {#each actions as a, i (a.label)}
        <button class="btn fx" class:primary={i === 0} onclick={() => act(a)}>
          {#if a.kind === 'url' || a.kind === 'code'}<Icon name="external" size={16} />{:else if a.kind === 'vorda'}<BrandMark brand="vorda" size={18} />{:else if a.kind === 'elyby'}<BrandMark brand="elyby" size={18} />{:else}<Icon name="refresh" size={16} />{/if}
          {a.label}
        </button>
      {/each}
      <button class="btn ghost fx" onclick={cancel}>Назад</button>
    </div>
  {/if}
</section>

<style>
  .ms {
    display: grid;
    gap: 16px;
    padding: 18px;
    border-radius: var(--r3);
    background: linear-gradient(160deg, rgba(0, 164, 239, 0.07), transparent 55%), rgba(255, 255, 255, 0.035);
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
  .grid {
    display: grid;
    grid-template-columns: 1fr auto;
    gap: 20px;
    align-items: start;
  }
  .steps {
    margin: 0;
    padding: 0;
    list-style: none;
    counter-reset: s;
    display: grid;
    gap: 14px;
  }
  .steps li {
    counter-increment: s;
    position: relative;
    display: grid;
    gap: 4px;
    padding-left: 36px;
  }
  .steps li::before {
    content: counter(s);
    position: absolute;
    left: 0;
    top: -2px;
    width: 24px;
    height: 24px;
    display: grid;
    place-items: center;
    border-radius: 50%;
    background: var(--fill-2);
    font-size: 12px;
    font-weight: 800;
    color: var(--ink-2);
  }
  .steps li > span {
    font-size: 12.5px;
    color: var(--ink-3);
  }
  .link {
    justify-self: start;
    display: inline-flex;
    gap: 6px;
    align-items: center;
    font-size: 12.5px;
    font-weight: 700;
    color: var(--ac);
  }
  .code {
    margin-top: 4px;
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 6px;
    padding: 12px 14px;
    border-radius: var(--r2);
    background: var(--ac-soft);
    border: 1px solid color-mix(in srgb, var(--ac) 30%, transparent);
    color: var(--ac);
    text-align: left;
  }
  .code:hover {
    background: color-mix(in srgb, var(--ac) 22%, transparent);
  }
  .grp {
    font-size: 30px;
    font-weight: 700;
    letter-spacing: 0.12em;
    color: #fff;
  }
  .dash {
    font-size: 24px;
    color: var(--ink-4);
  }
  .cp {
    margin-left: auto;
    display: inline-flex;
    gap: 6px;
    align-items: center;
    font-size: 12px;
    font-weight: 700;
  }
  .cp.on {
    color: var(--ok);
  }
  .qrbox {
    display: grid;
    gap: 8px;
    justify-items: center;
    padding: 10px;
    border-radius: var(--r2);
    background: rgba(255, 255, 255, 0.04);
  }
  .qrbox span {
    font-size: 11.5px;
    color: var(--ink-3);
  }
  .timer {
    display: grid;
    gap: 8px;
  }
  .stuck {
    display: grid;
    gap: 10px;
    justify-items: start;
    padding: 12px 14px;
    border-radius: var(--r2);
    background: var(--ac-soft);
    border: 1px solid color-mix(in srgb, var(--ac) 30%, transparent);
    animation: pop var(--t-el) var(--ease-in) both;
  }
  .stuck p {
    margin: 0;
    font-size: 13px;
    line-height: 1.45;
  }
  .track {
    height: 4px;
    border-radius: 2px;
    background: var(--fill);
    overflow: hidden;
  }
  .fill {
    height: 100%;
    background: linear-gradient(90deg, #00a4ef, var(--ac));
    transform-origin: left;
    transition: transform 0.5s linear;
  }
  .timer.warn .fill {
    background: var(--warn);
  }
  .wait {
    display: flex;
    gap: 10px;
    align-items: center;
    font-size: 12.5px;
    color: var(--ink-3);
  }
  .timer.warn .wait b {
    color: var(--warn);
  }
  .center {
    display: grid;
    justify-items: center;
    gap: 10px;
    padding: 18px 0;
    text-align: center;
  }
  .center p {
    margin: 0;
  }
  .done {
    animation: pop 0.4s var(--ease-in) both;
  }
  .fail {
    display: flex;
    gap: 12px;
    align-items: flex-start;
    padding: 14px;
    border-radius: var(--r2);
    background: var(--bad-soft);
  }
  .fail p {
    margin: 0;
    line-height: 1.45;
  }
  .ico {
    color: #ff9b9b;
  }
  .row {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    justify-content: flex-end;
  }
  .spin {
    width: 14px;
    height: 14px;
    flex: none;
    border-radius: 50%;
    border: 2px solid currentColor;
    border-top-color: transparent;
    animation: spin 0.8s linear infinite;
  }
  .spin.big {
    width: 28px;
    height: 28px;
    border-width: 3px;
    color: #00a4ef;
  }
  @media (max-width: 620px) {
    .grid {
      grid-template-columns: 1fr;
    }
  }
</style>
