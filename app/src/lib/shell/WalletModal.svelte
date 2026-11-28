<script lang="ts">
  // Окно «Ворды» из шапки: только пополнение (VORDA+ — в профиле). По центру экрана:
  // баланс крупно, суммы карточками с подарками, своя сумма, «придёт на баланс», оплата одной большой кнопкой.
  // Сверху — «История» и «Промокод» тихими ссылками. Оплата — страница сайта в браузере; данные карты лаунчер не видит.
  import { untrack } from 'svelte';
  import Icon from '../icons/Icon.svelte';
  import type { IconName } from '../icons/icons';
  import VordMark from '../components/VordMark.svelte';
  import { layer } from '../actions/layer';
  import { call, type WalletEntry } from '../bridge';
  import PayWays, { wayInfo } from './PayWays.svelte';
  import { wallet } from '../state/wallet.svelte';
  import { perf } from '../state/perf.svelte';
  import { toasts } from '../state/toasts.svelte';
  import { sfx } from '../sound/audio';
  import { bonusFor, nextBonus, validAmount } from '../workshop/pay';
  import { plural } from '../logic/text';

  let { view: startView = 'topup', need = 0, onclose }: { view?: 'topup' | 'history'; need?: number; onclose: () => void } = $props();
  let view = $state<'topup' | 'history'>(untrack(() => startView));

  void wallet.refresh();
  // Возвраты — только через поддержку (владелец 27.11, site/lib/refunds.mjs): «Вернуть» создаёт обращение с номером покупки.
  const refundable = (e: WalletEntry) => (e.amount < 0 || e.kind === 'topup') && !e.id.startsWith('ref-day');
  const purchaseNo = (id: string) => id.replace(/-/g, '').slice(0, 8).toUpperCase();
  let refundFor = $state<string | null>(null);
  let refundWhy = $state('');
  let refundBusy = $state(false);
  async function sendRefund(e: WalletEntry) {
    refundBusy = true;
    const r = await call('refund_request', { purchase: e.id, reason: refundWhy.trim() || undefined }).catch(() => ({ ok: false as const, message: 'Нет связи с сайтом. Напиши в поддержку — номер покупки №' + purchaseNo(e.id) + '.' }));
    refundBusy = false;
    if (r.ok) {
      toasts.ok(`Обращение по покупке №${r.number} создано`, 'Команда ответит в поддержке. Бонусные ворды по оферте не возвращаются.');
      refundFor = null;
      refundWhy = '';
    } else toasts.error('Не получилось', r.message);
  }
  const LEGAL: [string, string][] = [['offer', 'оферту'], ['terms', 'правила'], ['privacy', 'политику конфиденциальности'], ['refund', 'условия возврата']];
  // Способ оплаты: «Карта или СБП» (Getplatinum) и «Крипта» (Platega, если сайт включил) — PayWays.svelte
  const way = $derived(wayInfo(wallet.way));
  const PRESETS = [100, 300, 500, 1000, 3000, 5000];
  // не хватает на покупку — сразу ближайшая сумма, которой хватит
  // Не хватает N: ближайший пакет, если он не дороже N больше чем на 20%, иначе ровно N (3 259 → 3 259, а не 5 000).
  let amount = $state(untrack(() => (need > 0 ? ([100, 300, 500, 1000, 3000, 5000].find((x) => x >= need && x <= need * 1.2) ?? need) : 300)));
  let custom = $state('');
  const rub = $derived(custom ? Number(custom.replace(/\D/g, '')) : amount);
  const bad = $derived(validAmount(rub, wallet.prices));
  const bonus = $derived(bad ? 0 : bonusFor(rub, wallet.prices));
  const next = $derived(bad ? null : nextBonus(rub, wallet.prices));
  const total = $derived(bad ? 0 : rub + bonus);
  const word = (n: number) => plural(n, ['ворд', 'ворда', 'вордов']);
  const fmt = (n: number) => n.toLocaleString('ru-RU');

  // Промокод — тихо, по ссылке
  let promoOpen = $state(false);
  let code = $state('');
  let codeBusy = $state(false);
  async function applyCode() {
    codeBusy = true;
    const r = await call('referral_apply', { code }).catch((e) => ({ ok: false, message: String(e) }));
    codeBusy = false;
    if (r.ok) {
      toasts.ok('Код принят', r.message);
      code = '';
      promoOpen = false;
      void wallet.refresh();
    } else toasts.error('Код не подошёл', r.message);
  }

  const when = (t: number) => new Date(t).toLocaleDateString('ru-RU', { day: 'numeric', month: 'short' });
  const KIND: Record<WalletEntry['kind'], { icon: IconName; label: string }> = {
    topup: { icon: 'plus', label: 'Пополнение' },
    cosmetic: { icon: 'shirt', label: 'Мастерская' },
    plus: { icon: 'crown', label: 'VORDA+' },
    hosting: { icon: 'server', label: 'Сервер 24/7' },
    quest: { icon: 'quest', label: 'Задания' },
    grant: { icon: 'gift', label: 'Подарок' },
    referral: { icon: 'friends', label: 'Друзья и коды' },
    refund: { icon: 'undo', label: 'Возврат' },
    other: { icon: 'vord', label: 'Ворды' },
  };

  const busy = $derived(wallet.pay.phase === 'creating' || wallet.pay.phase === 'waiting');
  function close() {
    if (wallet.pay.phase !== 'waiting') wallet.reset();
    onclose();
  }
  function pick(a: number) {
    amount = a;
    custom = '';
    sfx('select');
  }
