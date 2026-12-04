<script lang="ts">
  // «Задания» 2.0 (сессия quests-v2, 04.12; концепт docs/concepts-04-12/launcher-v2.html, раздел «Задания»): один экран,
  // три вкладки — Тропа сезона (Battle Pass «Зима»), Вдвоём (напарник на неделю), Испытания (одно на всех, свой мир).
  // Открывается флажком в шапке. Задания недели (shell/Quests.svelte) остаются листом — из «Откуда опыт».
  import Icon from '../lib/icons/Icon.svelte';
  import type { IconName } from '../lib/icons/icons';
  import { call, type DuoView, type PassView, type TrialsView } from '../lib/bridge';
  import { router } from '../lib/state/router.svelte';
  import { app } from '../lib/state/app.svelte';
  import { plural } from '../lib/logic/text';
  import type { QuestsTab } from '../lib/logic/routes';
  import { countdown } from '../lib/quests2/logic';
  import { trialRun } from '../lib/quests2/trialRun.svelte';
  import Trail from '../lib/quests2/Trail.svelte';
  import Duo from '../lib/quests2/Duo.svelte';
  import Trials from '../lib/quests2/Trials.svelte';

  const route = $derived(router.route.name === 'quests' ? router.route : null);
  let tab = $state<QuestsTab>(router.route.name === 'quests' ? (router.route.tab ?? 'trail') : 'trail');
  $effect(() => {
    if (route?.tab) tab = route.tab;
  });
  function pick(t: QuestsTab) {
    tab = t;
    router.replace({ name: 'quests', tab: t });
  }

  let pass = $state<PassView | null>(null);
  let duo = $state<DuoView | null>(null);
  let trials = $state<TrialsView | null>(null);
  let failed = $state(false);
  let streak = $state<number | null>(null);

  const loadPass = async () => void (pass = await call('pass_get').catch(() => pass));
  const loadDuo = async () => void (duo = await call('duo_get').catch(() => duo));
  const loadTrials = async () => void (trials = await call('trials_get').catch(() => trials));
  void Promise.all([loadPass(), loadDuo(), loadTrials()]).then(() => (failed = !pass && !duo && !trials));
  void call('profile_get').then((p) => (streak = p.streakDays)).catch(() => {});
  trialRun.init();
  // итог попытки пришёл — таблица и опыт тропы поменялись
  $effect(() => {
    if (trialRun.done) void Promise.all([loadTrials(), loadPass()]);
  });

  let now = $state(Date.now());
  $effect(() => {
    const t = setInterval(() => (now = Date.now()), 60_000);
    return () => clearInterval(t);
  });
  const seasonLeft = $derived(pass ? countdown(pass.season.end, now) : null);
  const myName = $derived(app.activeGame?.name ?? app.account?.nick ?? null);

  const TABS = $derived<{ id: QuestsTab; icon: IconName; t: string; sub: string; dot?: boolean }[]>([
    { id: 'trail', icon: 'map', t: 'Тропа сезона', sub: pass ? `ур. ${pass.level}${pass.ready ? ` · ${pass.ready} ${plural(pass.ready, ['награда ждёт', 'награды ждут', 'наград ждут'])}` : ''}` : '…' },
    { id: 'duo', icon: 'friends', t: 'Вдвоём', sub: duo ? (duo.pair ? `с ${duo.pair.partner.nickname} · ${duo.total?.done ?? 0} из ${duo.total?.of ?? 5}` : duo.incoming.length ? 'тебя зовут в связку' : 'выбор напарника') : '…' },
    { id: 'trials', icon: 'trophy', t: 'Испытания', sub: trials ? `${trials.trial.phase === 'live' ? 'идёт' : trials.trial.phase === 'soon' ? 'скоро' : 'итоги'} · ${trials.trial.title}` : '…', dot: trials?.trial.phase === 'live' },
  ]);
</script>

