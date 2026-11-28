<script lang="ts">
  // «Ворды»: баланс, пополнение (страница оплаты сайта в браузере → лаунчер ждёт результат), VORDA+,
  // история покупок, промокод и «Приведи друга» (27.11: карточки, превью плаща «Знамя у костра» и прогресс друзей,
  // быстрые суммы и последние операции — без пустоты внизу). Лаунчер не видит и не хранит данных карты.
  import { untrack } from 'svelte';
  import Sheet from '../components/Sheet.svelte';
  import PlusPanel from '../shell/PlusPanel.svelte';
  import Icon from '../icons/Icon.svelte';
  import type { IconName } from '../icons/icons';
  import { call, type Referrals, type WalletEntry } from '../bridge';
  import PayWays, { wayInfo } from '../shell/PayWays.svelte';
  import { wallet } from '../state/wallet.svelte';
  import { toasts } from '../state/toasts.svelte';
  import { sfx } from '../sound/audio';
  import { bonusFor, nextBonus, validAmount } from './pay';
  import { vords } from './catalog';

  type Tab = 'topup' | 'plus' | 'history' | 'promo';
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
    { id: 'promo', label: 'Промокод', icon: 'gift' },
  ];

  let ref = $state<Referrals | null>(null);
  let code = $state('');
  let codeBusy = $state(false);
  $effect(() => {
    if (tab === 'promo' && !ref) void call('referrals_get').then((r) => (ref = r));
  });
  async function applyCode() {
    codeBusy = true;
    const r = await call('referral_apply', { code });
    codeBusy = false;
    if (r.ok) {
      toasts.ok('Код принят', r.message);
      code = '';
      ref = await call('referrals_get');
      void wallet.refresh();
    } else toasts.error('Код не подошёл', r.message);
  }

  const date = (iso: string | null) => (iso ? new Date(iso).toLocaleDateString('ru-RU', { day: 'numeric', month: 'long', year: 'numeric' }) : '—');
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
    {:else if tab === 'history'}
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
    {:else}
      {@const got = Math.min(3, ref?.counted ?? 0)}
      <div class="promo">
        <!-- промокод -->
        <div class="pc">
          <span class="pci"><Icon name="ticket" size={18} /></span>
          <div class="pcb">
            <b>Промокод</b>
            {#if ref?.applied}<span class="muted small">Применён: <b class="mono">{ref.applied}</b></span>{:else if ref?.applyUntil}<span class="muted small">До {date(ref.applyUntil)}</span>{/if}
          </div>
          {#if !ref?.applied}
            <span class="row pcf">
              <input class="input mono grow" placeholder="КОД" aria-label="Промокод" bind:value={code} maxlength="32" disabled={ref ? !ref.canApply : false} onkeydown={(e) => e.key === 'Enter' && code.trim() && applyCode()} />
              <button class="btn primary fx" disabled={!code.trim() || codeBusy || (ref ? !ref.canApply : false)} onclick={applyCode}>Применить</button>
            </span>
          {/if}
        </div>

        <!-- приведи друга: плащ «Знамя у костра» за трёх друзей, сыгравших по часу -->
        {#if ref}
          <div class="rf">
            <div class="cape" class:won={got >= 3} aria-hidden="true">
              <svg viewBox="0 0 40 56" width="72" height="100">
                <rect x="3" y="2" width="34" height="3" rx="1.5" fill="#8a5a36" />
                <path d="M6 5h28v40l-14 9-14-9z" fill="#7a1f24" />
                <path d="M6 5h28v40l-14 9-14-9z" fill="none" stroke="#ffcf5a" stroke-width="1.6" />
                <path d="M9 8h22v35l-11 7-11-7z" fill="#5e161b" />
                <!-- костёр на знамени -->
                <path d="M14 36h12M15 38.5l10-3M15 35.5l10 3" stroke="#c98a4b" stroke-width="2" stroke-linecap="round" />
                <path class="fl" d="M20 16c3 4 6 7 6 11a6 6 0 0 1-12 0c0-3 2-5 3-7 0 2 1 3 2 3 0-3 0-5 1-7z" fill="#ff7a2e" />
                <path class="fl" d="M20 23c2 2 3 4 3 6a3 3 0 0 1-6 0c0-2 1-3 3-6z" fill="#ffd36b" />
              </svg>
            </div>
            <div class="rfb">
              <b>Приведи друга</b>
              <span class="chips"><span class="chip-s">Другу +29 бонусных</span><span class="chip-s">Тебе 10% с пополнений · 3 мес.</span></span>
              <div class="slots" aria-label="Друзей сыграли час: {got} из 3">
                {#each [0, 1, 2] as i (i)}
                  {@const fr = ref.friends.filter((x) => x.status === 'counted' || x.status === 'qualified')[i]}
                  <span class="slot" class:on={i < got} title={fr?.nick}>{#if i < got}{fr?.nick?.[0]?.toUpperCase() ?? '✓'}{:else}<Icon name="user" size={14} />{/if}</span>
                {/each}
                <span class="sl mono">{got}/3</span>
                <span class="muted small">{got >= 3 ? 'Плащ твой' : '«Знамя у костра»'}</span>
              </div>
              <div class="row">
                <code class="mono grow">{ref.code}</code>
                <button class="btn sm fx" onclick={() => (navigator.clipboard?.writeText(ref!.link), toasts.ok('Ссылка скопирована'))}><Icon name="copy" size={14} />Ссылка</button>
              </div>
            </div>
          </div>
          {#if ref.friends.length}
            <ul class="frs">
              {#each ref.friends as f (f.nick)}
                <li><span class="fa">{f.nick[0]?.toUpperCase()}</span>{f.nick}<span class="muted grow">{f.minutes} мин</span>{#if f.status === 'counted' || f.status === 'qualified'}<span class="tag ok">засчитан</span>{:else if f.status === 'review'}<span class="tag" title="Общий компьютер или сеть с тобой — команда VORDA проверит вручную">на проверке</span>{/if}</li>
              {/each}
            </ul>
          {/if}
        {/if}

        <!-- быстрое пополнение и последние операции -->
        {#if wallet.data?.enabled}
          <div class="quick">
            <span class="lbl">Пополнить</span>
            <span class="row">
              {#each [100, 300, 500] as a (a)}
                {@const b = bonusFor(a, wallet.prices)}
                <button class="qa fx" onclick={() => ((amount = a), (custom = ''), (tab = 'topup'), sfx('select'))}><b class="mono">{a} ₽</b>{#if b}<span>+{b}</span>{/if}</button>
              {/each}
            </span>
          </div>
        {/if}
        {#if wallet.data?.history?.length}
          <div class="last">
            <span class="lbl">Последние операции</span>
            {#each wallet.data.history.slice(0, 3) as e (e.id)}
              <div class="lo"><span class="hi" class:in={e.amount > 0}><Icon name={KIND[e.kind].icon} size={14} /></span><span class="grow">{e.note || KIND[e.kind].label}</span><b class="mono amt" class:in={e.amount > 0} class:out={e.amount < 0}>{e.amount > 0 ? '+' : ''}{e.amount}</b></div>
            {/each}
            <button class="lnk2" onclick={() => (tab = 'history')}>Вся история</button>
          </div>
        {/if}
      </div>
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
  .grow {
    flex: 1;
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
  .promo {
    display: grid;
    gap: 12px;
  }
  .pc,
  .rf {
    display: flex;
    gap: 12px;
    align-items: center;
    flex-wrap: wrap;
    padding: 14px;
    border-radius: var(--r3);
    background: var(--fill);
    border: 1px solid var(--line);
  }
  .pci {
    display: grid;
    place-items: center;
    width: 38px;
    height: 38px;
    border-radius: 12px;
    color: #1b1206;
    background: linear-gradient(140deg, #ffe08a, #ffb84d);
    flex: none;
  }
  .pcb {
    display: grid;
    gap: 2px;
    font-size: 14px;
  }
  .pcf {
    flex: 1 1 100%;
  }
  .rf {
    align-items: stretch;
    flex-wrap: nowrap;
    background:
      radial-gradient(80% 90% at 0% 50%, rgba(255, 120, 50, 0.16), transparent 70%),
      var(--fill);
  }
  .cape {
    display: grid;
    place-items: center;
    padding: 4px 6px;
    border-radius: 14px;
    background: rgba(0, 0, 0, 0.25);
    filter: saturate(0.55) brightness(0.85);
  }
  .cape.won {
    filter: drop-shadow(0 0 12px rgba(255, 150, 60, 0.45));
  }
  .cape svg {
    animation: sway 4s ease-in-out infinite;
    transform-origin: 50% 3%;
  }
  .cape .fl {
    transform-box: fill-box;
    transform-origin: 50% 100%;
    animation: lick 1.2s ease-in-out infinite;
  }
  .rfb {
    flex: 1;
    min-width: 0;
    display: grid;
    gap: 8px;
    font-size: 14px;
  }
  .chips {
    display: flex;
    gap: 6px;
    flex-wrap: wrap;
  }
  .chip-s {
    padding: 3px 8px;
    border-radius: 99px;
    font-size: 11px;
    font-weight: 700;
    color: var(--ink-2);
    background: rgba(255, 255, 255, 0.06);
  }
  .slots {
    display: flex;
    gap: 6px;
    align-items: center;
  }
  .slot {
    display: grid;
    place-items: center;
    width: 30px;
    height: 30px;
    border-radius: 50%;
    border: 2px dashed rgba(255, 255, 255, 0.18);
    color: var(--ink-4);
    font-weight: 800;
    font-size: 13px;
  }
  .slot.on {
    border: 0;
    color: #1b1206;
    background: linear-gradient(140deg, #ffe08a, #ff9a4c);
    box-shadow: 0 0 10px rgba(255, 150, 60, 0.4);
  }
  .sl {
    margin-left: 4px;
    font-weight: 800;
    color: #ffb36b;
  }
  .frs {
    list-style: none;
    display: grid;
    gap: 4px;
  }
  .frs li {
    display: flex;
    gap: 8px;
    align-items: center;
    padding: 6px 8px;
    border-radius: 10px;
    background: rgba(255, 255, 255, 0.03);
    font-size: 12.5px;
  }
  .fa {
    display: grid;
    place-items: center;
    width: 22px;
    height: 22px;
    border-radius: 7px;
    font-size: 11px;
    font-weight: 800;
    background: var(--fill-2);
  }
  .quick,
  .last {
    display: grid;
    gap: 8px;
  }
  .qa {
    flex: 1;
    display: grid;
    justify-items: center;
    gap: 1px;
    padding: 10px 6px;
    border-radius: var(--r2);
    background: var(--fill);
    border: 1px solid var(--line);
  }
  .qa span {
    font-size: 11px;
    color: var(--ok);
  }
  .qa:hover {
    border-color: var(--ac);
  }
  .lo {
    display: flex;
    gap: 10px;
    align-items: center;
    font-size: 13px;
  }
  .lo .hi {
    width: 28px;
    height: 28px;
    border-radius: 9px;
  }
  .amt.out {
    color: #ff9b8a;
  }
  .lnk2 {
    justify-self: start;
    font-size: 12px;
    color: var(--ac);
  }
  @keyframes sway {
    0%,
    100% {
      transform: rotate(-2deg);
    }
    50% {
      transform: rotate(2deg);
    }
  }
  @keyframes lick {
    50% {
      transform: scale(0.92, 1.08);
    }
  }
  @media (prefers-reduced-motion: reduce) {
    .cape svg {
      animation-duration: 8s;
    }
    .cape .fl {
      animation-duration: 2.4s;
    }
  }
  code {
    padding: 8px 12px;
    border-radius: var(--r1);
    background: var(--bg-3);
    letter-spacing: 0.08em;
  }

</style>
