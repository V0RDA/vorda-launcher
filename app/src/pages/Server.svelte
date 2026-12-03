<script lang="ts">
  // L15. Вкладка «Сервер 24/7»: всё про свой сервер в облаке на одном экране — мои серверы, тарифы, калькулятор,
  // покупка (создание) и оплата вордами, как это работает. С id в маршруте — экран сервера (HostPanel):
  // статус, консоль, игроки, файлы, бэкапы, мир с ПК, друзья. Esc — назад к списку.
  // Лёгкая: без blur и canvas, анимации — только CSS (лампочки на рисунке, появление карточек), на data-gfx='low' стоят.
  import { untrack } from 'svelte';
  import Icon from '$lib/icons/Icon.svelte';
  import VordMark from '$lib/components/VordMark.svelte';
  import Slider from '$lib/components/Slider.svelte';
  import WalletSheet from '$lib/workshop/WalletSheet.svelte';
  import HostArt from '$lib/hosting/HostArt.svelte';
  import HostCard from '$lib/hosting/HostCard.svelte';
  import HostPanel from '$lib/hosting/HostPanel.svelte';
  import HostCreate from '$lib/hosting/HostCreate.svelte';
  import { hoursText, playCost } from '$lib/hosting/logic';
  import { call, HOST_PLANS, type HostCreate as Create, type HostList, type HostServer } from '$lib/bridge';
  import { router, go } from '$lib/state/router.svelte';
  import { wallet } from '$lib/state/wallet.svelte';
  import { toasts } from '$lib/state/toasts.svelte';
  import { ui } from '$lib/state/ui.svelte';
  import { sfx } from '$lib/sound/audio';
  import { vords } from '$lib/workshop/catalog';

  // Страница пересоздаётся на каждый переход (PageHost по ключу) — id читаем один раз
  const id = untrack(() => (router.route.name === 'server' ? (router.route.id ?? null) : null));

  let hosts = $state<HostList | null>(null);
  let failed = $state(false);
  function load() {
    failed = false;
    call('hosting_list')
      .then((h) => (hosts = h))
      .catch(() => (failed = true));
  }
  load();
  void wallet.refresh();
  const opened = $derived(id && hosts ? (hosts.items.find((x) => x.id === id) ?? null) : null);
  function patch(x: HostServer) {
    if (hosts) hosts.items = hosts.items.map((i) => (i.id === x.id ? x : i));
  }

  let creating = $state<Create['plan'] | null>(null);
  let need = $state<number | null>(null);
  const enabled = $derived(hosts?.enabled ?? false);
  const mine = $derived(hosts?.items ?? []);
  const plus = $derived(wallet.plus || !!hosts?.plus);
  // Бесплатный пробник (28.11): сайт говорит, можно ли его взять; старый сайт молчит — плашки нет
  const trial = $derived(enabled ? (hosts?.trial ?? null) : null);
  // С VORDA+ час дешевле на 20 % (сайт: hourlyRate, site/lib/hosting/plans.mjs)
  const rateOf = (perHour: number) => (plus ? Math.round(perHour * 0.8) : perHour);

  function create(plan: Create['plan']) {
    if (!enabled) return void call('open_url', { url: 'https://playvorda.ru/hosting' });
    creating = plan;
    sfx('open');
  }

  // Калькулятор: тариф и часы в неделю → сколько вордов уйдёт и на сколько хватит баланса
  let calcPlan = $state<Create['plan']>('company');
  let hours = $state(10);
  const cp = $derived(HOST_PLANS.find((p) => p.id === calcPlan) ?? HOST_PLANS[0]);
  const cost = $derived(playCost(rateOf(cp.perHour), hours));
  const weeks = $derived(cost.week ? wallet.balance / cost.week : 0);
  const lasts = $derived(weeks >= 8 ? 'больше двух месяцев' : weeks >= 1 ? `≈ ${Math.floor(weeks)} ${Math.floor(weeks) === 1 ? 'неделю' : Math.floor(weeks) < 5 ? 'недели' : 'недель'}` : `≈ ${hoursText((wallet.balance / Math.max(1, rateOf(cp.perHour))) * 60)} игры`);

  const FACTS: { icon: 'sleep' | 'friends' | 'history' | 'shield'; title: string; text: string }[] = [
    { icon: 'sleep', title: 'Спит — не платишь', text: 'Ворды списываются поминутно, только пока Minecraft в сети. Через 10 минут без игроков сервер засыпает сам.' },
    { icon: 'friends', title: 'Друг зашёл — проснулся', text: 'Друзья заходят по адресу из Minecraft, даже когда тебя нет. Спящий сервер просыпается за пару минут.' },
    { icon: 'history', title: 'Мир под защитой', text: 'Бэкап каждые 3 часа и перед заменой мира. Уснувший сервер хранится сутки.' },
    { icon: 'shield', title: 'Только свои', text: 'По умолчанию пускает тебя и друзей VORDA. Открыть всем — один переключатель.' },
  ];
  const FAQ: [string, string][] = [
    ['Чем это лучше «Открыть мир друзьям»?', 'Мир друзьям работает, пока ты в игре и твой ПК включён. Сервер 24/7 живёт в облаке: друзья играют, когда хотят, а у тебя не падает FPS.'],
    ['Можно со сборкой модов?', 'Здесь — ванилла и Paper для плагинов. Сервер со сборкой модов собирается в мастере на сайте, дальше управляешь им отсюда.'],
    ['Что будет, если часы или ворды кончатся?', 'Сервер уснёт, мир сохранится на сутки. Купишь часы или пополнишь баланс — разбудишь, всё на месте. Автопродление (выключено по умолчанию) докупает часы сам, только пока сервер играет.'],
    ['Как перенести свой мир?', 'Экран сервера → «Мир с ПК»: мир из твоей сборки или .zip с другого хостинга, до 300 МБ. Прежний мир уйдёт в бэкап.'],
  ];