<div class="qpage">
  <header class="qh">
    <h1 class="disp">Задания</h1>
    <div class="tabs" role="tablist" aria-label="Разделы заданий">
      {#each TABS as t (t.id)}
        <button role="tab" class="tb fx" class:on={tab === t.id} aria-selected={tab === t.id} onclick={() => pick(t.id)}>
          <span class="ti"><Icon name={t.icon} size={16} /></span>
          <span class="tt"><b>{t.t}</b><small>{#if t.dot}<i class="live"></i>{/if}{t.sub}</small></span>
        </button>
      {/each}
    </div>
    <span class="grow"></span>
    {#if streak}<span class="pill"><Icon name="fire" size={14} />Костёр <b>{streak} {plural(streak, ['день', 'дня', 'дней'])}</b></span>{/if}
    {#if pass && seasonLeft}<span class="pill"><Icon name="snow" size={14} />Сезон «{pass.season.title}» <b>{seasonLeft.d} д {seasonLeft.h} ч</b></span>{/if}
  </header>

  <div class="body">
    {#if failed}
      <div class="empty"><Icon name="cloud" size={24} /><b>Сайт VORDA не ответил</b><span>Задания, тропа и испытания живут на сайте. Проверь интернет и войди в аккаунт.</span>
        <button class="btn sm glass fx" onclick={() => ((failed = false), void Promise.all([loadPass(), loadDuo(), loadTrials()]))}><Icon name="refresh" size={14} />Ещё раз</button></div>
    {:else if tab === 'trail'}
      {#if pass}<Trail {pass} reload={loadPass} {myName} />{:else}<div class="sk"></div>{/if}
    {:else if tab === 'duo'}
      {#if duo}<Duo {duo} reload={loadDuo} />{:else}<div class="sk"></div>{/if}
    {:else if trials}
      <Trials {trials} {myName} />
    {:else}
      <div class="sk"></div>
    {/if}
  </div>
</div>

<style>
  .qpage {
    display: flex;
    flex-direction: column;
    height: 100%;
    min-height: 0;
    padding: 0 var(--s6) var(--s4);
    background: color-mix(in srgb, var(--bg) 94%, transparent);
  }
  .qh {
    display: flex;
    align-items: center;
    gap: var(--s4);
    padding: var(--s3) 0;
    border-bottom: 1px solid var(--line);
    margin-bottom: var(--s4);
  }
  h1 {
    margin: 0 var(--s2) 0 0;
    font-size: 22px;
  }
  .tabs {
    display: flex;
    gap: 6px;
  }
  .tb {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 6px 14px 6px 6px;
    border-radius: 12px;
    text-align: left;
    color: var(--ink-3);
    transition: background var(--t-el), box-shadow var(--t-el);
  }
  .tb:hover {
    background: var(--fill);
  }
  .tb.on {
    background: var(--fill-2);
    color: var(--ink);
    box-shadow: inset 0 0 0 1px var(--ac-line);
  }
  .ti {
    width: 32px;
    height: 32px;
    display: grid;
    place-items: center;
    border-radius: 9px;
    background: var(--fill);
    transition: background var(--t-el), color var(--t-el);
  }
  .tb.on .ti {
    background: var(--ac);
    color: var(--ac-ink);
  }
  .tt {
    display: flex;
    flex-direction: column;
  }
  .tt b {
    font-size: 13.5px;
    color: var(--ink);
  }
  .tt small {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    font-size: 11px;
    color: var(--ink-4);
    max-width: 210px;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .live {
    width: 6px;
    height: 6px;
    border-radius: 50%;
    background: var(--bad);
    flex: none;
    animation: pulse 2.4s ease-in-out infinite;
  }
  @keyframes pulse {
    50% {
      opacity: 0.35;
    }
  }
  @media (prefers-reduced-motion: reduce) {
    .live {
      animation-duration: 4s;
    }
  }
  .grow {
    flex: 1;
  }
  .pill {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    padding: 7px 12px;
    border-radius: 10px;
    font-size: 12px;
    color: var(--ink-3);
    background: var(--fill);
    white-space: nowrap;
  }
  .pill b {
    color: var(--ink);
  }
  .body {
    flex: 1;
    min-height: 0;
  }
  .sk {
    height: 100%;
    border-radius: var(--r3);
    background: linear-gradient(90deg, var(--bg-2), var(--bg-3), var(--bg-2));
    background-size: 200% 100%;
    animation: sh 1.6s linear infinite;
  }
  @keyframes sh {
    to {
      background-position: -200% 0;
    }
  }
  .empty {
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 8px;
    height: 100%;
    color: var(--ink-3);
    font-size: 13px;
    text-align: center;
  }
</style>