</script>

<div class="veil" onpointerdown={close} aria-hidden="true"></div>
<div class="wm" role="dialog" aria-modal="true" aria-labelledby="wm-t" use:layer={{ close, modal: true, canDismiss: () => wallet.pay.phase !== 'creating' }}>
  <!-- баланс -->
  <header class="hero">
    <span class="glow" aria-hidden="true"></span>
    <div class="top">
      <nav class="links" aria-label="Кошелёк">
        <button class="lk" class:on={view === 'topup'} onclick={() => (view = 'topup')}>Пополнить</button>
        <button class="lk" class:on={view === 'history'} onclick={() => ((view = 'history'), sfx('select'))}>История</button>
      </nav>
      <button class="x fx tight" onclick={close} aria-label="Закрыть" title="Закрыть (Esc)"><Icon name="x" size={18} /></button>
    </div>
    <div class="bal">
      <VordMark size={64} shine={perf.motion} />
      <div>
        <span id="wm-t" class="cap">Твои ворды</span>
        <b class="num disp">{fmt(wallet.balance)}</b>
        {#if wallet.data?.enabled}
          <span class="parts"><i class="d own"></i>свои {fmt(wallet.data.paid)}<i class="d bon"></i>бонусные {fmt(wallet.data.bonus)}</span>
        {/if}
      </div>
    </div>
  </header>

  <div class="body">
    {#if wallet.data && !wallet.data.enabled}
      <p class="note"><Icon name="info" size={16} />Пополнение скоро откроется. Ворды за задания и промокоды уже копятся.</p>
    {/if}

    {#if view === 'history'}
      <ul class="hist">
        {#each wallet.data?.history ?? [] as e (e.id)}
          <li>
            <span class="hi" class:in={e.amount > 0}><Icon name={KIND[e.kind].icon} size={16} /></span>
            <span class="ht"><b>{e.note || KIND[e.kind].label}</b><span>{KIND[e.kind].label} · {when(e.at)}</span></span>
            <b class="mono amt" class:in={e.amount > 0}>{e.amount > 0 ? '+' : '−'}{fmt(Math.abs(e.amount))}</b>
            {#if refundable(e)}
              <button class="rf fx tight" aria-expanded={refundFor === e.id} title="Возврат — через поддержку, по номеру покупки" onclick={() => ((refundFor = refundFor === e.id ? null : e.id), (refundWhy = ''))}>Вернуть</button>
            {/if}
          </li>
          {#if refundFor === e.id}
            <li class="rfx">
              <span class="ht"><b>Возврат покупки №{purchaseNo(e.id)} — через поддержку</b><span>Создадим обращение с номером покупки, команда ответит там. Бонусные ворды не возвращаются (оферта, п. 6.2).</span></span>
              <input class="rfi" maxlength="300" placeholder="Причина — по желанию" bind:value={refundWhy} />
              <button class="btn sm fx" disabled={refundBusy} onclick={() => sendRefund(e)}>{refundBusy ? 'Отправляем…' : 'Отправить'}</button>
            </li>
          {/if}
        {:else}
          <li class="empty">Пополнений и покупок пока нет.</li>
        {/each}
      </ul>
    {:else if wallet.pay.phase === 'creating' || wallet.pay.phase === 'waiting'}
      <div class="state" aria-live="polite">
        <span class="ring" aria-hidden="true"></span>
        <b>{wallet.pay.phase === 'creating' ? 'Готовим оплату…' : `Ждём оплату: ${fmt(wallet.pay.amount)} ${word(wallet.pay.amount)}`}</b>
        {#if wallet.pay.phase === 'waiting'}
          <p>Страница оплаты открылась в браузере. Оплати картой или через СБП — ворды придут сюда сами.</p>
          <div class="row">
            {#if wallet.pay.url}<button class="btn fx" onclick={() => wallet.reopen()}><Icon name="external" size={16} />Открыть оплату ещё раз</button>{/if}
            <button class="btn ghost fx" onclick={() => wallet.reset()}>Отменить</button>
          </div>
        {/if}
      </div>
    {:else if wallet.pay.phase === 'paid'}
      <div class="state ok" aria-live="polite">
        <VordMark size={72} shine />
        <b class="disp">+{fmt(wallet.pay.amount + wallet.pay.bonus)} {word(wallet.pay.amount + wallet.pay.bonus)}</b>
        <p>Оплата прошла{wallet.pay.bonus ? `, ${fmt(wallet.pay.bonus)} из них — подарок` : ''}. Теперь у тебя {fmt(wallet.balance)}.</p>
        <button class="btn primary big fx" onclick={() => (wallet.reset(), onclose())}>Отлично</button>
      </div>
    {:else if wallet.pay.phase === 'off'}
      <div class="state" aria-live="polite">
        <Icon name="clock" size={30} />
        <b>Оплата пока недоступна</b>
        <p>Ничего не списано. Как только подключим оплату — пополнение заработает здесь же.</p>
        <button class="btn fx" onclick={() => wallet.reset()}>Понятно</button>
      </div>
    {:else if wallet.pay.phase === 'failed' || wallet.pay.phase === 'timeout'}
      <div class="state bad" aria-live="polite">
        <Icon name="alert" size={30} />
        <b>{wallet.pay.phase === 'timeout' ? 'Банк ещё не ответил' : 'Оплата не прошла'}</b>
        <p>{wallet.pay.phase === 'timeout' ? 'Если деньги списались — ворды придут сами, обычно за пару минут.' : wallet.pay.message}</p>
        <button class="btn fx" onclick={() => wallet.reset()}>Попробовать ещё раз</button>
      </div>
    {:else}
      <div class="lbl">Сколько пополнить</div>
      <div class="amounts" role="radiogroup" aria-label="Сумма">
        {#each PRESETS as a, k (a)}
          {@const b = bonusFor(a, wallet.prices)}
          {@const on = !custom && amount === a}
          <button class="am fx" class:on role="radio" aria-checked={on} onclick={() => pick(a)} style:animation-delay="{k * 40}ms">
            {#if a === 500}<span class="rib">Чаще всего</span>{:else if a === 5000}<span class="rib best">Выгоднее всего</span>{/if}
            <b class="mono"><VordMark size={18} />{fmt(a)}</b>
            <span class="get">на баланс {fmt(a + b)}</span>
            {#if b}<span class="gift"><Icon name="gift" size={12} />+{fmt(b)} в подарок</span>{:else}<span class="nogift">без подарка</span>{/if}
            {#if on}<span class="ck" aria-hidden="true"><Icon name="check" size={12} /></span>{/if}
          </button>
        {/each}
      </div>

      <label class="custom" class:on={!!custom}>
        <span>Своя сумма</span>
        <input inputmode="numeric" placeholder="{wallet.prices.topupMin}–{fmt(wallet.prices.topupMax)}" bind:value={custom} maxlength="6" aria-label="Своя сумма в вордах" />
        <em><VordMark size={16} /></em>
      </label>
      {#if bad && custom}<p class="err">{bad}</p>{/if}

      <div class="sum" aria-live="polite">
        <span class="sl">Придёт на баланс</span>
        <span class="sv"><VordMark size={22} /><b class="mono">{bad ? '—' : fmt(total)}</b></span>
        {#if bonus}<span class="pill">+{fmt(bonus)} подарок</span>{/if}
        {#if next && next.need <= 2000}
          <span class="nb">Ещё {fmt(next.need)} {word(next.need)} — и подарок станет {next.pct}%</span>
        {/if}
      </div>

      <!-- способ оплаты: карта и СБП — одна форма Getplatinum, крипта — Platega (только если сайт её включил) -->
      <PayWays />
      <button class="pay fx" disabled={!!bad || !wallet.data?.enabled || busy} onclick={() => wallet.topup(rub)}>
        <Icon name="lock" size={18} />
        <span>{bad ? 'Пополнить' : `Пополнить на ${fmt(rub)} ${word(rub)}`}</span>
      </button>
      <p class="trust"><Icon name="shield" size={13} />{way.label} · страница {way.provider} · оплата по курсу 1 ворд = 1 ₽</p>
      <button class="ll site" onclick={() => call('open_url', { url: `https://playvorda.ru/pay?${bad ? '' : `amount=${rub}&`}method=${wallet.way}` })}><Icon name="external" size={13} />Открыть страницу оплаты на сайте</button>

      {#if promoOpen}
        <div class="promo">
          <input class="input mono" placeholder="Промокод" bind:value={code} maxlength="32" aria-label="Промокод" />
          <button class="btn fx" disabled={!code.trim() || codeBusy} onclick={applyCode}>Применить</button>
        </div>
      {:else}
        <button class="pl" onclick={() => (promoOpen = true)}><Icon name="gift" size={14} />Есть промокод?</button>
      {/if}
      <p class="legal">Оплата {way.how} — на защищённой странице {way.provider}, после оплаты она вернёт на playvorda.ru. Нажимая «Оплатить», ты принимаешь {#each LEGAL as [path, label], k (path)}<button class="ll" onclick={() => call('open_url', { url: 'https://playvorda.ru/legal/' + path })}>{label}</button>{k < LEGAL.length - 2 ? ', ' : k === LEGAL.length - 2 ? ' и ' : ''}{/each}. Деньги без подарка можно вернуть.</p>
    {/if}
  </div>
</div>

<style>
  .veil {
    position: fixed;
    inset: 0;
    z-index: var(--z-modal);
    background: rgba(3, 4, 8, 0.72);
    animation: fadeIn var(--t-el) both;
  }
  .wm {
    position: fixed;
    z-index: calc(var(--z-modal) + 1);
    top: 50%;
    left: 50%;
    width: min(560px, calc(100vw - 32px));
    max-height: calc(100vh - 48px);
    overflow: auto;
    transform: translate(-50%, -50%);
    border-radius: 24px;
    background: #10141b;
    border: 1px solid rgba(255, 255, 255, 0.08);
    box-shadow:
      0 40px 120px rgba(0, 0, 0, 0.7),
      0 0 0 1px rgba(46, 211, 167, 0.06);
    animation: wmIn 0.32s var(--ease-in) both;
    scrollbar-width: thin;
  }

  /* ---------- баланс ---------- */
  .hero {
    position: relative;
    padding: 18px 22px 24px;
    overflow: hidden;
    background:
      radial-gradient(120% 140% at 0% 0%, rgba(92, 200, 255, 0.18), transparent 55%),
      radial-gradient(120% 140% at 100% 100%, rgba(139, 232, 108, 0.14), transparent 55%),
      linear-gradient(180deg, #151c27, #10141b);
    border-bottom: 1px solid rgba(255, 255, 255, 0.06);
  }
  .glow {
    position: absolute;
    right: -60px;
    top: -60px;
    width: 220px;
    height: 220px;
    border-radius: 50%;
    background: radial-gradient(closest-side, rgba(46, 211, 167, 0.22), transparent);
    pointer-events: none;
  }
  .top {
    position: relative;
    display: flex;
    align-items: center;
    justify-content: space-between;
    margin-bottom: 14px;
  }
  .links {
    display: flex;
    gap: 4px;
    padding: 3px;
    border-radius: 12px;
    background: rgba(0, 0, 0, 0.3);
  }
  .lk {
    height: 30px;
    padding: 0 14px;
    border-radius: 9px;
    font-size: 13px;
    font-weight: 700;
    color: var(--ink-3);
    transition:
      background-color var(--t-el),
      color var(--t-el);
  }
  .lk:hover {
    color: #fff;
  }
  .lk.on {
    background: rgba(255, 255, 255, 0.1);
    color: #fff;
  }
  .x {
    display: grid;
    place-items: center;
    width: 34px;
    height: 34px;
    border-radius: 10px;
    color: var(--ink-3);
  }
  .x:hover {
    background: rgba(255, 255, 255, 0.08);
    color: #fff;
  }
  .bal {
    position: relative;
    display: flex;
    align-items: center;
    gap: 18px;
  }
  .bal > div {
    display: grid;
    gap: 2px;
  }
  .cap {
    font-size: 12px;
    font-weight: 700;
    letter-spacing: 0.08em;
    text-transform: uppercase;
    color: var(--ink-3);
  }
  .num {
    font-size: 44px;
    line-height: 1;
    font-weight: 700;
    letter-spacing: -0.02em;
    color: #f2fff9;
  }
  .parts {
    display: flex;
    align-items: center;
    gap: 6px;
    margin-top: 4px;
    font-size: 12.5px;
    color: var(--ink-2);
  }
  .d {
    width: 7px;
    height: 7px;
    border-radius: 50%;
  }
  .d.bon {
    margin-left: 8px;
    background: #ffd36b;
  }
  .d.own {
    background: #5be3b5;
  }

  /* ---------- пополнение ---------- */
  .body {
    display: grid;
    gap: 14px;
    padding: 20px 22px 22px;
  }
  .lbl {
    font-size: 12px;
    font-weight: 800;
    letter-spacing: 0.08em;
    text-transform: uppercase;
    color: var(--ink-3);
  }
  .amounts {
    display: grid;
    grid-template-columns: repeat(3, 1fr);
    gap: 10px;
  }
  .am {
    position: relative;
    display: grid;
    gap: 4px;
    justify-items: start;
    padding: 16px 14px 13px;
    border-radius: 16px;
    background: rgba(255, 255, 255, 0.035);
    border: 1px solid rgba(255, 255, 255, 0.07);
    text-align: left;
    animation: up 0.35s var(--ease-in) both;
    transition:
      transform var(--t-micro) var(--ease),
      border-color var(--t-el),
      background-color var(--t-el),
      box-shadow var(--t-el);
  }
  .am:hover {
    transform: translateY(-2px);
    border-color: rgba(255, 255, 255, 0.16);
    background: rgba(255, 255, 255, 0.06);
  }
  .am.on {
    background: #141c22;
    border: 1.5px solid transparent;
    box-shadow: 0 10px 30px rgba(46, 211, 167, 0.18);
  }
  .am b {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    font-size: 19px;
    font-weight: 800;
    color: #fff;
  }
  .get {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    font-size: 12.5px;
    font-weight: 700;
    color: var(--ink-2);
  }
  .gift {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    margin-top: 2px;
    padding: 2px 7px;
    border-radius: 999px;
    background: rgba(91, 227, 181, 0.14);
    color: #6be8bd;
    font-size: 11px;
    font-weight: 800;
  }
  .nogift {
    margin-top: 2px;
    font-size: 11px;
    color: var(--ink-4);
  }
  .rib {
    position: absolute;
    top: -9px;
    right: 10px;
    padding: 2px 8px;
    border-radius: 999px;
    background: #2a3341;
    color: #cfe3ff;
    font-size: 10px;
    font-weight: 800;
    letter-spacing: 0.02em;
  }
  .rib.best {
    background: #2ed3a7;
    color: #0b1310;
  }
  .ck {
    position: absolute;
    right: 10px;
    bottom: 10px;
    display: grid;
    place-items: center;
    width: 20px;
    height: 20px;
    border-radius: 50%;
    background: #2ed3a7;
    color: #0b1310;
  }
  .custom {
    display: flex;
    align-items: center;
    gap: 12px;
    height: 52px;
    padding: 0 16px;
    border-radius: 14px;
    background: rgba(255, 255, 255, 0.035);
    border: 1px solid rgba(255, 255, 255, 0.07);
    transition: border-color var(--t-el);
  }
  .custom:focus-within,
  .custom.on {
    border-color: #2ed3a7;
  }
  .custom span {
    font-size: 13px;
    font-weight: 700;
    color: var(--ink-3);
  }
  .custom input {
    flex: 1;
    min-width: 0;
    border: 0;
    background: none;
    color: #fff;
    font: 800 18px var(--f-mono);
    text-align: right;
  }
  .custom em {
    display: inline-flex;
    font-style: normal;
    font-weight: 800;
    color: var(--ink-3);
  }
  .err {
    color: var(--bad);
    font-size: 13px;
    margin-top: -6px;
  }
  .sum {
    display: grid;
    grid-template-columns: 1fr auto;
    align-items: center;
    gap: 6px 10px;
    padding: 14px 16px;
    border-radius: 14px;
    background: rgba(46, 211, 167, 0.07);
    border: 1px solid rgba(46, 211, 167, 0.18);
  }
  .sl {
    font-size: 13px;
    color: var(--ink-2);
  }
  .sv {
    display: inline-flex;
    align-items: center;
    gap: 8px;
  }
  .sv b {
    font-size: 24px;
    font-weight: 800;
    color: #fff;
  }
  .pill {
    justify-self: start;
    padding: 2px 8px;
    border-radius: 999px;
    background: rgba(91, 227, 181, 0.16);
    color: #6be8bd;
    font-size: 11.5px;
    font-weight: 800;
  }
  .nb {
    grid-column: 1 / -1;
    font-size: 12px;
    color: var(--ink-3);
  }
  .pay {
    position: relative;
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 10px;
    height: 58px;
    border-radius: 16px;
    background: #2ed3a7;
    color: #06120e;
    font-size: 18px;
    font-weight: 800;
    box-shadow:
      0 12px 32px rgba(46, 211, 167, 0.3),
      inset 0 1px 0 rgba(255, 255, 255, 0.35);
    overflow: hidden;
    transition:
      transform var(--t-micro) var(--ease),
      box-shadow var(--t-el),
      filter var(--t-el);
  }
  .pay::after {
    content: '';
    position: absolute;
    inset: 0;
    background: linear-gradient(100deg, transparent 30%, rgba(255, 255, 255, 0.35) 50%, transparent 70%);
    transform: translateX(-100%);
    transition: transform 0.6s var(--ease);
  }
  .pay:not(:disabled):hover {
    transform: translateY(-2px);
    box-shadow: 0 16px 40px rgba(46, 211, 167, 0.42);
  }
  .pay:not(:disabled):hover::after {
    transform: translateX(100%);
  }
  .pay:disabled {
    filter: grayscale(0.8) brightness(0.6);
  }
  .ll.site {
    display: flex;
    align-items: center;
    gap: 5px;
    width: fit-content;
    margin: -2px auto 0;
    font-size: 12px;
    text-decoration: none;
  }
  .ll.site:hover {
    color: var(--ink-2);
    text-decoration: underline;
  }
  .trust {
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 6px;
    margin-top: -4px;
    font-size: 12px;
    color: var(--ink-3);
  }
  .pl {
    justify-self: center;
    display: inline-flex;
    align-items: center;
    gap: 6px;
    font-size: 13px;
    font-weight: 700;
    color: #6be8bd;
  }
  .pl:hover {
    text-decoration: underline;
  }
  .promo {
    display: flex;
    gap: 8px;
  }
  .promo .input {
    flex: 1;
  }
  .legal {
    font-size: 11px;
    line-height: 1.5;
    color: var(--ink-4);
    text-align: center;
  }
  .ll {
    color: var(--ink-3);
    text-decoration: underline;
    font-size: inherit;
    padding: 0;
  }
  .note {
    display: flex;
    gap: 8px;
    padding: 12px;
    border-radius: 12px;
    background: var(--warn-soft);
    color: var(--warn);
    font-size: 13px;
  }

  /* ---------- состояния оплаты ---------- */
  .state {
    display: grid;
    justify-items: center;
    gap: 12px;
    padding: 28px 12px;
    text-align: center;
  }
  .state b {
    font-size: 18px;
  }
  .state.ok b {
    font-size: 26px;
    color: #f2fff9;
  }
  .state p {
    max-width: 380px;
    color: var(--ink-2);
    font-size: 13.5px;
  }
  .state.bad :global(svg) {
    color: var(--bad);
  }
  .ring {
    width: 46px;
    height: 46px;
    border-radius: 50%;
    border: 3px solid rgba(255, 255, 255, 0.1);
    border-top-color: #2ed3a7;
    animation: spin 0.9s linear infinite;
  }
  .row {
    display: flex;
    gap: 8px;
    flex-wrap: wrap;
    justify-content: center;
  }

  /* ---------- история ---------- */
  .hist {
    list-style: none;
    padding: 0;
    margin: 0;
    display: grid;
    gap: 6px;
  }
  .rf {
    flex: none;
    padding: 4px 10px;
    border-radius: 99px;
    font-size: 12px;
    color: var(--ink-3);
    background: rgba(255, 255, 255, 0.05);
  }
  .hist li.rfx {
    flex-wrap: wrap;
    background: rgba(255, 214, 107, 0.06);
    border: 1px solid rgba(255, 214, 107, 0.2);
  }
  .hist li.rfx .ht {
    flex-basis: 100%;
  }
  .rfi {
    flex: 1;
    min-width: 160px;
    padding: 8px 10px;
    border-radius: 10px;
    border: 1px solid var(--line);
    background: rgba(0, 0, 0, 0.2);
    color: var(--ink);
  }
  .hist li {
    display: flex;
    gap: 12px;
    align-items: center;
    padding: 12px 14px;
    border-radius: 14px;
    background: rgba(255, 255, 255, 0.03);
  }
  .hi {
    display: grid;
    place-items: center;
    width: 36px;
    height: 36px;
    border-radius: 11px;
    background: rgba(255, 255, 255, 0.06);
    color: var(--ink-3);
    flex: none;
  }
  .hi.in {
    background: rgba(91, 227, 181, 0.14);
    color: #6be8bd;
  }
  .ht {
    flex: 1;
    min-width: 0;
    display: grid;
    gap: 1px;
    font-size: 13.5px;
  }
  .ht span {
    font-size: 11.5px;
    color: var(--ink-3);
  }
  .amt {
    font-size: 15px;
  }
  .amt.in {
    color: #6be8bd;
  }
  .empty {
    justify-content: center;
    color: var(--ink-3);
  }
  @keyframes wmIn {
    from {
      opacity: 0;
      transform: translate(-50%, calc(-50% + 18px)) scale(0.97);
    }
    to {
      opacity: 1;
      transform: translate(-50%, -50%);
    }
  }
  @media (max-width: 520px) {
    .amounts {
      grid-template-columns: repeat(2, 1fr);
    }
  }
</style>
