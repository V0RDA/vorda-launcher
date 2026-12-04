<script lang="ts">
  // VORDA+ (22.11, владелец: «вынести на видное место и сделать красиво»): золотая шапка с короной, что входит — карточками
  // (первым — весь VORDA Skin+, он теперь в подписке), сроки плитками, оформление с баланса или картой/СБП.
  // Один блок на двоих: окно VORDA+ из шапки (PlusSheet) и вкладка «VORDA+» в «Вордах» (WalletSheet).
  // Анимации — только transform/opacity; на «Для слабых ПК» и «Меньше движения» стоят.
  import Icon from '../icons/Icon.svelte';
  import type { IconName } from '../icons/icons';
  import Switch from '../components/Switch.svelte';
  import { call } from '../bridge';
  import { wallet } from '../state/wallet.svelte';
  import { toasts } from '../state/toasts.svelte';
  import { sfx } from '../sound/audio';
  import { perMonth } from '../workshop/pay';
  import PayConfirm from '../pay/PayConfirm.svelte';
  import { splitPay } from '../pay/split';
  import { vords } from '../workshop/catalog';
  import { ui } from '../state/ui.svelte';

  let {
    ontopup,
    onshort,
  }: {
    /** оплатить срок картой/СБП: открыть пополнение с назначением «VORDA+» */
    ontopup: (months: number, rub: number) => void;
    /** не хватает вордов на баланс: сколько нужно пополнить */
    onshort: (need: number) => void;
  } = $props();

  const PERKS: { icon: IconName; t: string; d: string; hot?: boolean }[] = [
    { icon: 'shirt', t: 'Весь VORDA Skin+', d: 'Объёмные образы, причёски, лица и аксессуары — всё сразу твоё. Друзья с VORDA Nexus видят их в игре.', hot: true },
    { icon: 'friends', t: 'Мир на 7 игроков', d: 'Друзья заходят в мир с твоего ПК через VORDA Link. Без подписки — ты и двое.' },
    { icon: 'server', t: '−20% на Сервер 24/7', d: 'Каждый час своего сервера дешевле — и с модами, и со сборками.' },
    { icon: 'ai', t: 'VORDA AI ×2', d: '20 вопросов в день вместо 10: краши, лаги, подбор модов.' },
    { icon: 'wand', t: 'Genesis ×2', d: '14 своих модов в неделю вместо 7: описываешь идею — VORDA AI собирает мод.', hot: true },
    { icon: 'palette', t: 'Цветной ник и значок V', d: 'В игре, в профиле и в списке друзей.' },
    // монетизация 27.11 (site/lib/plus-monthly.mjs, battle-pass.mjs): вещь месяца и ветка VORDA+ в Battle Pass
    { icon: 'gift', t: 'Вещь месяца', d: 'Каждый месяц — новая легендарная вещь только для подписчиков. Забрал — она твоя навсегда.', hot: true },
    { icon: 'snow', t: 'Ветка VORDA+ в Battle Pass', d: 'Настоящие ворды, питомцы и вещи не из продажи. И опыт пропуска +20 %.', hot: true },
    { icon: 'bag', t: '−10 % в Мастерской', d: 'На все вещи, наборы «образ целиком» и подарки вещами.', hot: true },
    { icon: 'gift', t: 'Подари другу 3 дня VORDA+', d: 'Раз в месяц — бесплатно, из окна «Подарки другу».', hot: true },
    { icon: 'dance', t: 'Новые танцы на неделю раньше', d: 'Купить и танцевать — за 7 дней до того, как танец появится у всех.', hot: true },
    { icon: 'fire', t: 'Заморозка «Костра»', d: 'Раз в неделю пропущенный день не гасит серию — сервер сам её сохранит.', hot: true },
    { icon: 'image', t: 'Рамка и фон профиля', d: 'Живая рамка аватара и анимированный фон на playvorda.ru/u/ник.', hot: true },
    { icon: 'shirt', t: '12 сохранённых образов', d: 'Без подписки — 4. Переключайся между образами одним кликом.', hot: true },
    { icon: 'message', t: 'Поддержка — в первую очередь', d: 'Твои обращения команда видит первыми.', hot: true },
  ];
  // Рамка аватара и фон публичного профиля (site/lib/plus-style.mjs) — выбор прямо здесь, пока подписка действует
  let style = $state<import('../bridge').PlusStyle | null>(null);
  void call('plus_style_get').then((x) => (style = x)).catch(() => {});
  async function setStyle(part: 'frame' | 'bg', id: string | null) {
    if (!style) return;
    const prev = style[part];
    style = { ...style, [part]: id };
    const r = await call('plus_style_set', { [part]: id }).catch(() => ({ ok: false as const, message: 'Нет связи с сайтом.' }));
    if (!r.ok) ((style = { ...style!, [part]: prev }), toasts.error('Не сохранилось', r.message));
    else sfx('select');
  }
  const grad = (c: string[]) => `linear-gradient(135deg, ${c.join(', ')})`;
  // «Что даёт VORDA+»: вещь этого месяца — забрать кнопкой (только оплаченная подписка)
  let perks = $state<import('../bridge').Perks | null>(null);
  const loadPerks = () => call('perks_get').then((p) => (perks = p)).catch(() => {});
  void loadPerks();
  let monthBusy = $state(false);
  async function takeMonthly() {
    monthBusy = true;
    const r = await call('plus_monthly_claim').catch(() => ({ ok: false as const, message: 'Нет связи с сайтом.' }));
    monthBusy = false;
    if (r.ok) (sfx('ready'), toasts.ok(`«${r.name}» — твоя`, 'Вещь уже в «Моих вещах» Мастерской.'));
    else toasts.error('Не получилось', r.message);
    void loadPerks();
  }
  const monthName = (m: string) => new Date(m + '-15').toLocaleDateString('ru-RU', { month: 'long' });

  let term = $state(12);
  const terms = $derived(wallet.prices.plusTerms);
  const base = $derived(terms[0]?.[1] ?? 399);
  const chosen = $derived(terms.find(([m]) => m === term) ?? terms[terms.length - 1] ?? terms[0]);
  const best = $derived(terms.reduce<number | null>((b, t) => (b === null || t[1] / t[0] < (terms.find(([m]) => m === b)![1] / b) ? t[0] : b), null));
  const active = $derived(!!wallet.data?.plus.active);
  // сколько не хватает на выбранный срок (ворды = рубли) даже с максимумом бонусных; не меньше минимального пополнения
  const lackRaw = $derived(chosen && wallet.data ? splitPay(chosen[1], wallet.data.paid, wallet.data.bonus, null, wallet.prices.bonusShare).short : 0);
  const lack = $derived(lackRaw > 0 ? Math.max(wallet.prices.topupMin, lackRaw) : 0);
  const date = (iso: string | null) => (iso ? new Date(iso).toLocaleDateString('ru-RU', { day: 'numeric', month: 'long' }) : '—');
  const months = (m: number) => (m === 1 ? '1 месяц' : m < 5 ? `${m} месяца` : `${m} месяцев`);

  let busy = $state(false);
  // окно подтверждения (lib/pay): срок, цена, сколько бонусных списать
  let asking = $state<[number, number] | null>(null);
  async function buy(term: [number, number], bonus: number) {
    busy = true;
    const r = await call('plus_buy', { months: term[0], requestId: crypto.randomUUID(), bonus }).catch((e) => ({ ok: false as const, code: 'error' as const, message: String(e) }));
    busy = false;
    if (r.ok || r.code === 'short') asking = null;
    if (r.ok) {
      sfx('ready');
      toasts.ok(active ? 'VORDA+ продлена' : 'VORDA+ оформлена', `До ${date(r.plus.endsAt)}. Skin+, значок и цвет ника — уже твои.`);
      void wallet.refresh();
    } else if (r.code === 'short') {
      toasts.error('Не хватает вордов', r.message);
      onshort(Math.max(wallet.prices.topupMin, term[1] - wallet.balance));
    } else toasts.error('VORDA+ не оформлена', r.message);
  }
  async function autoRenew(on: boolean) {
    try {
      const p = await call('plus_auto_renew', { on });
      if (wallet.data) wallet.data = { ...wallet.data, plus: p };
    } catch (e) {
      toasts.error('Не переключилось', String(e));
    }
  }
