<script lang="ts">
  // «Ворды»: баланс, пополнение (страница оплаты сайта в браузере → лаунчер ждёт результат), VORDA+,
  // история покупок. Лаунчер не видит и не хранит данных карты. 08.12 (владелец: «одно и то же два раза, перенеси
  // всё в подарок»): промокод и «Приведи друга» живут только в «Подарке» (shell/ReferralGift.svelte).
  import { untrack } from 'svelte';
  import Sheet from '../components/Sheet.svelte';
  import PlusPanel from '../shell/PlusPanel.svelte';
  import Icon from '../icons/Icon.svelte';
  import type { IconName } from '../icons/icons';
  import { call, type WalletEntry } from '../bridge';
  import PayWays, { wayInfo } from '../shell/PayWays.svelte';
  import { wallet } from '../state/wallet.svelte';
  import { sfx } from '../sound/audio';
  import { bonusFor, nextBonus, validAmount } from './pay';
  import { vords } from './catalog';

  type Tab = 'topup' | 'plus' | 'history';
  // Согласие перед оплатой — документы сайта (контракт сессии платежей)
  const LEGAL: [string, string][] = [['offer', 'оферту'], ['terms', 'правила'], ['privacy', 'политику конфиденциальности'], ['refund', 'условия возврата']];
  // «Карта или СБП» (Getplatinum) и «Крипта» (Platega, если сайт включил) — общие плитки PayWays
  const way = $derived(wayInfo(wallet.way));
  let { tab = $bindable<Tab>('topup'), need = 0, onclose }: { tab?: Tab; need?: number; onclose: () => void } = $props();

  void wallet.refresh();
  const PRESETS = [100, 300, 500, 1000, 3000, 5000];
  let amount = $state(untrack(() => Math.max(need, 300)));
  let custom = $state('');
  const rub = $derived(custom ? Number(custom.replace(/\D/g, '')) : amount);
  const bad = $derived(validAmount(rub, wallet.prices));
  const bonus = $derived(bad ? 0 : bonusFor(rub, wallet.prices));
  const next = $derived(bad ? null : nextBonus(rub, wallet.prices));

  const TABS: { id: Tab; label: string; icon: IconName }[] = [
    { id: 'topup', label: 'Пополнить', icon: 'plus' },
    { id: 'plus', label: 'VORDA+', icon: 'crown' },
    { id: 'history', label: 'История', icon: 'receipt' },
  ];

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
  function close() {
    if (wallet.pay.phase !== 'waiting') wallet.reset();
    onclose();
  }
</script>