</script>

<div class="sp scroll">
  {#if id}
    {#if opened}
      {#key opened.id}
        <HostPanel server={opened} onback={() => (router.canBack ? router.back() : go({ name: 'server' }))} onchange={patch} ondeleted={() => go({ name: 'server' })} />
      {/key}
    {:else if hosts || failed}
      <div class="panel miss">
        <Icon name="alert" size={22} />
        <div><b>Сервер не найден</b><p class="muted">Его могли удалить.</p></div>
        <button class="btn fx" onclick={() => go({ name: 'server' })}>Все серверы</button>
      </div>
    {:else}
      <div class="sk hero-sk"></div>
    {/if}
  {:else}
    <!-- 1. Главное: что это, баланс, создать -->
    <section class="hero">
      <div class="ht">
        <span class="lbl">Свой Minecraft-сервер в облаке</span>
        <h1 class="disp">Сервер 24/7</h1>
        <p class="lead">Мир работает, даже когда твой ПК выключен. Платишь только за часы игры. Спит — не платишь.</p>
        <div class="cta">
          {#if hosts && !enabled}
            <button class="btn primary big fx" onclick={() => call('open_url', { url: 'https://playvorda.ru/hosting' })}><Icon name="external" size={18} />Оставить заявку</button>
            <span class="muted small">Сейчас закрытый тест — подключаем по заявкам.</span>
          {:else}
            <button class="btn primary big fx" disabled={!hosts} onclick={() => create('start')}><Icon name="plus" size={18} />{mine.length ? 'Ещё сервер' : 'Создать сервер'}</button>
            <button class="btn glass big fx" onclick={() => call('open_url', { url: 'https://playvorda.ru/hosting' })}><Icon name="external" size={16} />Со сборкой модов</button>
          {/if}
        </div>
      </div>
      <div class="hv">
        <div class="stage" aria-hidden="true">
          <span class="glow"></span>
          <HostArt tone={mine.some((m) => m.state === 'running') ? 'ok' : mine.some((m) => m.state === 'starting' || m.state === 'creating') ? 'warn' : mine.length ? 'idle' : 'ok'} size={136} />
        </div>
        <div class="bal panel">
          <VordMark size={36} />
          <div>
            <span class="muted small">На балансе</span>
            <b class="mono">{wallet.balance.toLocaleString('ru-RU')}</b>
          </div>
          <button class="btn sm fx" onclick={() => (need = Math.max(wallet.prices.topupMin, 300))}><Icon name="plus" size={15} />Пополнить</button>
        </div>
      </div>
    </section>

    <!-- 1½. Пробник: «Попробовать бесплатно — 2 часа» (один раз на аккаунт, компьютер и лицензию) -->
    {#if trial?.ok}
      <section class="trial panel">
        <span class="tg"><Icon name="gift" size={22} /></span>
        <div class="tt">
          <b>Попробовать бесплатно — {trial.hours} {trial.hours === 1 ? 'час' : 'часа'}</b>
          <p class="muted small">Пробный сервер: ванилла или лёгкие плагины, до 4 игроков, без вордов. Время кончится — сервер уснёт и сохранит мир, а продлить можно за ворды.</p>
        </div>
        <button class="btn primary fx" onclick={() => create('trial')}><Icon name="play" size={16} />Попробовать</button>
      </section>
    {:else if trial && !trial.ok && trial.why && trial.why !== 'email'}
      <!-- 29.11 (владелец: «почему нет испытательного сервера»): раньше карточка просто пропадала — теперь причина -->
      <section class="trial panel dim">
        <span class="tg"><Icon name="gift" size={22} /></span>
        <div class="tt">
          <b>Бесплатный пробный сервер уже использован</b>
          <p class="muted small">{({ account: 'Его уже брали на этом аккаунте — пробник даётся один раз.', device: 'С этого компьютера его уже брали.', computer: 'С этого компьютера его уже брали — даже с другого аккаунта он не повторяется.', license: 'С этой лицензией Minecraft его уже брали на другом аккаунте.', address: 'С этого адреса его недавно уже брали.' } as Record<string, string>)[trial.why] ?? 'Пробник даётся один раз.'} Свой сервер — за ворды по часам, пока спит — бесплатно.</p>
        </div>
      </section>
    {:else if trial?.why === 'email'}
      <section class="trial panel dim">
        <span class="tg"><Icon name="gift" size={22} /></span>
        <div class="tt">
          <b>Пробный сервер на {trial.hours} часа — бесплатно</b>
          <p class="muted small">Подтверди почту в профиле VORDA — и пробный сервер твой.</p>
        </div>
      </section>
    {/if}

    <!-- 2. Мои серверы -->
    {#if failed}
      <div class="panel miss">
        <Icon name="alert" size={22} />
        <div><b>Серверы не загрузились</b><p class="muted">Сайт VORDA не ответил. Проверь интернет.</p></div>
        <button class="btn fx" onclick={load}><Icon name="refresh" size={16} />Повторить</button>
      </div>
    {:else if hosts === null}
      <div class="sk"></div>
    {:else if mine.length}
      <section class="sec">
        <h2 class="lbl">Мои серверы · {mine.length}</h2>
        <div class="list">
          {#each mine as h, k (h.id)}
            <HostCard s={h} {k} onopen={() => go({ name: 'server', id: h.id })} onchange={patch} onshort={(n) => (need = Math.max(wallet.prices.topupMin, n))} />
          {/each}
        </div>
      </section>
    {/if}

    <!-- 3. Тарифы -->
    <section class="sec">
      <h2 class="lbl">Тарифы{#if plus} · с VORDA+ на 20 % дешевле{/if}</h2>
      <div class="plans">
        {#each HOST_PLANS as p, k (p.id)}
          <article class="plan panel" class:hot={p.id === 'company'} style:animation-delay="{k * 60}ms">
            {#if p.id === 'company'}<span class="rib">Берут чаще всего</span>{/if}
            <h3 class="disp">{p.name}</h3>
            <div class="price">
              <VordMark size={22} />
              <b class="mono">{rateOf(p.perHour)}</b>
              <span class="muted">/ час{#if plus && rateOf(p.perHour) < p.perHour}<s>{p.perHour}</s>{/if}</span>
            </div>
            <ul>
              <li><Icon name="memory" size={15} />{p.ram} ГБ памяти</li>
              <li><Icon name="friends" size={15} />до {p.players} игроков</li>
              <li><Icon name="cube" size={15} />{p.fits}</li>
            </ul>
            <p class="muted small">Вечер в 4 часа — {vords(rateOf(p.perHour) * 4)}.</p>
            <button class="btn fx" class:primary={p.id === 'company'} disabled={!hosts} onclick={() => create(p.id)}>{hosts && !enabled ? 'Оставить заявку' : `Создать «${p.name}»`}</button>
          </article>
        {/each}
      </div>
    </section>

    <!-- 4. Калькулятор -->
    <section class="sec calc panel">
      <div class="cl">
        <h2 class="lbl">Сколько это стоит</h2>
        <div class="seg" role="radiogroup" aria-label="Тариф для расчёта">
          {#each HOST_PLANS as p (p.id)}
            <button role="radio" aria-checked={calcPlan === p.id} class:on={calcPlan === p.id} onclick={() => (calcPlan = p.id)}>{p.name}</button>
          {/each}
        </div>
        <Slider label="Часов игры в неделю" bind:value={hours} min={1} max={60} step={1} format={(v) => `${v} ч`} />
      </div>
      <div class="cr" aria-live="polite">
        <div><span class="muted small">в неделю</span><b class="mono"><VordMark size={18} />{cost.week.toLocaleString('ru-RU')}</b></div>
        <div><span class="muted small">в месяц</span><b class="mono"><VordMark size={18} />{cost.month.toLocaleString('ru-RU')}</b></div>
        <p class="muted small">Твоего баланса хватит на {lasts}. Считаются только часы, когда на сервере кто-то играет.</p>
        <button class="btn sm fx" onclick={() => (need = Math.max(wallet.prices.topupMin, cost.month - wallet.balance, cost.week))}><Icon name="vord" size={15} />Пополнить на месяц</button>
      </div>
    </section>

    <!-- 5. Как это работает -->
    <section class="sec">
      <h2 class="lbl">Как это работает</h2>
      <div class="facts">
        {#each FACTS as f, k (f.title)}
          <div class="fact" style:animation-delay="{k * 50}ms">
            <span class="fi"><Icon name={f.icon} size={18} /></span>
            <b>{f.title}</b>
            <p class="muted">{f.text}</p>
          </div>
        {/each}
      </div>
    </section>

    <!-- 6. Вопросы -->
    <section class="sec">
      <h2 class="lbl">Частые вопросы</h2>
      <div class="faq">
        {#each FAQ as [q, a] (q)}
          <details>
            <summary>{q}<Icon name="down" size={16} /></summary>
            <p class="muted">{a}</p>
          </details>
        {/each}
      </div>
      <p class="muted small more">Не нашёл ответ? <button class="link" onclick={() => ui.ai('Как работает Сервер 24/7 в VORDA?')}>Спроси VORDA AI</button> · свой мир без оплаты — во вкладке <button class="link" onclick={() => go({ name: 'worlds' })}>«Миры»</button>.</p>
    </section>
  {/if}
</div>

{#if creating}
  <HostCreate
    plan={creating}
    trialOk={!!trial?.ok}
    onclose={() => (creating = null)}
    oncreated={(s) => {
      creating = null;
      if (hosts) hosts.items = [...hosts.items, s];
      sfx('ready');
      toasts.ok('Сервер создаётся', 'Пара минут — и он в сети. Пока сервер строится, ворды не списываются.');
      go({ name: 'server', id: s.id });
    }}
    onshort={(n) => ((creating = null), (need = Math.max(wallet.prices.topupMin, n)))}
  />
{/if}
{#if need !== null}
  <WalletSheet {need} onclose={() => ((need = null), load())} />
{/if}

<style>
  .sp {
    height: 100%;
    padding: 8px 32px 56px 48px;
    display: grid;
    align-content: start;
    gap: 28px;
  }
  .lbl {
    margin-bottom: 12px;
  }
  .small {
    font-size: 12.5px;
  }
  .link {
    color: var(--ac);
    text-decoration: underline;
  }

  /* ---------- 1½. Пробник: бесплатные часы ---------- */
  .trial {
    display: grid;
    grid-template-columns: auto minmax(0, 1fr) auto;
    align-items: center;
    gap: 16px;
    padding: 16px 20px;
    border-radius: 18px;
    border: 1px solid color-mix(in srgb, var(--ok) 45%, var(--line));
    background: linear-gradient(100deg, color-mix(in srgb, var(--ok) 12%, transparent), transparent 70%);
    animation: up 0.45s var(--ease) both;
  }
  .trial.dim {
    border-color: var(--line);
    background: none;
  }
  .trial .tg {
    display: grid;
    place-items: center;
    width: 44px;
    height: 44px;
    border-radius: 12px;
    color: var(--ok);
    background: color-mix(in srgb, var(--ok) 14%, transparent);
  }
  .trial .tt {
    display: grid;
    gap: 4px;
    min-width: 0;
  }
  .trial b {
    font-size: 16px;
  }
  @media (max-width: 720px) {
    .trial {
      grid-template-columns: auto minmax(0, 1fr);
    }
    .trial .btn {
      grid-column: 1 / -1;
    }
  }

  /* ---------- 1. Hero ---------- */
  .hero {
    display: grid;
    grid-template-columns: minmax(0, 1.25fr) minmax(260px, 0.75fr);
    align-items: center;
    gap: 24px;
    padding: 28px 32px;
    border-radius: 24px;
    background:
      radial-gradient(ellipse 60% 90% at 85% 40%, color-mix(in srgb, var(--ok) 10%, transparent), transparent 70%),
      linear-gradient(160deg, rgba(22, 27, 36, 0.92), rgba(12, 14, 19, 0.92));
    border: 1px solid var(--line);
    animation: up 0.45s var(--ease) both;
  }
  .ht {
    display: grid;
    gap: 10px;
  }
  .ht h1 {
    font-size: 44px;
    font-weight: 800;
    line-height: 1;
  }
  .lead {
    max-width: 520px;
    font-size: 16px;
    color: var(--ink-2);
  }
  .cta {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 10px;
    margin-top: 8px;
  }
  .hv {
    display: grid;
    justify-items: center;
    gap: 14px;
  }
  .stage {
    position: relative;
    display: grid;
    place-items: center;
    width: 200px;
    height: 170px;
  }
  .glow {
    position: absolute;
    left: 50%;
    bottom: 10px;
    width: 170px;
    height: 34px;
    transform: translateX(-50%);
    border-radius: 50%;
    background: radial-gradient(ellipse, color-mix(in srgb, var(--ok) 35%, transparent), transparent 70%);
  }
  /* блок мягко «дышит» вверх-вниз — только transform */
  .stage :global(.art) {
    animation: float 4s ease-in-out infinite;
  }
  .bal {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 10px 12px;
    border-radius: 14px;
  }
  .bal div {
    display: grid;
    line-height: 1.1;
  }
  .bal b {
    font-size: 22px;
  }

  /* ---------- секции ---------- */
  .sec {
    display: grid;
  }
  .list {
    display: grid;
    gap: 10px;
  }
  .plans {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(240px, 1fr));
    gap: 14px;
  }
  .plan {
    position: relative;
    display: grid;
    gap: 12px;
    align-content: start;
    padding: 20px;
    border-radius: 18px;
    transition:
      transform var(--t-el) var(--ease),
      border-color var(--t-el);
    animation: pop 0.4s var(--ease) both;
  }
  .plan:hover {
    transform: translateY(-3px);
    border-color: var(--line-2);
  }
  .plan.hot {
    border-color: var(--ac-line);
    background: linear-gradient(180deg, var(--ac-soft), transparent 60%), var(--glass-solid);
  }
  .rib {
    position: absolute;
    top: -10px;
    right: 16px;
    padding: 3px 10px;
    border-radius: 99px;
    background: var(--ac);
    color: var(--ac-ink);
    font-size: 11px;
    font-weight: 800;
  }
  .plan h3 {
    font-size: 20px;
    font-weight: 800;
  }
  .price {
    display: flex;
    align-items: baseline;
    gap: 6px;
  }
  .price b {
    font-size: 32px;
    font-weight: 800;
    line-height: 1;
  }
  .price s {
    margin-left: 6px;
    opacity: 0.6;
  }
  .plan ul {
    display: grid;
    gap: 6px;
    margin: 0;
    padding: 0;
    list-style: none;
    font-size: 13.5px;
    color: var(--ink-2);
  }
  .plan li {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .plan .btn {
    justify-self: stretch;
  }

  /* ---------- калькулятор ---------- */
  .calc {
    grid-template-columns: minmax(0, 1.2fr) minmax(240px, 0.8fr);
    gap: 24px;
    padding: 20px 24px;
    border-radius: 18px;
  }
  .cl {
    display: grid;
    gap: 14px;
    align-content: start;
  }
  .cl .lbl {
    margin: 0;
  }
  .seg {
    display: inline-flex;
    width: fit-content;
    padding: 3px;
    border-radius: 12px;
    background: var(--fill);
  }
  .seg button {
    padding: 7px 14px;
    border-radius: 9px;
    font-weight: 700;
    font-size: 13px;
    color: var(--ink-3);
    transition:
      background-color var(--t-micro),
      color var(--t-micro);
  }
  .seg button.on {
    background: var(--bg-3);
    color: var(--ink);
    box-shadow: 0 1px 0 rgba(255, 255, 255, 0.06) inset;
  }
  .cr {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 10px 16px;
    align-content: start;
  }
  .cr div {
    display: grid;
    gap: 2px;
  }
  .cr b {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    font-size: 26px;
    font-weight: 800;
  }
  .cr p,
  .cr .btn {
    grid-column: 1 / -1;
  }
  .cr .btn {
    justify-self: start;
  }

  /* ---------- как это работает ---------- */
  .facts {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(220px, 1fr));
    gap: 12px;
  }
  .fact {
    display: grid;
    gap: 6px;
    align-content: start;
    padding: 16px;
    border-radius: 16px;
    background: rgba(255, 255, 255, 0.03);
    border: 1px solid var(--line);
    animation: pop 0.4s var(--ease) both;
  }
  .fi {
    display: grid;
    place-items: center;
    width: 36px;
    height: 36px;
    border-radius: 10px;
    background: var(--ac-soft);
    color: var(--ac);
  }
  .fact p {
    font-size: 13px;
  }

  /* ---------- вопросы ---------- */
  .faq {
    display: grid;
    gap: 8px;
  }
  details {
    border-radius: 14px;
    background: rgba(255, 255, 255, 0.03);
    border: 1px solid var(--line);
  }
  summary {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    padding: 14px 16px;
    font-weight: 700;
    cursor: pointer;
    list-style: none;
  }
  summary::-webkit-details-marker {
    display: none;
  }
  summary :global(svg) {
    flex: none;
    color: var(--ink-3);
    transition: transform var(--t-el) var(--ease);
  }
  details[open] summary :global(svg) {
    transform: rotate(180deg);
  }
  details p {
    padding: 0 16px 14px;
    font-size: 13.5px;
  }
  .more {
    margin-top: 10px;
  }

  .miss {
    display: flex;
    align-items: center;
    gap: 14px;
    padding: 16px;
  }
  .miss > div {
    flex: 1;
  }
  .sk {
    height: 96px;
    border-radius: 16px;
    background: var(--fill);
    animation: pulse 1.4s infinite;
  }
  .hero-sk {
    height: 220px;
  }
  @keyframes float {
    50% {
      transform: translateY(-6px);
    }
  }
  :global(:root[data-gfx='low']) .stage :global(.art) {
    animation: none;
  }
  @media (max-width: 900px) {
    .sp {
      padding: 8px 16px 48px;
    }
    .hero,
    .calc {
      grid-template-columns: 1fr;
    }
    .ht h1 {
      font-size: 34px;
    }
  }
</style>