</script>

<div class="pp">
  <header class="hero" class:on={active}>
    <span class="sparks" aria-hidden="true">{#each [18, 62, 34, 76, 24, 52] as y, i (i)}<i style:--i={i} style:--y="{y}%"></i>{/each}</span>
    <span class="crown" aria-hidden="true"><Icon name="crown" size={34} tone="mono" /></span>
    <div class="ht">
      <b class="disp">VORDA<span>+</span></b>
      {#if active}
        <span class="st"><i class="dot ok"></i>Активна до {date(wallet.data!.plus.endsAt)}{wallet.data!.plus.autoRenew ? ' · продлевается сама' : ''}</span>
      {:else}
        <span class="st">От {perMonth(terms[terms.length - 1] ?? [1, base], base).month} вордов в месяц</span>
      {/if}
    </div>
  </header>

  <ul class="perks">
    {#each PERKS as p, i (p.t)}
      <li class:hot={p.hot} style:--d="{i * 50}ms">
        <span class="pi"><Icon name={p.icon} size={20} /></span>
        <span class="pt"><b>{p.t}{#if p.hot}<em>новое</em>{/if}</b><span>{p.d}</span></span>
      </li>
    {/each}
  </ul>

  {#if perks?.monthly}
    <div class="month">
      <span class="mi"><Icon name={perks.monthly.slot === 'wings' ? 'wings' : 'cape'} size={22} /></span>
      <span class="mt"><small>Вещь месяца · {monthName(perks.monthly.month)}</small><b>{perks.monthly.name}</b></span>
      {#if perks.monthly.claimed}
        <span class="mok"><Icon name="check" size={14} />Твоя</span>
      {:else if perks.plusPaid}
        <button class="btn gold sm fx tight" disabled={monthBusy} onclick={takeMonthly}>{monthBusy ? '…' : 'Забрать'}</button>
      {:else}
        <span class="mlk"><Icon name="lock" size={13} />с подпиской</span>
      {/if}
    </div>
  {/if}
  {#if active && style}
    <div class="sty">
      <span class="sl">Рамка аватара</span>
      <div class="sw">
        <button class="so fx tight" class:on={!style.frame} onclick={() => setStyle('frame', null)}>Без рамки</button>
        {#each style.frames as o (o.id)}<button class="so fx tight" class:on={style.frame === o.id} onclick={() => setStyle('frame', o.id)}><i style:background={grad(o.colors)}></i>{o.name}</button>{/each}
      </div>
      <span class="sl">Фон профиля</span>
      <div class="sw">
        <button class="so fx tight" class:on={!style.bg} onclick={() => setStyle('bg', null)}>Обычный</button>
        {#each style.backgrounds as o (o.id)}<button class="so fx tight" class:on={style.bg === o.id} onclick={() => setStyle('bg', o.id)}><i style:background={grad(o.colors)}></i>{o.name}</button>{/each}
      </div>
    </div>
  {/if}
  <button class="bpl fx" onclick={() => ui.open('pass')}><Icon name="snow" size={16} />Battle Pass «Зима» — что даёт ветка VORDA+<Icon name="next" size={14} /></button>

  <div class="terms" role="radiogroup" aria-label="Срок подписки">
    {#each terms as t (t[0])}
      {@const pm = perMonth(t, base)}
      <button class="term fx" role="radio" aria-checked={term === t[0]} class:on={term === t[0]} onclick={() => ((term = t[0]), sfx('select'))}>
        {#if t[0] === best && t[0] !== 1}<span class="flag">Выгоднее всего</span>{:else if t[0] === 1}<span class="flag soft">Попробовать</span>{/if}
        <b>{months(t[0])}</b>
        <span class="mono pr">{t[1].toLocaleString('ru-RU')}</span>
        <small>{pm.month} в месяц{pm.save ? ` · −${pm.save}%` : ''}</small>
      </button>
    {/each}
  </div>

  <div class="cta">
    {#if wallet.data?.enabled && chosen && lack > 0}
      <!-- не хватает вордов: сразу ведём на пополнение (то же окно, что плашка вордов в шапке) -->
      <button class="btn big gold fx" onclick={() => onshort(lack)}>
        <Icon name="plus" size={18} tone="mono" />Пополнить на {vords(lack)}
      </button>
    {:else}
      <button class="btn big gold fx" disabled={busy || !chosen || !wallet.data?.enabled} onclick={() => chosen && (asking = chosen)}>
        <Icon name="crown" size={18} tone="mono" />{busy ? 'Оформляем…' : `${active ? 'Продлить' : 'Оформить'} за ${chosen ? vords(chosen[1]) : ''}`}
      </button>
    {/if}
    <button class="btn big glass fx" disabled={!chosen || !wallet.data?.enabled} onclick={() => chosen && ontopup(chosen[0], chosen[1])} title="Оплатить картой или через СБП — подписка включится сразу после оплаты">
      <Icon name="external" size={16} />Картой или СБП · {chosen ? vords(chosen[1]) : ''}
    </button>
  </div>
  {#if wallet.data && !wallet.data.enabled}
    <p class="muted small">Оплата на сайте ещё не открыта — оформить подписку можно будет здесь же.</p>
  {/if}
  {#if active}
    <Switch checked={wallet.data!.plus.autoRenew} label="Продлевать с баланса" hint="За день до конца спишем ворды за месяц. Не хватит — просто напомним." onchange={autoRenew} />
  {/if}
  <p class="muted small">Цены в вордах: 1 ворд = 1 ₽. Отменить можно в любой момент — подписка доработает до конца срока.</p>
</div>

{#if asking}
  {@const t = asking}
  <PayConfirm
    title={active ? 'Продление VORDA+' : 'Оформление VORDA+'}
    name="VORDA+ на {months(t[0])}"
    sub={active ? `Продлится от ${date(wallet.data?.plus.endsAt ?? null)}` : 'Skin+, значок, цвет ника и все плюшки — сразу'}
    icon="crown"
    cost={t[1]}
    payLabel={active ? 'Продлить за' : 'Оформить за'}
    onpay={(bonus) => buy(t, bonus)}
    onclose={() => (asking = null)}
  />
{/if}

<style>
  .sty {
    display: grid;
    gap: 6px;
    padding: 12px 14px;
    border-radius: var(--r2);
    background: var(--fill);
    border: 1px solid var(--line);
  }
  .sl {
    font-size: 12px;
    color: var(--ink-3);
  }
  .sw {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
  .so {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    padding: 5px 10px;
    border-radius: 99px;
    font-size: 12px;
    color: var(--ink-2);
    background: rgba(255, 255, 255, 0.04);
    border: 1px solid var(--line);
  }
  .so.on {
    color: var(--ink);
    border-color: #ffd66b;
    box-shadow: 0 0 0 1px #ffd66b;
  }
  .so i {
    width: 14px;
    height: 14px;
    border-radius: 50%;
  }
  .month {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 12px 14px;
    border-radius: var(--r2);
    background: linear-gradient(120deg, rgba(255, 214, 107, 0.12), rgba(94, 226, 255, 0.08));
    border: 1px solid rgba(255, 214, 107, 0.3);
  }
  .mi {
    display: grid;
    place-items: center;
    width: 42px;
    height: 42px;
    border-radius: 12px;
    color: #ffd66b;
    background: rgba(0, 0, 0, 0.25);
  }
  .mt {
    display: grid;
    flex: 1;
  }
  .mt small {
    color: var(--ink-3);
  }
  .mok,
  .mlk {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    font-size: 12px;
    color: var(--ink-3);
  }
  .mok {
    color: var(--ok);
  }
  .bpl {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 10px 14px;
    border-radius: var(--r2);
    color: #cfeaff;
    background: rgba(143, 220, 255, 0.08);
    border: 1px solid rgba(143, 220, 255, 0.25);
  }
  .pp {
    display: grid;
    gap: 16px;
  }
  /* ---- шапка ---- */
  .hero {
    position: relative;
    display: flex;
    align-items: center;
    gap: 16px;
    padding: 22px 20px;
    border-radius: var(--r3);
    overflow: hidden;
    isolation: isolate;
    background:
      radial-gradient(120% 140% at 0% 0%, rgba(255, 214, 107, 0.28), transparent 55%),
      radial-gradient(90% 120% at 100% 100%, rgba(167, 139, 255, 0.24), transparent 60%),
      linear-gradient(135deg, #1d1708, #14101f);
    border: 1px solid rgba(255, 214, 107, 0.35);
  }
  .hero::after {
    content: '';
    position: absolute;
    inset: 0;
    z-index: -1;
    background: linear-gradient(105deg, transparent 35%, rgba(255, 235, 170, 0.14) 50%, transparent 65%);
    transform: translateX(-100%);
    animation: shine 5.5s ease-in-out infinite;
  }
  @keyframes shine {
    0%,
    55% {
      transform: translateX(-100%);
    }
    100% {
      transform: translateX(100%);
    }
  }
  .crown {
    display: grid;
    place-items: center;
    flex: none;
    width: 62px;
    height: 62px;
    border-radius: 18px;
    color: #2a1c02;
    background: linear-gradient(140deg, #fff0b3, #ffd66b 45%, #f2a93b);
    box-shadow: 0 8px 28px rgba(242, 169, 59, 0.45), inset 0 -3px 0 rgba(0, 0, 0, 0.18);
    animation: bob 3.2s ease-in-out infinite;
  }
  @keyframes bob {
    50% {
      transform: translateY(-3px) rotate(-3deg);
    }
  }
  .ht {
    display: grid;
    gap: 4px;
    min-width: 0;
  }
  .ht b {
    font-size: 34px;
    line-height: 1;
    letter-spacing: 0.02em;
    color: #fff6dc;
  }
  .ht b span {
    color: #ffd66b;
  }
  .st {
    display: flex;
    align-items: center;
    gap: 6px;
    font-size: 13px;
    color: #e9dcb8;
  }
  .sparks i {
    position: absolute;
    width: 4px;
    height: 4px;
    background: #ffe9a8;
    left: calc(58% + var(--i) * 6.5%);
    top: var(--y);
    opacity: 0;
    animation: spark 3.6s ease-in-out infinite;
    animation-delay: calc(var(--i) * -0.6s);
  }
  @keyframes spark {
    0%,
    100% {
      opacity: 0;
      transform: translateY(6px) scale(0.5);
    }
    45% {
      opacity: 0.9;
      transform: none;
    }
  }
  /* ---- что входит ---- */
  .perks {
    list-style: none;
    margin: 0;
    padding: 0;
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(210px, 1fr));
    gap: 8px;
  }
  .perks li {
    display: flex;
    gap: 12px;
    align-items: flex-start;
    padding: 12px;
    border-radius: var(--r2);
    background: rgba(255, 255, 255, 0.035);
    border: 1px solid var(--line);
    animation: up var(--t-panel) var(--ease-in) both;
    animation-delay: var(--d);
  }
  .perks li.hot {
    grid-column: 1 / -1;
    background: linear-gradient(120deg, rgba(255, 214, 107, 0.12), rgba(167, 139, 255, 0.1));
    border-color: rgba(255, 214, 107, 0.3);
  }
  .pi {
    display: grid;
    place-items: center;
    flex: none;
    width: 38px;
    height: 38px;
    border-radius: 12px;
    background: rgba(255, 214, 107, 0.1);
  }
  .pt {
    display: grid;
    gap: 2px;
    min-width: 0;
  }
  .pt b {
    display: flex;
    gap: 6px;
    align-items: center;
    font-size: 14px;
  }
  .pt em {
    font-style: normal;
    font-size: 10px;
    font-weight: 800;
    text-transform: uppercase;
    letter-spacing: 0.06em;
    padding: 1px 6px;
    border-radius: 6px;
    color: #1a1305;
    background: #ffd66b;
  }
  .pt span {
    font-size: 12.5px;
    color: var(--ink-3);
    line-height: 1.4;
  }
  /* ---- сроки ---- */
  .terms {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(96px, 1fr));
    gap: 8px;
  }
  .term {
    position: relative;
    display: grid;
    gap: 3px;
    padding: 18px 10px 10px;
    border-radius: var(--r2);
    background: var(--fill);
    border: 1px solid var(--line);
    text-align: left;
    font-size: 12.5px;
    transition:
      transform var(--t-fast) var(--ease),
      border-color var(--t-fast);
  }
  .term:hover {
    transform: translateY(-2px);
  }
  .term .pr {
    font-size: 18px;
    font-weight: 800;
    color: var(--ink);
  }
  .term small {
    color: var(--ink-3);
    font-size: 11px;
  }
  .term.on {
    border-color: #ffd66b;
    background: linear-gradient(160deg, rgba(255, 214, 107, 0.16), rgba(255, 214, 107, 0.04));
    box-shadow: 0 0 0 1px #ffd66b inset;
  }
  .flag {
    position: absolute;
    top: -8px;
    left: 8px;
    padding: 1px 7px;
    border-radius: 6px;
    font-size: 10px;
    font-weight: 800;
    color: #1a1305;
    background: #ffd66b;
    white-space: nowrap;
  }
  .flag.soft {
    color: var(--ink-2);
    background: var(--bg-3);
  }
  /* ---- кнопки ---- */
  .cta {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(220px, 1fr));
    gap: 8px;
  }
  .gold {
    color: #1a1305;
    background: linear-gradient(135deg, #fff0b3, #ffd66b 45%, #f2a93b);
    box-shadow: 0 6px 22px rgba(242, 169, 59, 0.35);
  }
  .gold:disabled {
    filter: grayscale(0.6);
    box-shadow: none;
  }
  .small {
    font-size: 12px;
  }
  /* слабый ПК и «меньше движения» — без анимаций */
  :global(:root[data-gfx='low']) .pp :global(*),
  :global(:root[data-gfx='low']) .hero::after {
    animation: none !important;
  }
  @media (prefers-reduced-motion: reduce) {
    .hero::after,
    .crown,
    .sparks i,
    .perks li {
      animation: none;
    }
  }
</style>
