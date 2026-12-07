<script lang="ts">
  // Верхняя панель (ТЗ §4): логотип · Главная · Сборки · Библиотека · Миры · Друзья ·
  // справа три группы: «капсула» быстрых действий (поиск, задания, уведомления) · ворды и VORDA AI · ты (аватар, часы, окно).
  // Окно без рамки — своя зона перетаскивания.
  import { tick, untrack } from 'svelte';
  import Icon from '../icons/Icon.svelte';
  import Logo from '../components/Logo.svelte';
  import MeAvatar from './MeAvatar.svelte';
  import { me } from '../state/me.svelte';
  import VordBalance from '../components/VordBalance.svelte';
  // «Ворды» и VORDA+ — окна по клику: грузятся при первом открытии, не в стартовом бандле
  const WalletModal = () => import('./WalletModal.svelte');
  const PlusSheet = () => import('./PlusSheet.svelte');
  import { wallet } from '../state/wallet.svelte';
  import { TOP_TABS, topOf, ROUTE_TITLE } from '../logic/routes';
  import { router, go } from '../state/router.svelte';
  import { app } from '../state/app.svelte';
  import { ui } from '../state/ui.svelte';
  import { prefs } from '../state/prefs.svelte';
  import { sleep } from '../state/sleep.svelte';
  import { win as winState } from '../state/window.svelte';
  import { clock } from '../logic/text';
  import { call, isTauri } from '../bridge';
  import { season } from '../state/season.svelte';
  import { chat } from '../state/chat.svelte';
  import { chatConcept } from '../state/chatConcept.svelte';
  import ChatInbox from '../components/ChatInbox.svelte';
  let inbox = $state(false);
  let inboxBtn = $state<HTMLElement>();

  let { balance = null, questsLeft = 0, questsReady = 0 }: { balance?: number | null; questsLeft?: number; questsReady?: number } = $props();

  const top = $derived(topOf(router.route));
  const sub = $derived(top === null || top !== router.route.name ? ROUTE_TITLE[router.route.name] : null);

  // Часы: тикают раз в минуту ровно на смене минуты; во сне таймер снят
  let now = $state(new Date());
  $effect(() => {
    if (sleep.asleep) return;
    now = new Date();
    let t: ReturnType<typeof setTimeout>;
    const tick = () => {
      now = new Date();
      t = setTimeout(tick, 60_000 - (Date.now() % 60_000) + 50);
    };
    t = setTimeout(tick, 60_000 - (Date.now() % 60_000) + 50);
    return () => clearTimeout(t);
  });
  const date = $derived(now.toLocaleDateString('ru-RU', { weekday: 'short', day: 'numeric', month: 'short' }));

  // Полоса под активным разделом: пересчёт при смене раздела, загрузке шрифта и изменении окна
  let els: HTMLButtonElement[] = $state([]);
  let ind = $state({ x: 0, w: 0, show: false });
  let relayout = $state(0);
  $effect(() => {
    void document.fonts?.ready.then(() => relayout++);
    const r = () => relayout++;
    addEventListener('resize', r);
    return () => removeEventListener('resize', r);
  });
  $effect(() => {
    relayout;
    const i = TOP_TABS.findIndex((t) => t.name === top);
    const el = els[i];
    // Прежнее положение читаем без подписки: иначе эффект пишет то, что читает, и зацикливается
    // (effect_update_depth_exceeded на разделах вне вкладок — «Настройки», «Профиль»)
    const prev = untrack(() => ind);
    ind = el ? { x: el.offsetLeft, w: el.offsetWidth, show: true } : { ...prev, show: false };
  });

  // Аватар — общий с профилем (state/me): тот же, что в «Профиле», и меняется сразу после смены там
  $effect(() => {
    if (app.account) void me.load();
  });

  // Кошелёк Мастерской (баланс, пополнение, история) — открывается из плашки вордов
  // Окно «Ворды» по центру: только пополнение и история (VORDA+ — в профиле)
  let walletView = $state<'topup' | 'history' | null>(null);
  let walletNeed = $state(0);
  let plusOpen = $state(false);
  const questTitle = $derived(questsReady ? `Задания недели: можно забрать награду (${questsReady})` : questsLeft ? `Задания недели: осталось ${questsLeft} — награда в вордах` : 'Задания недели: всё выполнено');
  const bellTitle = $derived(prefs.v.dnd ? 'Уведомления (включено «Не беспокоить»)' : app.unread ? `Уведомления: новых ${app.unread}` : 'Уведомления');

  const win = (action: 'minimize' | 'maximize' | 'close') => call('window_action', { action });

  // Шапка подстраивается под ширину окна (владелец 27.11: на узком окне пропадали часы и кнопки окна):
  // если не влезает — по ступеням: 1 — VORDA+ и VORDA AI одними значками, без даты; 2 — без слова VORDA, вкладки плотнее;
  // 3 — вкладки сворачиваются в меню «раздел ▾»; 4 — без кнопок VORDA+ и VORDA AI (VORDA+ есть в профиле, ворды — в капсуле баланса).
  // Аватар, часы и кнопки окна не сжимаются никогда.
  let bar = $state<HTMLElement>();
  let fit = $state(0);
  let fitting = false;
  let again = false;
  async function refit() {
    if (!bar) return;
    // окно поменялось посреди подгонки — пересчитать ещё раз, когда эта закончится
    if (fitting) return void (again = true);
    fitting = true;
    do {
      again = false;
      fit = 0;
      await tick();
      while (fit < 4 && bar.scrollWidth > bar.clientWidth + 1) {
        fit++;
        await tick();
      }
    } while (again);
    fitting = false;
    relayout++;
  }
  $effect(() => {
    if (!bar) return;
    // ResizeObserver и так срабатывает не чаще раза за кадр; повторы во время подгонки склеивает refit
    const ro = new ResizeObserver(() => void refit());
    ro.observe(bar);
    void document.fonts?.ready.then(() => refit());
    return () => ro.disconnect();
  });
  // ширина содержимого меняется и без смены окна: баланс пришёл, VORDA+, игра, подраздел
  $effect(() => {
    void balance, wallet.plus, app.game.state, sub;
    void tick().then(() => refit());
  });
  let tabsOpen = $state(false);
  const topLabel = $derived(TOP_TABS.find((t) => t.name === top)?.label ?? sub ?? 'Разделы');