<Sheet title="Ворды" width={480} onclose={close}>
  {#snippet head()}
    <div class="hd">
      <span class="coin" aria-hidden="true"><Icon name="vord" size={22} /></span>
      <div>
        <div class="lbl">Баланс</div>
        <b class="disp big">{vords(wallet.balance)}</b>
      </div>
      {#if wallet.plus}<span class="tag plus"><Icon name="crown" size={12} />VORDA+</span>{/if}
    </div>
  {/snippet}

  <div class="wl">
    {#if wallet.data && !wallet.data.enabled}
      <p class="note"><Icon name="info" size={16} />Баланс вордов на сайте ещё не открыт. Как только откроется — пополнение и покупки заработают здесь же.</p>
    {/if}
    {#if wallet.data?.enabled}
      <div class="split">
        <span><i class="dot ok"></i>Свои <b class="mono">{wallet.data.paid}</b></span>
        <span><i class="dot warn"></i>Бонусные <b class="mono">{wallet.data.bonus}</b></span>
        <span class="muted">1 ворд = 1 ₽ · бонусными — до {wallet.prices.bonusShare}% покупки</span>
      </div>
    {/if}

    <div class="tabs" role="tablist" aria-label="Разделы">
      {#each TABS as t (t.id)}
        <button class="chip" class:on={tab === t.id} role="tab" aria-selected={tab === t.id} onclick={() => ((tab = t.id), sfx('select'))}><Icon name={t.icon} size={14} />{t.label}</button>
      {/each}
    </div>

    {#if tab === 'topup'}
      {#if wallet.pay.phase === 'waiting' || wallet.pay.phase === 'creating'}
        <div class="pay wait" aria-live="polite">
          <span class="spin" aria-hidden="true"><Icon name="loader" size={28} /></span>
          <b>{wallet.pay.phase === 'creating' ? 'Создаём платёж…' : `Ждём оплату ${wallet.pay.amount} ₽`}</b>
          {#if wallet.pay.phase === 'waiting'}
            <p class="muted">Страница оплаты открылась в браузере. Оплати картой или через СБП — баланс обновится здесь сам. Данные карты лаунчер не видит.</p>
            <div class="row">
              {#if wallet.pay.url}<button class="btn sm fx" onclick={() => wallet.reopen()}><Icon name="external" size={14} />Открыть страницу ещё раз</button>{/if}
              <button class="btn sm ghost fx" onclick={() => wallet.reset()}>Отменить ожидание</button>
            </div>
          {/if}
        </div>
      {:else if wallet.pay.phase === 'paid'}
        <div class="pay ok" aria-live="polite">
          <span class="burst" aria-hidden="true"><Icon name="vord" size={34} /></span>
          <b>Оплата прошла!</b>
          <p>+{vords(wallet.pay.amount)}{wallet.pay.bonus ? ` и ${vords(wallet.pay.bonus)} бонусом` : ''}. Баланс: {vords(wallet.balance)}.</p>
          <button class="btn primary fx" onclick={() => (wallet.reset(), onclose())}>Готово</button>
        </div>
      {:else if wallet.pay.phase === 'off'}
        <div class="pay" aria-live="polite">
          <Icon name="clock" size={28} />
          <b>Оплата временно недоступна</b>
          <p class="muted">Ничего не списано. Пополнение откроется, как только платёжная система подключит магазин — ворды за задания и промокоды копятся уже сейчас.</p>
          <button class="btn fx" onclick={() => wallet.reset()}>Понятно</button>
        </div>
      {:else if wallet.pay.phase === 'failed' || wallet.pay.phase === 'timeout'}
        <div class="pay bad" aria-live="polite">
          <Icon name="alert" size={28} />
          <b>{wallet.pay.phase === 'timeout' ? 'Платёж ещё в пути' : 'Оплата не прошла'}</b>
          <p class="muted">{wallet.pay.phase === 'timeout' ? 'Банк ещё не ответил. Если деньги списались — ворды придут сами, обычно за пару минут.' : wallet.pay.message}</p>
          <button class="btn fx" onclick={() => wallet.reset()}>Понятно</button>
        </div>
      {:else}
        <div class="amounts">
          {#each PRESETS as a (a)}
            {@const b = bonusFor(a, wallet.prices)}
            <button class="am fx" class:on={!custom && amount === a} onclick={() => ((amount = a), (custom = ''), sfx('select'))}>
              <b class="mono">{a.toLocaleString('ru-RU')} ₽</b>
              <span>{b ? `+${b} бонусом` : 'без бонуса'}</span>
            </button>
          {/each}
        </div>
        <label class="custom">
          <span class="lbl">Своя сумма</span>
          <input class="input mono" inputmode="numeric" placeholder="{wallet.prices.topupMin}–{wallet.prices.topupMax}" bind:value={custom} maxlength="6" />
        </label>
        {#if bad && custom}<p class="err">{bad}</p>{/if}
        <div class="sum">
          <span>Придёт на баланс</span>
          <b class="mono">{bad ? '—' : `${rub + bonus}`}</b>
          {#if bonus}<span class="tag ok">+{bonus} бонус</span>{/if}
        </div>
        {#if next && next.need <= 2000}<p class="muted small">Ещё {next.need} ₽ — и бонус станет {next.pct}%.</p>{/if}
        <!-- карта и СБП — одна форма Getplatinum, крипта — Platega (если сайт её включил) -->
        <PayWays compact />
        <button class="btn primary big fx" disabled={!!bad || !wallet.data?.enabled} onclick={() => wallet.topup(rub)}>
          <Icon name="external" size={18} />Оплатить {bad ? '' : `${rub.toLocaleString('ru-RU')} ₽`}
        </button>
        <p class="muted small legal">Оплата {way.how} — на защищённой странице {way.provider}. Нажимая «Оплатить», ты принимаешь {#each LEGAL as [path, label], k (path)}<button class="lnk" onclick={() => call('open_url', { url: 'https://playvorda.ru/legal/' + path })}>{label}</button>{k < LEGAL.length - 2 ? ', ' : k === LEGAL.length - 2 ? ' и ' : ''}{/each}. Деньги без бонуса можно вернуть.</p>
      {/if}
    {:else if tab === 'plus'}
      <!-- новый экран VORDA+ (22.11) — тот же, что в окне из шапки -->
      <PlusPanel ontopup={(months, rub) => ((tab = 'topup'), wallet.topup(rub, { plusMonths: months }))} onshort={(n) => ((tab = 'topup'), (amount = n), (custom = ''))} />
    {:else}
      <ul class="hist">
        {#each wallet.data?.history ?? [] as e (e.id)}
          <li>
            <span class="hi" class:in={e.amount > 0}><Icon name={KIND[e.kind].icon} size={16} /></span>
            <span class="ht"><b>{e.note || KIND[e.kind].label}</b><span class="muted">{KIND[e.kind].label} · {when(e.at)}</span></span>
            <b class="mono amt" class:in={e.amount > 0}>{e.amount > 0 ? '+' : ''}{e.amount}</b>
          </li>
        {:else}
          <li class="empty muted">Покупок и пополнений пока нет.</li>
        {/each}
      </ul>
    {/if}
  </div>
</Sheet>

<style>
  .hd {
    display: flex;
    align-items: center;
    gap: 12px;
    flex: 1;
  }
  .coin {
    display: grid;
    place-items: center;
    width: 44px;
    height: 44px;
    border-radius: 14px;
    color: #1b1206;
    background: linear-gradient(140deg, #ffe08a, #f2a36c 60%, #c9733c);
    box-shadow: 0 0 24px rgba(242, 163, 108, 0.4);
  }
  .big {
    font-size: 22px;
  }
  .tag.plus {
    color: #ffd36b;
    background: rgba(255, 211, 107, 0.12);
  }
  .wl {
    display: grid;
    gap: 14px;
    padding: 4px 2px 16px;
  }
  .note {
    display: flex;
    gap: 8px;
    padding: 12px;
    border-radius: var(--r2);
    background: var(--warn-soft);
    color: var(--warn);
    font-size: 13px;
  }
  .split {
    display: flex;
    flex-wrap: wrap;
    gap: 6px 14px;
    font-size: 13px;
  }
  .split span {
    display: flex;
    gap: 6px;
    align-items: center;
  }
  .tabs {
    display: flex;
    gap: 6px;
    flex-wrap: wrap;
  }
  .tabs .chip {
    display: flex;
    gap: 6px;
    align-items: center;
  }
  .amounts {
    display: grid;
    grid-template-columns: repeat(3, 1fr);
    gap: 8px;
  }
  .am {
    display: grid;
    gap: 2px;
    padding: 12px 10px;
    border-radius: var(--r2);
    background: var(--fill);
    border: 1px solid var(--line);
    text-align: left;
  }
  .am span {
    font-size: 11px;
    color: var(--ok);
  }
  .am.on {
    border-color: var(--ac);
    background: var(--ac-soft);
  }
  .custom {
    display: grid;
    gap: 6px;
  }
  .err {
    color: var(--bad);
    font-size: 13px;
  }
  .sum {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 12px 14px;
    border-radius: var(--r2);
    background: var(--fill);
  }
  .sum b {
    font-size: 20px;
    margin-left: auto;
  }
  .small {
    font-size: 12px;
  }
  .lnk {
    color: var(--ac);
    text-decoration: underline;
    font-size: inherit;
    padding: 0;
  }
  .row {
    display: flex;
    gap: 8px;
    align-items: center;
  }
  .pay {
    display: grid;
    justify-items: center;
    text-align: center;
    gap: 10px;
    padding: 24px 16px;
    border-radius: var(--r3);
    background: var(--fill);
  }
  .pay.ok {
    background: var(--ok-soft);
  }
  .pay.bad {
    background: var(--bad-soft);
    color: var(--ink);
  }
  .spin {
    animation: spin 1s linear infinite;
    color: var(--ac);
  }
  .burst {
    color: #ffd36b;
    animation: pop var(--t-panel) var(--ease-in) both;
    filter: drop-shadow(0 0 16px rgba(255, 211, 107, 0.6));
  }
  .hist {
    list-style: none;
    display: grid;
    gap: 4px;
  }
  .hist li {
    display: flex;
    gap: 12px;
    align-items: center;
    padding: 10px;
    border-radius: var(--r2);
    background: rgba(255, 255, 255, 0.03);
  }
  .hi {
    display: grid;
    place-items: center;
    width: 34px;
    height: 34px;
    border-radius: 10px;
    background: var(--fill);
    color: var(--ink-3);
  }
  .hi.in {
    color: var(--ok);
    background: var(--ok-soft);
  }
  .ht {
    flex: 1;
    display: grid;
    font-size: 13px;
    min-width: 0;
  }
  .ht span {
    font-size: 11px;
  }
  .amt.in {
    color: var(--ok);
  }
  .empty {
    justify-content: center;
  }
</style>
