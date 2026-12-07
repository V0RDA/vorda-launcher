<script lang="ts">
  import { onMount, untrack } from 'svelte';
  import Scene from './lib/scene/Scene.svelte';
  import IntroCarousel from './lib/scene/IntroCarousel.svelte';
  import TopBar from './lib/shell/TopBar.svelte';
  import PageHost from './lib/components/PageHost.svelte';
  import Toast from './lib/components/Toast.svelte';
  import Logo from './lib/components/Logo.svelte';
  import KeyHints from './lib/shell/KeyHints.svelte';
  import { app } from './lib/state/app.svelte';
  import { prefs } from './lib/state/prefs.svelte';
  import { perf } from './lib/state/perf.svelte';
  import { sleep } from './lib/state/sleep.svelte';
  import { pointer } from './lib/state/pointer.svelte';
  import { router } from './lib/state/router.svelte';
  import { toasts } from './lib/state/toasts.svelte';
  import { ui } from './lib/state/ui.svelte';
  import { audio } from './lib/sound/audio';
  import { cardFx } from './lib/fx/particles';
  import { installKeys } from './lib/shell/keys';
  import { prefetchTop, loadPage } from './lib/pages';
  import { wallet } from './lib/state/wallet.svelte';
  import { links } from './lib/state/links.svelte';
  import { filmingUi } from './lib/filming/state.svelte';
  import { layers } from './lib/logic/layers';
  import { presence } from './lib/state/presence.svelte';
  import { quests } from './lib/state/quests.svelte';
  import { labs, loadPulseCard } from './lib/state/labs.svelte';
  import { loadWatchHost } from './lib/watch/flag';
  import { loadVoiceDock } from './lib/voice/flag';
  import { inviteLink } from './lib/invite/invite.svelte';
  import { challenges } from './lib/state/challenges.svelte';
  import { chatConcept } from './lib/state/chatConcept.svelte';
  import { chat } from './lib/state/chat.svelte';
  import ChatMini from './lib/components/ChatMini.svelte';
  import FriendsDock from './lib/components/FriendsDock.svelte';
  import { season } from './lib/state/season.svelte';
  import { homeBg } from './lib/backgrounds/homeBg.svelte';
  import Snow from './lib/fx/Snow.svelte';
  import Garland from './lib/fx/Garland.svelte';
  import { tour } from './lib/tour/state.svelte';
  import { offerLightMode, WEAK_PC_KEY } from './lib/logic/weakPc';

  let splash = $state(true);
  // Приветствие (волна 3): один раз за открытие лаунчера, после заставки; первый вход аккаунта — своё
  let welcome = $state<null | { first: boolean }>(null);
  let welcomed = false;

  onMount(() => {
    // концепции быстрого чата: друзья и непрочитанные — только если концепция включена
    if (chatConcept.mode) chatConcept.start();
    installKeys();
    // Только в vite dev: переходы из консоли для ручных проверок
    if (import.meta.env.DEV) Object.assign(window, { __vordaGo: router.go.bind(router), __vordaUi: ui, __vordaSleep: sleep, __vordaApp: app });
    sleep.start();
    season.start();
    // ссылки vorda:// слушаем с самого старта: приглашение по ссылке видно и на экране входа
    void links.start();
    const unlock = () => audio.unlock();
    window.addEventListener('pointerdown', unlock, { capture: true });
    window.addEventListener('keydown', unlock, { capture: true });
    // Кнопки «Спросить VORDA AI» из тостов ядра
    window.addEventListener('vorda:ai', (e) => ui.ai((e as CustomEvent<string>).detail));
    const t0 = performance.now();
    void (async () => {
      await Promise.all([prefs.load(), app.boot(), loadPage('home')]);
      // Заставка не дольше, чем нужно: кубик успевает собраться (~0,9 с)
      const left = Math.max(0, 900 - (performance.now() - t0));
      setTimeout(() => (splash = false), left);
      void perf.measure();
      prefetchTop();
    })();
  });

  // Выход из аккаунта: приглашение по ссылке принадлежало ему — стираем код (аудит R2-10).
  // Приглашение, пришедшее до входа (аккаунта ещё не было), остаётся — его ждут на экране входа.
  let hadAccount = false;
  $effect(() => {
    const has = !!app.account;
    if (hadAccount && !has) untrack(() => inviteLink.close());
    hadAccount = has;
  });

  // Профиль: баланс и задания для верхней панели
  $effect(() => {
    if (!app.account) return;
    // Баланс вордов — из общего кошелька (Мастерская обновляет его после покупок и пополнений)
    void wallet.refresh();
    // Ссылки vorda:// (сборка друга, страница каталога): после входа — окно «Друг поделился» нужно вошедшему
    void links.start();
    links.flush();
    void quests.load();
  });

  // Настройки → подсистемы
  $effect(() => {
    audio.sfxOn = prefs.v.sfx;
    audio.sfxVol = prefs.v.sfxVolume / 100;
    audio.musicOn = prefs.v.music;
    audio.musicVol = prefs.v.musicVolume / 100;
    audio.syncMusic();
  });
  $effect(() => {
    toasts.dnd = prefs.v.dnd;
  });
  // Статус для друзей: раздел, игра и кого пускает открытый мир (лаунчер шлёт сам)
  $effect(() => {
    void router.route;
    void app.game.state;
    void presence.linkGuests;
    if (app.account) untrack(() => presence.sync());
    else untrack(() => presence.stop());
  });
  // Смена раздела: меню и выпадающие списки закрываются, панели тоже (уведомления, меню аватара, Центр управления…)
  $effect(() => {
    router.route;
    untrack(() => {
      layers.closePopups();
      if (ui.overlay) ui.overlay = null;
    });
  });
  // Окно свернули — лёгкие панели закрываются (меню, уведомления, задания, Центр управления, поиск);
  // VORDA AI и «Добавить сборку» остаются: там может быть начатый разговор или ввод
  onMount(() => {
    const hide = () => {
      if (document.hidden && ui.overlay && ui.overlay !== 'ai' && ui.overlay !== 'add') ui.overlay = null;
    };
    document.addEventListener('visibilitychange', hide);
    return () => document.removeEventListener('visibilitychange', hide);
  });
  $effect(() => {
    const on = prefs.v.sleepEnabled;
    // untrack: иначе эффект зависит от sleep.reason и будит лаунчер сразу после засыпания
    untrack(() => sleep.setEnabled(on));
  });
  $effect(() => {
    perf.level;
    perf.apply();
  });
  // Зимняя тема: data-season на корне (снежная шапка логотипа, зимние акценты в CSS)
  $effect(() => season.apply(season.winter));
  $effect(() => {
    cardFx.setEnabled(perf.particles && prefs.v.cardEffects && !sleep.asleep);
  });
  $effect(() => {
    if (perf.rich && perf.motion && !sleep.asleep) pointer.start();
    else pointer.stop();
  });

  const signedIn = $derived(!!app.account);
  // Слабый ПК — предложить выключить анимации (владелец 27.11). «Не сейчас» помнится 14 дней.
  let weakClosed = $state(false);
  const snoozedAt = (() => {
    try {
      return Number(localStorage.getItem(WEAK_PC_KEY)) || null;
    } catch {
      return null;
    }
  })();
  const weakOffer = $derived(
    !weakClosed && !splash && signedIn && prefs.loaded && prefs.v.onboarded &&
      offerLightMode({ weakSystem: !!app.system?.weak, measured: perf.measured, gfx: prefs.v.gfx, motion: perf.motion, snoozedAt, now: Date.now() }),
  );
  $effect(() => {
    if (splash || !app.account || !prefs.loaded || !prefs.v.onboarded || welcomed) return;
    welcomed = true;
    const key = 'vorda.ui.greeted.' + app.account.id;
    let first = false;
    try {
      first = !localStorage.getItem(key);
      localStorage.setItem(key, '1');
    } catch {
      /* нет хранилища — считаем возвращением */
    }
    welcome = { first };
    // Первый вход аккаунта на этом ПК — предложить обучение «где что» (владелец, 26.11)
    if (first) tour.offer(app.account.id);
    // Переезд: один раз на этом ПК тихо ищем другие лаунчеры и предлагаем перенести сборки (docs/handoff/migrate.md)
    setTimeout(() => void import('./lib/migrate/migrate.svelte').then((m) => m.offerOnce()), 5000);
  });
  const needOnboarding = $derived(signedIn && prefs.loaded && !prefs.v.onboarded);
  // Окно скрыто — фон выгружен совсем (его не видно).
  // L14: идёт игра (лаунчер спит над игрой или игрок вернулся в него) — фон статичным кадром: без анимации,
  // частиц и снега (FPS игре), но не чёрный экран (баг 27.11).
  const deepSleep = $derived(sleep.reason === 'hidden');
  const frozen = $derived(sleep.reason === 'game' || app.game.state === 'running');
  const home = $derived(router.route.name === 'home');
  const sceneOf = $derived(ui.scene ?? (app.current ? { id: app.current.packId ?? app.current.slug, cover: app.current.cover, effect: app.current.effect } : { id: null, cover: null, effect: 'none' as const }));