</script>

<svelte:window onkeydown={(e) => e.key === 'Escape' && tabsOpen && (tabsOpen = false)} />

<header class="top" class:f1={fit >= 1} class:f2={fit >= 2} class:f3={fit >= 3} class:f4={fit >= 4} data-tauri-drag-region bind:this={bar}>
  <button class="brand fx tight" onclick={() => go({ name: 'home' })} aria-label="VORDA — на главную">
    <Logo size={26} winter={season.winter} />
    <span class="disp wm">VORDA</span>
  </button>

  {#if fit >= 3}
    <!-- узкое окно: вкладки — меню -->
    <div class="tabmenu">
      <button class="tab disp fx tight on" aria-haspopup="menu" aria-expanded={tabsOpen} onclick={() => (tabsOpen = !tabsOpen)}>{topLabel}<Icon name="down" size={14} /></button>
      {#if tabsOpen}
        <div class="tm-veil" onpointerdown={() => (tabsOpen = false)} aria-hidden="true"></div>
        <div class="tm panel" role="menu">
          {#each TOP_TABS as t (t.name)}
            <button class="tmi fx tight" role="menuitem" class:on={top === t.name} onclick={() => ((tabsOpen = false), go({ name: t.name } as never))}>{t.label}</button>
          {/each}
        </div>
      {/if}
    </div>
  {:else}
  <nav class="tabs" aria-label="Разделы">
    {#each TOP_TABS as t, i (t.name)}
      <button bind:this={els[i]} class="tab disp fx tight" class:on={top === t.name} class:gen={t.name === 'create'} aria-current={top === t.name ? 'page' : undefined} onclick={() => go({ name: t.name } as never)}>
        {t.label}
      </button>
    {/each}
    <span class="ind" class:show={ind.show} style:transform="translateX({ind.x}px)" style:width="{ind.w}px"></span>
  </nav>
  {/if}

  {#if sub}
    <div class="crumb" aria-live="polite">
      <Icon name="next" size={14} />
      <span>{sub}</span>
    </div>
  {/if}

  <div class="grow" data-tauri-drag-region></div>

  {#if app.game.state === 'running'}
    <!-- L14: лаунчер разбужен во время игры — чип возвращает к экрану игры (там же «Закрыть игру») -->
    <button class="ingame" onclick={() => sleep.backToGame()} title="Minecraft открыт — к экрану игры"><span class="dot ok"></span>В игре<Icon name="moon" size={13} /></button>
  {/if}

  <!-- 1. Задания и уведомления — одна капсула (поиск убран по решению владельца) -->
  <div class="cap" role="group" aria-label="Быстрые действия">
    <!-- концепция 1 (пожелание из TG): «Сообщения» — переписки с друзьями из любого экрана -->
    {#if chatConcept.mode === '1'}
      <span class="msgw">
        <button bind:this={inboxBtn} class="cb fx tight" class:on={inbox} onclick={() => (inbox = !inbox)} title="Сообщения" aria-label="Сообщения" aria-expanded={inbox}>
          <Icon name="message" size={18} />
          {#if chat.total}<span class="badge mono">{chat.total}</span>{/if}
        </button>
        {#if inbox}<ChatInbox onclose={() => (inbox = false)} opener={inboxBtn} />{/if}
      </span>
    {/if}
    <!-- 07.12 «Подарок»: своя ссылка «Приведи друга» и программа контент-мейкеров (shell/ReferralGift.svelte) -->
    <button class="cb fx tight" class:on={ui.overlay === 'referral'} onclick={() => ((ui.giftTab = 'friends'), ui.open('referral'))} title="Подарок: позови друга — ворды вам обоим" aria-label="Подарок: позови друга">
      <Icon name="gift" size={18} />
    </button>
    <!-- «Задания» 2.0 (quests-v2): флажок открывает страницу «Задания» (Тропа сезона, Вдвоём, Испытания) -->
    <button class="cb fx tight" class:on={router.route.name === 'quests' || ui.overlay === 'quests'} onclick={() => (ui.close(), go({ name: 'quests' }))} title={questTitle} aria-label={questTitle}>
      <Icon name="quest" size={18} />
      {#if questsReady}<span class="badge mono gift">{questsReady}</span>{:else if questsLeft}<span class="badge mono">{questsLeft}</span>{/if}
    </button>
    <button class="cb fx tight" class:on={ui.overlay === 'notifications'} onclick={() => ui.open('notifications')} title={bellTitle} aria-label={bellTitle}>
      <Icon name={prefs.v.dnd ? 'bellOff' : 'bell'} size={18} />
      {#if app.unread}<span class="badge mono">{app.unread}</span>{/if}
    </button>
  </div>

  <!-- Обновление скачано (владелец 29.11: «показывать на главном экране или на панели… кнопка перезапустить») -->
  {#if app.update?.ready}
    <button class="upd fx tight" onclick={() => app.restartForUpdate()} title="Готова версия {app.update.latest} — лаунчер перезапустится за пару секунд, сборки и миры не трогаются" aria-label="Обновить лаунчер до {app.update.latest}">
      <Icon name="download" size={16} /><span><b>Обновление {app.update.latest}</b><em>{app.updating ? 'Ставим…' : 'Перезапустить'}</em></span>
    </button>
  {/if}
  <!-- 2. Ворды и помощник -->
  {#if balance !== null}
    <VordBalance {balance} onopen={() => (walletView = 'topup')} ontopup={() => (walletView = 'topup')} />
  {/if}
  <!-- VORDA+ на видном месте (22.11): без подписки — золотая кнопка, с подпиской — спокойная метка «V+» -->
  <button class="vp fx tight" class:on={wallet.plus} onclick={() => (plusOpen = true)} title={wallet.plus ? 'VORDA+ активна — срок и продление' : 'VORDA+: весь Skin+, мир на 7 игроков, −20% на сервер, AI ×2'} aria-label="VORDA+">
    <Icon name="crown" size={16} tone="mono" /><span class="disp">{wallet.plus ? 'V+' : 'VORDA+'}</span>
  </button>
  <button class="ai fx tight" class:on={ui.overlay === 'ai'} onclick={() => ui.ai()} title="VORDA AI — почему лагает, почему вылетело, что поставить" aria-label="VORDA AI">
    <span class="aic"><Logo size={20} /></span><span class="ait">VORDA AI</span>
  </button>

  <span class="sep" aria-hidden="true"></span>

  <!-- 3. Ты: аватар, время, окно -->
  <button class="me fx tight" class:on={ui.overlay === 'menu'} onclick={() => ui.open('menu')} title="{app.account?.nick ?? 'Профиль'} — профиль, игровые аккаунты, выход" aria-label="Меню профиля: {app.account?.nick}" aria-haspopup="menu">
    <MeAvatar />
  </button>
  <div class="clock" aria-label="Время {clock(now, prefs.v.clock24)}">
    <span class="mono t">{clock(now, prefs.v.clock24)}</span>
    <span class="d">{date}</span>
  </div>
  <button class="wb fs" onclick={() => winState.toggle()} title={winState.full ? 'Выйти из полноэкранного режима (F11)' : 'Лаунчер на весь экран (F11)'} aria-label={winState.full ? 'Выйти из полноэкранного режима' : 'Лаунчер на весь экран'} aria-pressed={winState.full}>
    <Icon name={winState.full ? 'fullscreenExit' : 'fullscreen'} size={16} />
  </button>
  {#if isTauri}
    <div class="win">
      <button class="wb" onclick={() => win('minimize')} aria-label="Свернуть" title="Свернуть"><Icon name="minus" size={16} /></button>
      <button class="wb close" onclick={() => win('close')} aria-label="Закрыть лаунчер" title="Закрыть"><Icon name="x" size={16} /></button>
    </div>
  {/if}
</header>

{#if walletView}
  {#await WalletModal() then M}
    <M.default view={walletView} need={walletNeed} onclose={() => ((walletView = null), (walletNeed = 0))} />
  {/await}
{/if}
{#if plusOpen}
  {#await PlusSheet() then M}
    <M.default
      onclose={() => (plusOpen = false)}
      ontopup={(months: number, rub: number) => ((plusOpen = false), (walletView = 'topup'), void wallet.topup(rub, { plusMonths: months }))}
      onshort={(n: number) => ((plusOpen = false), (walletNeed = n), (walletView = 'topup'))}
    />
  {/await}
{/if}

<style>
  .top {
    position: relative;
    z-index: var(--z-top);
    display: flex;
    align-items: center;
    gap: 8px;
    height: var(--top-h);
    padding: 0 16px 0 24px;
    flex: none;
  }
  .brand {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 6px 8px;
    margin-right: 12px;
    border-radius: var(--r1);
  }
  .wm {
    font-size: 15px;
    font-weight: 800;
    letter-spacing: 0.08em;
  }

  /* ---------- Главное меню: крупнее, объёмнее, активный пункт подсвечен ---------- */
  .tabs {
    position: relative;
    display: flex;
    gap: 2px;
  }
  .tab {
    position: relative;
    height: 40px;
    padding: 0 15px;
    border-radius: 10px;
    font-size: 14px;
    font-weight: 600;
    letter-spacing: 0.01em;
    white-space: nowrap;
    color: rgba(244, 242, 238, 0.66);
    text-shadow: 0 1px 0 rgba(0, 0, 0, 0.55), 0 4px 14px rgba(0, 0, 0, 0.45);
    transition:
      color var(--t-el),
      background-color var(--t-el),
      transform var(--t-micro) var(--ease);
  }
  .tab:hover {
    color: #fff;
    background: rgba(255, 255, 255, 0.06);
    transform: translateY(-1px);
  }
  .tab.on {
    color: #fff;
    background:
      radial-gradient(120% 140% at 50% 120%, color-mix(in srgb, var(--ac) 30%, transparent), transparent 70%),
      linear-gradient(180deg, rgba(255, 255, 255, 0.09), rgba(255, 255, 255, 0.02));
    box-shadow: inset 0 1px 0 rgba(255, 255, 255, 0.12);
    text-shadow: 0 0 18px color-mix(in srgb, var(--ac) 55%, transparent), 0 1px 0 rgba(0, 0, 0, 0.5);
  }
  /* «Создать» (Genesis): медь → патина → аметист переливается по буквам */
  .tab.gen {
    background-image: linear-gradient(100deg, #f2a36c, #ffd2ad 30%, #6be0c4 55%, #b79cff 80%, #f2a36c);
    background-size: 220% 100%;
    -webkit-background-clip: text;
    background-clip: text;
    color: transparent;
    text-shadow: none;
    animation: genShine 7s linear infinite;
  }
  .tab.gen.on {
    filter: drop-shadow(0 0 10px color-mix(in srgb, #6be0c4 45%, transparent));
  }
  @keyframes genShine {
    to {
      background-position: 220% 0;
    }
  }
  .ind {
    position: absolute;
    left: 0;
    bottom: -6px;
    height: 3px;
    border-radius: 3px;
    background: linear-gradient(90deg, transparent, var(--ac) 18%, color-mix(in srgb, var(--ac) 60%, #fff) 50%, var(--ac) 82%, transparent);
    box-shadow: 0 0 12px color-mix(in srgb, var(--ac) 70%, transparent);
    opacity: 0;
    transition:
      transform var(--t-panel) var(--ease),
      width var(--t-panel) var(--ease),
      opacity var(--t-el);
  }
  .ind.show {
    opacity: 1;
  }
  .crumb {
    display: flex;
    align-items: center;
    gap: 6px;
    margin-left: 6px;
    color: var(--ink-2);
    font-weight: 700;
    animation: fadeIn var(--t-el) both;
  }
  .grow {
    flex: 1;
    align-self: stretch;
  }
  .ingame {
    display: flex;
    align-items: center;
    gap: 8px;
    height: 30px;
    padding: 0 10px;
    border-radius: var(--r1);
    background: var(--ok-soft);
    color: var(--ok);
    font-size: 12px;
    font-weight: 800;
    transition: background-color var(--t-micro);
  }
  .ingame:hover {
    background: color-mix(in srgb, var(--ok) 26%, transparent);
  }

  /* ---------- 1. Капсула быстрых действий ---------- */
  .msgw {
    position: relative;
    display: inline-flex;
  }
  .cap {
    display: flex;
    align-items: center;
    height: 42px;
    padding: 3px;
    border-radius: 14px;
    background: rgba(10, 11, 15, 0.55);
    border: 1px solid var(--line);
    box-shadow: inset 0 1px 0 rgba(255, 255, 255, 0.05);
  }
  .cb {
    position: relative;
    display: grid;
    place-items: center;
    width: 38px;
    height: 34px;
    border-radius: 10px;
    color: var(--ink-2);
    transition:
      background-color var(--t-el),
      color var(--t-el);
  }
  .cb + .cb::before {
    content: '';
    position: absolute;
    left: -1px;
    top: 9px;
    bottom: 9px;
    width: 1px;
    background: var(--line);
  }
  .cb:hover,
  .cb.on {
    background: var(--fill-2);
    color: #fff;
  }
  .cb:hover::before,
  .cb.on::before,
  .cb:hover + .cb::before,
  .cb.on + .cb::before {
    opacity: 0;
  }
  .badge {
    position: absolute;
    top: 1px;
    right: 1px;
    min-width: 16px;
    height: 16px;
    padding: 0 4px;
    border-radius: 8px;
    background: var(--ac);
    color: var(--ac-ink);
    font-size: 10px;
    font-weight: 800;
    display: grid;
    place-items: center;
    box-shadow: 0 0 0 2px rgba(10, 11, 15, 0.9);
  }

  /* награда ждёт — зелёный пульсирующий счётчик */
  .badge.gift {
    background: #2ed3a7;
    color: #0b1310;
    animation: giftPulse 1.8s ease-in-out infinite;
  }
  @keyframes giftPulse {
    50% {
      box-shadow: 0 0 0 2px rgba(10, 11, 15, 0.9), 0 0 12px rgba(46, 211, 167, 0.8);
    }
  }

  /* ---------- 2. Ворды, VORDA+ и VORDA AI ---------- */
  .upd { display: inline-flex; align-items: center; gap: 8px; height: 36px; padding: 0 12px; border-radius: 11px; border: 1px solid color-mix(in srgb, #5df09a 55%, transparent); background: linear-gradient(180deg, color-mix(in srgb, #5df09a 22%, transparent), color-mix(in srgb, #5df09a 8%, transparent)); color: #d9ffe8; cursor: pointer; animation: updGlow 2.4s ease-in-out infinite; }
  .upd span { display: grid; line-height: 1.1; text-align: left; }
  .upd b { font-size: 12px; }
  .upd em { font-style: normal; font-size: 11px; color: #8ff5bb; }
  .upd:hover { background: color-mix(in srgb, #5df09a 28%, transparent); }
  @keyframes updGlow { 0%, 100% { box-shadow: 0 0 0 0 color-mix(in srgb, #5df09a 0%, transparent); } 50% { box-shadow: 0 0 18px -2px color-mix(in srgb, #5df09a 55%, transparent); } }
  @media (prefers-reduced-motion: reduce) { .upd { animation: none; } }
  .vp {
    position: relative;
    display: inline-flex;
    align-items: center;
    gap: 6px;
    height: 42px;
    padding: 0 14px;
    border-radius: 14px;
    font-size: 13px;
    font-weight: 800;
    white-space: nowrap;
    flex: none;
    overflow: hidden;
    color: #1a1305;
    background: linear-gradient(135deg, #fff0b3, #ffd66b 45%, #f2a93b);
    box-shadow: 0 4px 18px rgba(242, 169, 59, 0.35);
    transition: transform var(--t-micro) var(--ease);
  }
  .vp::after {
    content: '';
    position: absolute;
    inset: 0;
    background: linear-gradient(105deg, transparent 35%, rgba(255, 255, 255, 0.55) 50%, transparent 65%);
    transform: translateX(-120%);
    animation: vp-shine 6s ease-in-out infinite;
  }
  @keyframes vp-shine {
    0%,
    70% {
      transform: translateX(-120%);
    }
    100% {
      transform: translateX(120%);
    }
  }
  .vp:hover {
    transform: translateY(-1px);
  }
  /* подписка есть — без блика, тёмная плашка с золотом */
  .vp.on {
    color: #ffd66b;
    background: rgba(12, 13, 18, 0.82);
    border: 1px solid rgba(255, 214, 107, 0.45);
    box-shadow: none;
  }
  .vp.on::after {
    display: none;
  }
  :global(:root[data-gfx='low']) .vp::after {
    animation: none;
    display: none;
  }
  .ai {
    position: relative;
    display: inline-flex;
    align-items: center;
    gap: 8px;
    height: 42px;
    padding: 0 14px 0 6px;
    border-radius: 14px;
    font-size: 13px;
    font-weight: 800;
    white-space: nowrap;
    flex: none;
    color: #fff;
    background: rgba(12, 13, 18, 0.82);
    border: 1px solid rgba(91, 198, 250, 0.35);
    transition:
      transform var(--t-micro) var(--ease),
      box-shadow var(--t-el);
  }
  .aic {
    display: grid;
    place-items: center;
    width: 30px;
    height: 30px;
    border-radius: 10px;
    background: rgba(91, 198, 250, 0.12);
    box-shadow: inset 0 0 0 1px rgba(91, 198, 250, 0.35), 0 0 14px rgba(91, 198, 250, 0.25);
  }
  .ai:hover {
    transform: translateY(-1px);
    box-shadow: 0 6px 24px color-mix(in srgb, var(--ac) 30%, transparent);
  }
  .ai.on {
    background: rgba(91, 198, 250, 0.12);
    border-color: rgba(91, 198, 250, 0.6);
  }

  /* ---------- 3. Ты ---------- */
  .sep {
    width: 1px;
    height: 26px;
    margin: 0 4px;
    background: var(--line-2);
  }
  .me {
    padding: 2px;
    border-radius: 14px;
    transition: transform var(--t-micro) var(--ease);
  }
  .me:hover {
    transform: translateY(-1px);
  }
  .me:active {
    transform: translateY(1px);
  }
  .me.on {
    background: color-mix(in srgb, var(--ac) 22%, transparent);
  }
  .clock {
    display: grid;
    justify-items: end;
    line-height: 1.1;
    margin-left: 6px;
    min-width: 64px;
  }
  .clock .t {
    font-size: 17px;
    font-weight: 700;
  }
  .clock .d {
    font-size: 11px;
    color: var(--ink-3);
  }
  .wb {
    width: 34px;
    height: 30px;
    display: grid;
    place-items: center;
    border-radius: 6px;
    color: var(--ink-3);
  }
  .wb:hover {
    background: var(--fill-2);
    color: #fff;
  }
  .wb.close:hover {
    background: #c42b1c;
  }
  .fs {
    margin-left: 2px;
  }
  /* аватар, часы и кнопки окна — никогда не сжимаются */
  .me,
  .clock,
  .wb,
  .win {
    flex: none;
  }
  /* ступени подгонки ширины (refit) */
  .f1 .clock .d,
  .f1 .ait,
  .f1 .vp .disp,
  .f2 .wm,
  .f4 .vp,
  .f4 .ai {
    display: none;
  }
  .f1 .ai {
    padding: 0 6px;
  }
  .f2:not(.f3) .tab {
    padding: 0 8px;
    font-size: 13px;
  }
  .tabmenu {
    position: relative;
    flex: none;
  }
  .tabmenu .tab {
    display: inline-flex;
    gap: 6px;
    align-items: center;
  }
  .tm-veil {
    position: fixed;
    inset: 0;
    z-index: 1;
  }
  .tm {
    position: absolute;
    left: 0;
    top: calc(100% + 6px);
    z-index: 2;
    display: grid;
    min-width: 180px;
    padding: 6px;
    background: rgba(14, 15, 21, 0.97);
    box-shadow: 0 16px 40px rgba(0, 0, 0, 0.5);
  }
  .tmi {
    padding: 9px 12px;
    border-radius: 9px;
    text-align: left;
    font-size: 14px;
    font-weight: 600;
    color: var(--ink-2);
  }
  .tmi:hover,
  .tmi.on {
    color: #fff;
    background: rgba(255, 255, 255, 0.07);
  }
  .win {
    display: flex;
  }
  @media (max-width: 1360px) {
    .clock .d {
      display: none;
    }
  }
  /* L15: шестая вкладка «Сервер 24/7» — на окне 1280–1440 вкладки плотнее, слово VORDA у логотипа прячется */
  @media (max-width: 1440px) {
    .tab {
      padding: 0 10px;
      font-size: 13px;
    }
  }
  @media (max-width: 1366px) {
    .wm {
      display: none;
    }
  }
  @media (max-width: 1180px) {
    .ait {
      display: none;
    }
    .ai {
      padding: 0 6px;
    }
    .tab {
      padding: 0 11px;
      font-size: 13px;
    }
  }
</style>