</script>

<div class="root" class:asleep={sleep.asleep}>
  {#if deepSleep}
    <!-- окно скрыто: сцена выгружена -->
  {:else if !splash && (!signedIn || needOnboarding)}
    <!-- вводные экраны: своя сборка ещё не выбрана — живая витрина сборок VORDA -->
    <IntroCarousel />
  {:else}
    {#if homeBg.active && !ui.scene}
      <!-- игрок сменил фон главной (кнопка «Фон» на главной): живая сцена VORDA или свой файл; на других страницах — статичный кадр под затемнением -->
      {#await import('./lib/backgrounds/HomeBackdrop.svelte')}
        <Scene id={sceneOf.id} cover={sceneOf.cover} effect={sceneOf.effect} calm={!home} {frozen} />
      {:then M}
        <M.default calm={!home} {frozen} />
      {/await}
    {:else}
      <Scene id={sceneOf.id} cover={sceneOf.cover} effect={sceneOf.effect} calm={!home && (!ui.scene || !!ui.scene.calm)} {frozen} />
    {/if}
  {/if}

  {#if season.winter && !deepSleep && !frozen && !splash}
    <!-- зима: иней по углам и снег — один canvas на окно, между сценой и страницами -->
    <div class="frost" aria-hidden="true"></div>
    <Snow density={home && signedIn ? 1 : 0.5} />
  {/if}

  {#if splash}
    <button class="splash" onclick={() => (splash = false)} aria-label="Пропустить заставку">
      <span class="line" aria-hidden="true"></span>
      <Logo size={112} assemble />
      <span class="word disp" aria-hidden="true">VORDA</span>
    </button>
  {:else if !signedIn}
    {#await import('./lib/auth/Auth.svelte') then M}
      <M.default />
    {/await}
  {:else if needOnboarding}
    {#await import('./lib/auth/Onboarding.svelte') then M}
      <M.default />
    {/await}
  {:else}
    <div class="shell" inert={!!ui.overlay}>
      <TopBar balance={wallet.data ? wallet.balance : null} questsReady={quests.ready} questsLeft={quests.active} />
      {#if season.winter}<Garland />{/if}
      <PageHost />
    </div>

    {#if ui.overlay === 'control'}
      {#await import('./lib/shell/ControlCenter.svelte') then M}<M.default />{/await}
    {:else if ui.overlay === 'search'}
      {#await import('./lib/shell/Search.svelte') then M}<M.default />{/await}
    {:else if ui.overlay === 'ai'}
      {#await import('./lib/shell/AiPanel.svelte') then M}<M.default />{/await}
    {:else if ui.overlay === 'notifications'}
      {#await import('./lib/shell/Notifications.svelte') then M}<M.default />{/await}
    {:else if ui.overlay === 'menu'}
      {#await import('./lib/shell/AccountMenu.svelte') then M}<M.default />{/await}
    {:else if ui.overlay === 'quests'}
      {#await import('./lib/shell/Quests.svelte') then M}<M.default />{/await}
    {:else if ui.overlay === 'pass'}
      {#await import('./lib/shell/BattlePass.svelte') then M}<M.default />{/await}
    {:else if ui.overlay === 'gifts'}
      {#await import('./lib/shell/Gifts.svelte') then M}<M.default />{/await}
    {:else if ui.overlay === 'add'}
      {#await import('./lib/shell/AddSheet.svelte') then M}<M.default />{/await}
    {:else if ui.overlay === 'referral'}
      {#await import('./lib/shell/ReferralGift.svelte') then M}<M.default />{/await}
    {:else if ui.overlay === 'migrate'}
      {#await import('./lib/migrate/MigrateSheet.svelte') then M}<M.default />{/await}
    {/if}

    <!-- по ключу: при ответе карточка размонтируется целиком, а не получает пустое приглашение -->
    {#each app.invites.slice(0, 1) as inv (inv.id)}
      {#await import('./lib/shell/InviteCard.svelte') then M}<M.default invite={inv} />{/await}
    {/each}
    {#if app.blocked}
      {#await import('./lib/shell/ModsBlocked.svelte') then M}<M.default slug={app.blocked.slug} summary={app.blocked.summary} />{/await}
    {/if}
    <!-- концепции быстрого чата (?chat=1|2|3, state/chatConcept): док друзей, мини-окно чата поверх экранов -->
    {#if chatConcept.mode && app.account && router.route.name !== 'friends'}
      {#if chatConcept.mode === '2'}<FriendsDock />{/if}
      {#if chat.peer}<ChatMini side={chatConcept.mode === '2' ? 'dock' : 'right'} />{/if}
    {/if}
    {#if app.linkAsk}
      {#await import('./lib/shell/LinkAsk.svelte') then M}<M.default />{/await}
    {/if}
    {#if app.friendSetup}
      {#await import('./lib/shell/FriendSetup.svelte') then M}<M.default />{/await}
    {/if}
    {#if app.nexusAsk}
      {#await import('./lib/shell/NexusAsk.svelte') then M}<M.default />{/await}
    {/if}
    {#if app.boostOffer}
      {#await import('./lib/shell/BoostOffer.svelte') then M}<M.default />{/await}
    {/if}
    <!-- Пульс сборки: карточка после игры с лагами (сама слушает событие 'pulse'). Только в сборке с VITE_VORDA_PULSE=1
         и когда тестер включил его (labs.json) — иначе её кода нет в бандле. -->
    {#if loadPulseCard && labs.pulse}
      {#await loadPulseCard() then M}<M.default />{/await}
    {/if}
    <!-- Испытание: после игры — «Сверяем результат…», затем время, место, награда, таблица недели -->
    {#if challenges.run && (challenges.run.phase === 'checking' || challenges.run.phase === 'result' || challenges.run.phase === 'error')}
      {#await import('./lib/components/ChallengeResult.svelte') then M}<M.default />{/await}
    {/if}
    {#if app.crash}
      {#await import('./lib/shell/CrashCard.svelte') then M}<M.default crash={app.crash} floating onclose={() => (app.crash = null)} />{/await}
    {/if}
    {#if ui.fix}
      {#await import('./lib/shell/AiFix.svelte') then M}<M.default slug={ui.fix.slug} fromCrash={ui.fix.fromCrash} />{/await}
    {/if}
    {#if filmingUi.open}
      {#await import('./lib/filming/Filming.svelte') then M}<M.default />{/await}
    {/if}
    {#if links.share}
      {#await import('./lib/shell/SharedPack.svelte') then M}<M.default code={links.share} />{/await}
    {/if}
    {#if ui.optimize}
      {#await import('./lib/shell/Optimize.svelte') then M}<M.default slug={ui.optimize} />{/await}
    {/if}
    {#if ui.sharePack}
      {#await import('./lib/shell/SharePack.svelte') then M}<M.default slug={ui.sharePack} />{/await}
    {/if}
    <!-- Сборщик своей сборки и «Из каталога» (сессия каталога контента) -->
    {#await import('./lib/builder/BuilderHost.svelte') then M}<M.default />{/await}
    <!-- «Смотреть друга»: окно просмотра, «Тебя смотрят», запросы (docs/features/watch.md) -->
    {#if loadWatchHost}
      {#await loadWatchHost() then M}<M.default />{/await}
    {/if}
    <!-- Голосовой с друзьями и в пати (docs/features/voice.md): входящий звонок и плашка разговора -->
    {#if loadVoiceDock}
      {#await loadVoiceDock() then M}<M.default />{/await}
    {/if}
    {#if welcome && router.route.name === 'home'}
      {#await import('./lib/shell/Welcome.svelte') then M}<M.default first={welcome.first} onclose={() => (welcome = null)} />{/await}
    {/if}
    {#if app.game.state === 'preparing' || app.game.state === 'running'}
      {#await import('./lib/shell/GameScreen.svelte') then M}<M.default />{/await}
    {/if}
    {#if weakOffer && !tour.active && !welcome && app.game.state !== 'preparing' && app.game.state !== 'running'}
      {#await import('./lib/shell/WeakPc.svelte') then M}<M.default onclose={() => (weakClosed = true)} />{/await}
    {/if}
    {#if tour.active && !(welcome && router.route.name === 'home') && app.game.state !== 'preparing' && app.game.state !== 'running'}
      {#await import('./lib/tour/Tour.svelte') then M}<M.default />{/await}
    {/if}
    {#if prefs.v.keyHints}<KeyHints />{/if}
  {/if}

  <!-- Приглашение по ссылке (lib/invite): поверх любого экрана, даже входа — не теряется, пока игрок регистрируется -->
  {#if !splash && inviteLink.code}
    {#await import('./lib/invite/InviteLinkCard.svelte') then M}<M.default />{/await}
  {/if}

  {#if sleep.reason === 'idle'}
    <div class="sleepbadge" role="status"><span class="z">z</span>Лаунчер спит — пошевели мышью или нажми любую клавишу</div>
  {/if}

  <Toast />
</div>

<style>
  .root {
    position: absolute;
    inset: 0;
    overflow: hidden;
  }
  .shell {
    position: relative;
    z-index: var(--z-page);
    height: 100%;
    display: flex;
    flex-direction: column;
  }
  .frost {
    position: absolute;
    inset: 0;
    z-index: 1;
    pointer-events: none;
    background:
      radial-gradient(ellipse 24% 32% at 0% 0%, rgba(210, 232, 255, 0.15), transparent 70%),
      radial-gradient(ellipse 24% 32% at 100% 0%, rgba(210, 232, 255, 0.11), transparent 70%),
      radial-gradient(ellipse 34% 20% at 0% 100%, rgba(225, 240, 255, 0.13), transparent 70%),
      radial-gradient(ellipse 34% 20% at 100% 100%, rgba(225, 240, 255, 0.11), transparent 70%);
  }
  .splash {
    position: absolute;
    inset: 0;
    z-index: var(--z-modal);
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 22px;
    background: radial-gradient(ellipse 50% 45% at 50% 48%, #10131c 0%, var(--bg) 70%);
    cursor: default;
  }
  .splash .line {
    position: absolute;
    left: 10%;
    right: 10%;
    top: 50%;
    height: 1px;
    background: linear-gradient(90deg, transparent, var(--brand), transparent);
    animation: line 1.4s ease-out both;
  }
  .word {
    font-size: 44px;
    font-weight: 800;
    letter-spacing: 0.18em;
    animation: up 0.8s 0.6s var(--ease-in) both;
  }
  .sleepbadge {
    position: absolute;
    left: 50%;
    bottom: 28px;
    z-index: var(--z-toast);
    transform: translateX(-50%);
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 10px 16px;
    border-radius: var(--r2);
    background: var(--glass-solid);
    border: 1px solid var(--line-2);
    font-weight: 700;
    color: var(--ink-2);
    animation: fadeIn 0.6s both;
  }
  .sleepbadge .z {
    font: 800 16px var(--f-disp);
    color: var(--ac);
  }
  @keyframes line {
    0% {
      transform: scaleX(0);
      opacity: 0;
    }
    35% {
      transform: scaleX(1);
      opacity: 1;
    }
    100% {
      transform: scaleX(1.2);
      opacity: 0;
    }
  }
</style>
