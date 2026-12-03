<script lang="ts">
  // Задания недели: сверху — сколько ещё можно получить и когда обновятся, костёр (дни подряд);
  // карточки — готовые к награде первыми, у каждой понятное «что сделать» и кнопка туда; «Забрать» — с вспышкой.
  import Sheet from '../components/Sheet.svelte';
  import Icon from '../icons/Icon.svelte';
  import type { IconName } from '../icons/icons';
  import VordMark from '../components/VordMark.svelte';
  import { ui } from '../state/ui.svelte';
  import { app } from '../state/app.svelte';
  import { go } from '../state/router.svelte';
  import { quests } from '../state/quests.svelte';
  import { call } from '../bridge';
  import { TIER, daysToReset, questGo, questNumbers, questRules, questState, rewardLeft, type QuestGo } from '../logic/quests';
  import { plural } from '../logic/text';
  import type { ChallengeItem, ChallengesBoard, Quest } from '../bridge';
  import { challenges } from '../state/challenges.svelte';
  import ChallengeBoard from '../components/ChallengeBoard.svelte';
  import { questRun, isWorldQuest } from '../state/questRun.svelte';

  void quests.load();
  let streak = $state<number | null>(null);
  void call('profile_get').then((p) => (streak = p.streakDays)).catch(() => {});

  const days = daysToReset();
  // Награды «Костра» за серию дней (те же, что в Мастерской: catalog.json → streak) — следующая цель
  let streakGoals = $state<{ days: number; title: string }[]>([]);
  void import('../workshop/catalog.json').then((m) => (streakGoals = ((m.default as unknown as { streak?: { days: number; title: string }[] }).streak ?? []).slice().sort((a, b) => a.days - b.days)));
  const nextGoal = $derived(streak !== null ? (streakGoals.find((g) => g.days > streak!) ?? null) : null);
  const week = $derived(Array.from({ length: 7 }, (_, k) => k < Math.min(streak ?? 0, 7)));
  const left = $derived(quests.list ? rewardLeft(quests.list) : 0);
  const doneN = $derived(quests.sorted.filter((q) => questState(q) !== 'active').length);
  const total = $derived(quests.sorted.length);
  const word = (n: number) => plural(n, ['ворд', 'ворда', 'вордов']);

  function goDo(g: QuestGo) {
    ui.close();
    // 26.11: задание никогда не запускает активную сборку игрока — у мира задания своя сборка (play() ниже);
    // «Играть» у задания без своего мира просто ведёт к сборкам
    if (g.to === 'play') go({ name: 'library' });
    else if (g.to === 'party') go({ name: 'friends', tab: 'party' });
    else go({ name: g.to });
  }
  // Задание в мире на ПК — мир поднимает сам лаунчер (docs/QUESTS-PLAN.md); панель остаётся открытой и показывает ход
  function play(q: Quest, fresh = false) {
    void questRun.start(q, { fresh });
  }
  const run = $derived(questRun.run);
  const runQuest = $derived(run ? (quests.sorted.find((q) => q.slot === run.slot) ?? null) : null);
  const mb = (n: number) => (n >= 1e9 ? `${(n / 1e9).toFixed(1).replace('.', ',')} ГБ` : `${Math.max(1, Math.round(n / 1e6))} МБ`);
  const runStage = $derived(runQuest?.stages?.find((st) => st.current) ?? null);
  const paused = (q: Quest) => !!q.world && q.world.status === 'paused';
  const HOW: { icon: IconName; t: string; d: string }[] = [
    { icon: 'play', t: 'Жмёшь «Играть»', d: 'Лаунчер сам ставит сборку задания и создаёт мир с сидом недели — ничего качать руками не нужно.' },
    { icon: 'shield', t: 'Мир на твоём ПК', d: 'Маленький сервер только для тебя: команды и смена режима выключены, читы ловит античит.' },
    { icon: 'gift', t: 'Прогресс сам', d: 'Пока играешь, прогресс считается сам. Готово — «Забрать», ворды на баланс (до 15 в неделю).' },
  ];
  let how = $state<number | null>(null);
  // последний открытый шаг — текст остаётся, пока панель плавно сворачивается
  let shownHow = $state(0);
  const STEPS: [string, string][] = [['preparing', 'Мир и сборка'], ['server', 'Сервер мира'], ['playing', 'В игре']];
  const at = $derived(run ? STEPS.findIndex(([ph]) => ph === run.phase) : -1);
  const pct = (q: Quest) => Math.min(100, Math.round((q.progress / q.goal) * 100));
  // Недельный лимит вордов за задания недели (15 на аккаунт) — общий для одиночных миров и социальных заданий
  const solo = $derived(quests.sorted.find((q) => q.solo)?.solo ?? null);
  const capped = (q: Quest) => !!q.tierReward && q.reward < q.tierReward;
  // Испытания VORDA на серверах VORDA: пока сервера нет — показываем «скоро»
  // список испытаний — общий с экраном результата (state/challenges.svelte.ts)
  const board = $derived<ChallengesBoard | null>(challenges.board);
  void challenges.load();
  let openBoard = $state<string | null>(null);
  function startChallenge(c: ChallengeItem) {
    ui.close();
    void challenges.start(c);
  }
  const mmss = (ms: number) => `${Math.floor(ms / 60000)}:${String(Math.floor(ms / 1000) % 60).padStart(2, '0')}`;
  // Испытание недели — отдельной большой карточкой сверху, остальные — списком
  const challenge = $derived(quests.sorted.find((q) => q.challenge && !q.claimed) ?? null);
  const rest = $derived(quests.sorted.filter((q) => q !== challenge));
  /** Задание в мире сборки — «Играть задание», совместное — к друзьям */
  const goFor = (q: Quest): QuestGo => (q.coop ? { label: 'Позвать друзей', icon: 'friends', to: 'friends' } : q.pack ? { label: 'Играть задание', icon: 'play', to: 'play' } : questGo(q.title));
</script>

<Sheet title="Задания недели" onclose={() => ui.close()} width={440}>
  {#snippet head()}
    <span class="hic" aria-hidden="true"><Icon name="quest" size={20} /></span>
    <span class="ht">
      <h2 class="disp">Задания недели</h2>
      <span>Обновятся через {days} {plural(days, ['день', 'дня', 'дней'])}</span>
    </span>
  {/snippet}

  <div class="qp">
    {#if run}
      <!-- ход «Играть задание»: мир → сервер заданий на ПК → игра → итог -->
      <section class="run {run.phase}" aria-live="polite" aria-label="Мир задания">
        <div class="rh">
          <span class="ri">{#if questRun.busy}<span class="spin"></span>{:else}<Icon name={run.phase === 'finished' ? 'check' : 'alert'} size={18} />{/if}</span>
          <span class="rt">
            <b>{run.title || 'Задание'}</b>
            <span>{run.phase === 'failed' ? (run.needEula ? 'Нужно согласие' : 'Не запустилось') : run.step}</span>
          </span>
          {#if !questRun.busy}<button class="ibtn tight fx" onclick={() => questRun.close()} aria-label="Скрыть"><Icon name="x" size={14} /></button>{/if}
        </div>
        {#if questRun.busy}
          <ol class="steps">
            {#each STEPS as [ph, label], i (ph)}
              <li class:on={i === at} class:ok={i < at}>{label}</li>
            {/each}
          </ol>
        {/if}
        {#if run.phase === 'playing' && run.progress?.goal}<span class="rp mono">Прогресс: {run.progress.progress ?? 0}/{run.progress.goal}</span>{/if}
        {#if run.phase === 'playing' && runStage}<p class="rx"><b>Сейчас: {runStage.title}.</b> {runStage.hint}</p>{/if}
        {#if run.phase === 'failed'}
          <p class="re">{run.error}</p>
          {#if run.needEula && runQuest}
            <p class="rx">Сервер мира — это Minecraft-сервер на твоём ПК, только для тебя (127.0.0.1). Без согласия с EULA Minecraft он не запускается.</p>
            <div class="ra">
              <button class="claim fx tight" onclick={() => questRun.start(runQuest!, { eula: true })}><Icon name="check" size={15} />Принимаю EULA, играть</button>
              <button class="lnk2 fx tight" onclick={() => call('open_url', { url: 'https://aka.ms/MinecraftEULA' })}><Icon name="external" size={13} />Прочитать EULA</button>
            </div>
          {:else if runQuest}
            <div class="ra"><button class="do fx tight" onclick={() => play(runQuest!)}><Icon name="refresh" size={14} />Ещё раз</button></div>
          {/if}
        {/if}
      </section>
    {/if}

    <!-- что на кону -->
    <section class="sum">
      <div class="ring" style:--p="{total ? (doneN / total) * 100 : 0}%" aria-label="Выполнено {doneN} из {total}">
        <b class="mono">{doneN}<small>/{total}</small></b>
      </div>
      <div class="st">
        <span class="lbl">Можно получить ещё</span>
        <span class="big"><VordMark size={26} shine /><b class="mono">{left}</b><small>{word(left)}</small></span>
        <span class="sub">Ворды — на скины и плащи в Мастерской, 1 ворд = 1 ₽</span>
      </div>
    </section>

    {#if solo}
      <div class="solo" title="Не больше {solo.cap} вордов в неделю; сверх лимита — в Паспорт без вордов">
        <span>Ворды за задания недели: <b class="mono">{solo.paid}</b> из {solo.cap}</span>
        <span class="sbar"><i style:width="{(solo.paid / Math.max(1, solo.cap)) * 100}%"></i></span>
      </div>
    {/if}

    {#if streak}
      <div class="fire">
        <span class="fi"><Icon name="fire" size={16} /></span>
        <span class="ft">
          <b>«Костёр» горит {streak} {plural(streak, ['день', 'дня', 'дней'])}</b>
          {#if nextGoal}<span>Ещё {nextGoal.days - streak} {plural(nextGoal.days - streak, ['день', 'дня', 'дней'])} — {nextGoal.title}</span>{:else}<span>Заходи каждый день, чтобы не погас</span>{/if}
        </span>
        <span class="wk" aria-label="Неделя: {Math.min(streak, 7)} из 7 дней">{#each week as lit, k (k)}<i class:lit style:--k={k}></i>{/each}</span>
      </div>
    {/if}

    {#if challenge}
      {@const t = TIER[challenge.tier ?? 'mythic']}
      {@const cs = questState(challenge)}
      <section class="chal" style:--tc={t.color} aria-label="Испытание недели">
        <div class="ch-top">
          <span class="ch-lbl"><Icon name="trophy" size={14} />Испытание недели</span>
          <span class="rw big2"><VordMark size={20} shine /><b class="mono">+{challenge.reward}</b></span>
        </div>
        <b class="ch-t">{challenge.title}</b>
        {#if challenge.text}<p class="ch-x">{challenge.text}</p>{/if}
        <div class="rules">
          {#if challenge.pack}<span class="rl pk"><Icon name="cube" size={12} />{challenge.pack.name}</span>{/if}
          {#if challenge.modeName && !questRules(challenge).some((r) => r.label === challenge!.modeName)}<span class="rl md" title={challenge.modeText ?? ''}><Icon name="worlds" size={12} />{challenge.modeName}</span>{/if}
          {#each questRules(challenge) as r (r.label)}<span class="rl" title={r.hint}><Icon name={r.icon} size={12} />{r.label}</span>{/each}
        </div>
        {#if cs === 'ready'}
          <button class="claim fx tight" disabled={quests.busy === challenge.id} onclick={() => quests.claim(challenge!)}><Icon name="gift" size={15} />Забрать</button>
        {:else}
          <button class="ch-go fx tight" disabled={questRun.busy} onclick={() => (isWorldQuest(challenge!) ? play(challenge!) : goDo(goFor(challenge!)))}><Icon name="play" size={15} />Принять вызов</button>
        {/if}
      </section>
    {/if}

    <!-- как работают задания: три коротких шага в ряд; подробность шага — одной строкой под ними (владелец 27.11) -->
    <div class="how" role="group" aria-label="Как работают задания">
      {#each HOW as h, i (h.t)}
        <button class="hw fx" class:on={how === i} aria-expanded={how === i} onclick={() => ((how = how === i ? null : i), how !== null && (shownHow = how))}>
          <span class="hn">{i + 1}</span>
          <span class="hic2"><Icon name={h.icon} size={16} /></span>
          <b>{h.t}</b>
        </button>
      {/each}
    </div>
    <div class="hd" class:open={how !== null} aria-live="polite"><p>{HOW[shownHow].d}</p></div>

    <div class="list">
      {#if quests.list === null}
        {#each [0, 1, 2] as k (k)}<div class="card sk"></div>{/each}
      {:else}
        {#each rest as q, k (q.id)}
          {@const s = questState(q)}
          {@const g = goFor(q)}
          {@const tier = q.tier ? TIER[q.tier] : null}
          {@const rules = questRules(q)}
          {@const nums = questNumbers(q)}
          <article class="card {s}" class:flash={quests.justClaimed === q.id} class:tiered={!!tier} style:--tc={tier?.color ?? null} style:animation-delay="{k * 60}ms">
            <span class="qi"><Icon name={s === 'done' ? 'check' : s === 'ready' ? 'gift' : g.icon} size={20} /></span>
            <div class="qb">
              {#if tier || q.pack || q.chain || q.modeName}
                <span class="meta">
                  {#if tier}<span class="tier">{tier.name}</span>{/if}
                  {#if q.pack}<span class="pk">{q.pack.name}</span>{/if}
                  {#if q.chain}<span class="chn" title="Цепочка «{q.chain.title}»">шаг {q.chain.step} из {q.chain.of}</span>{/if}
                  {#if q.modeName && !rules.some((r) => r.label === q.modeName)}<span class="md" title={q.modeText ?? ''}>{q.modeName}</span>{/if}
                </span>
              {/if}
              <b class="qt">{q.title}</b>
              {#if s === 'active' && paused(q)}<span class="pz"><Icon name="pause" size={12} />{q.world?.pauseReason ?? 'Мир задания на паузе'}</span>{/if}
              {#if q.build && s !== 'done'}<span class="bld" title="Лаунчер сам ставит эту сборку отдельно от твоих и сверяет каждый файл: свои моды в задании не работают"><Icon name="cube" size={12} />Своя сборка «{q.build.name}» · ставится сама{q.build.size ? ` · ${mb(q.build.size)}` : ''}</span>{/if}
              {#if q.stages?.length && s !== 'done'}
                <ol class="stg">
                  {#each q.stages as st, i (i)}
                    <li class:ok={st.done} class:now={st.current}>
                      <span class="sn">{#if st.done}<Icon name="check" size={11} />{:else}{i + 1}{/if}</span>
                      <span class="stt">{st.title}{st.goal > 1 ? ` · ${st.value}/${st.goal}` : ''}</span>
                    </li>
                  {/each}
                </ol>
                {@const cur = q.stages.find((st) => st.current)}
                {#if cur}<p class="hint"><Icon name="info" size={12} />{cur.hint}</p>{/if}
                {#if q.prep}<p class="hint prep"><Icon name="shield" size={12} />Подготовка: {q.prep}</p>{/if}
              {/if}
              {#if s === 'active' && !q.stages?.length && q.hint}<p class="hint"><Icon name="info" size={12} />{q.hint}</p>{/if}
              {#if rules.length}<span class="rules">{#each rules as r (r.label)}<span class="rl" title={r.hint}><Icon name={r.icon} size={11} />{r.label}</span>{/each}</span>{/if}
              {#if s !== 'done'}
                <div class="pr">
                  <span class="bar"><i style:width="{pct(q)}%"></i></span>
                  <span class="mono pn">{nums.cur}/{nums.goal}</span>
                </div>
              {:else}
                <span class="got">Награда получена</span>
              {/if}
              <div class="qa">
                <span class="rw" class:dim={s === 'done' || capped(q)}><VordMark size={16} /><b class="mono">+{q.reward}</b>{#if capped(q)}<small class="cap" title="Ворды за задания недели — до 15. Сверх лимита задание засчитывается в Паспорт без вордов">{q.reward === 0 ? 'в Паспорт' : `из ${q.tierReward}`}</small>{/if}</span>
                {#if s === 'ready'}
                  <button class="claim fx tight" disabled={quests.busy === q.id} onclick={() => quests.claim(q)}><Icon name="gift" size={15} />{quests.busy === q.id ? 'Забираем…' : 'Забрать'}</button>
                {:else if s === 'active' && isWorldQuest(q)}
                  {#if paused(q) && q.world?.canRestart}
                    <button class="do fx tight" disabled={questRun.busy} onclick={() => play(q, true)}><Icon name="refresh" size={14} />Создать мир заново</button>
                  {:else}
                    <button class="do fx tight" disabled={questRun.busy} onclick={() => play(q)}><Icon name="play" size={14} />Играть задание<Icon name="next" size={13} /></button>
                  {/if}
                {:else if s === 'active'}
                  <button class="do fx tight" onclick={() => goDo(g)}><Icon name={g.icon} size={14} />{g.label}<Icon name="next" size={13} /></button>
                {/if}
              </div>
            </div>
            {#if quests.justClaimed === q.id}<span class="burst" aria-hidden="true">+{q.reward}</span>{/if}
          </article>
        {:else}
          <div class="empty"><Icon name="quest" size={28} /><b>Новые задания — в понедельник</b></div>
        {/each}
      {/if}
    </div>

    {#if board && board.items.length}
      <section class="srv" aria-label="Испытания на серверах VORDA">
        <div class="srv-h">
          <span class="lbl"><Icon name="trophy" size={13} />Испытания на серверах VORDA</span>
          {#if !board.enabled}<span class="soon">скоро</span>{/if}
        </div>
        {#each board.items as c (c.id)}
          <div class="sc">
            <span class="sci"><Icon name={c.kind === 'parkour' ? 'bolt' : c.kind === 'puzzle' ? 'puzzle' : 'cube'} size={18} /></span>
            <span class="sct">
              <!-- карточка: «Один блок за 10 минут · рекорд недели 4:12 · награда 15 вордов» -->
              <b>{c.title} за {c.limitMinutes} {plural(c.limitMinutes, ['минуту', 'минуты', 'минут'])}</b>
              <small>{c.text}</small>
              <small class="mono">{c.players > 1 ? `${c.players} игрока · ` : ''}{c.record?.timeMs ? `рекорд недели ${mmss(c.record.timeMs)}${c.record.nickname ? ` (${c.record.nickname})` : ''}` : 'рекорда ещё нет'}{c.best?.timeMs ? ` · твой ${mmss(c.best.timeMs)}` : ''}</small>
              <span class="scb">
                <button class="lnk fx tight" aria-expanded={openBoard === c.id} onclick={() => (openBoard = openBoard === c.id ? null : c.id)}><Icon name="list" size={13} />Таблица</button>
                {#if challenges.busy && challenges.run?.c.id === c.id && challenges.run.phase !== 'checking'}
                  <!-- идущая попытка: отменить и освободить «Начать» (01.12: после «Закрыть Minecraft» все кнопки серели) -->
                  <button class="lnk fx tight" onclick={() => void challenges.cancel()}><Icon name="x" size={13} />Отменить</button>
                {:else}
                  <button class="go fx tight" disabled={!board.enabled || challenges.busy} onclick={() => startChallenge(c)}><Icon name="play" size={13} />Начать</button>
                {/if}
              </span>
            </span>
            <span class="scr">
              <span class="rw" class:dim={!c.rewardThisWeek} title={c.rewardThisWeek ? 'Награда за прохождение — раз в неделю' : 'Награда за это испытание на этой неделе уже получена'}><VordMark size={14} /><b class="mono">+{c.rewardThisWeek || c.reward}</b></span>
            </span>
          </div>
          {#if openBoard === c.id}<div class="scl"><ChallengeBoard id={c.id} me={app.account?.nick ?? null} /></div>{/if}
        {/each}
        {#if !board.enabled}<p class="srv-x muted">Откроем, когда запустим сервер испытаний.</p>{/if}
      </section>
    {/if}

    <!-- Battle Pass «Зима» (монетизация 27.11): опыт за сданные задания идёт в пропуск -->
    <button class="ws fx" onclick={() => ui.open('pass')}><Icon name="snow" size={16} />Battle Pass «Зима» — задания дают опыт пропуска<Icon name="next" size={14} /></button>
    <button class="ws fx" onclick={() => (ui.close(), go({ name: 'workshop' }))}><Icon name="shirt" size={16} />На что потратить ворды — Мастерская<Icon name="next" size={14} /></button>
  </div>
</Sheet>

<style>
  .how {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: 6px;
  }
  .hw {
    position: relative;
    display: grid;
    justify-items: start;
    gap: 6px;
    min-width: 0;
    padding: 9px 10px;
    border-radius: 12px;
    border: 1px solid rgba(255, 255, 255, 0.07);
    background: rgba(255, 255, 255, 0.03);
    color: var(--ink-2);
    text-align: left;
    cursor: pointer;
    transition: border-color var(--t-el), background-color var(--t-el);
  }
  .hw:hover {
    border-color: rgba(255, 255, 255, 0.14);
  }
  .hw.on {
    border-color: var(--ac-line);
    background: var(--ac-soft);
    color: #fff;
  }
  .hw b {
    font-size: 12px;
    line-height: 1.25;
    overflow-wrap: anywhere;
  }
  .hn {
    position: absolute;
    top: 8px;
    right: 9px;
    font-size: 10.5px;
    font-weight: 800;
    color: var(--ink-4);
  }
  .hic2 {
    display: grid;
    place-items: center;
    width: 26px;
    height: 26px;
    border-radius: 8px;
    background: var(--ac-soft);
    color: var(--ac);
  }
  /* подробность шага: плавно раскрывается по высоте, текст переносится внутри панели */
  .hd {
    display: grid;
    grid-template-rows: 0fr;
    margin-top: -8px;
    transition: grid-template-rows 220ms var(--ease), margin-top 220ms var(--ease);
  }
  .hd.open {
    grid-template-rows: 1fr;
    margin-top: -4px;
  }
  .hd p {
    min-height: 0;
    overflow: hidden;
    margin: 0;
    padding: 0 4px;
    font-size: 12px;
    line-height: 1.45;
    color: var(--ink-2);
    overflow-wrap: anywhere;
  }
  @media (prefers-reduced-motion: reduce) {
    .hd {
      transition: none;
    }
  }
  /* сборка задания и этапы */
  .bld {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    font-size: 11.5px;
    color: var(--ink-3);
  }
  .stg {
    display: grid;
    gap: 4px;
    margin: 0;
    padding: 0;
    list-style: none;
  }
  .stg li {
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 12px;
    color: var(--ink-3);
  }
  .stg li.now {
    color: #fff;
    font-weight: 700;
  }
  .stg li.ok {
    color: var(--ink-2);
  }
  .sn {
    display: grid;
    place-items: center;
    width: 18px;
    height: 18px;
    flex: none;
    border-radius: 6px;
    font-size: 10.5px;
    font-weight: 800;
    background: rgba(255, 255, 255, 0.06);
  }
  .stg li.now .sn {
    background: var(--ac-soft);
    color: var(--ac);
  }
  .stg li.ok .sn {
    background: var(--ok-soft);
    color: var(--ok);
  }
  .hint {
    display: flex;
    gap: 6px;
    margin: 0;
    font-size: 12px;
    line-height: 1.45;
    color: var(--ink-2);
  }
  .hint :global(svg) {
    flex: none;
    margin-top: 2px;
  }
  .hint.prep {
    color: var(--ink-3);
  }
  /* ход мира задания */
  .run {
    display: grid;
    gap: 8px;
    padding: 12px 14px;
    border-radius: 14px;
    background: var(--ac-soft);
    border: 1px solid var(--ac-line);
    animation: up 220ms var(--ease) both;
  }
  .run.failed {
    background: rgba(255, 120, 90, 0.08);
    border-color: rgba(255, 120, 90, 0.3);
  }
  .run.finished {
    background: var(--ok-soft);
    border-color: color-mix(in srgb, var(--ok) 40%, transparent);
  }
  .rh {
    display: flex;
    align-items: center;
    gap: 10px;
  }
  .ri {
    display: grid;
    place-items: center;
    width: 30px;
    height: 30px;
    flex: none;
    border-radius: 9px;
    background: rgba(0, 0, 0, 0.25);
  }
  .rt {
    flex: 1;
    min-width: 0;
    display: grid;
    gap: 1px;
  }
  .rt b {
    font-size: 13.5px;
  }
  .rt span {
    font-size: 12px;
    color: var(--ink-2);
  }
  .steps {
    display: flex;
    gap: 6px;
    margin: 0;
    padding: 0;
    list-style: none;
    font-size: 11px;
    font-weight: 700;
    color: var(--ink-3);
  }
  .steps li {
    flex: 1;
    padding-top: 6px;
    border-top: 3px solid rgba(255, 255, 255, 0.1);
  }
  .steps li.ok {
    border-color: #2ed3a7;
    color: var(--ink-2);
  }
  .steps li.on {
    border-color: var(--ac);
    color: #fff;
  }
  .rp {
    font-size: 12px;
    color: var(--ink-2);
  }
  .re,
  .rx {
    margin: 0;
    font-size: 12.5px;
    line-height: 1.45;
    color: var(--ink-2);
  }
  .rx {
    font-size: 11.5px;
    color: var(--ink-3);
  }
  .ra {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
  }
  .lnk2 {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    font-size: 12px;
    color: var(--ink-2);
  }
  .md {
    color: var(--ink-2);
  }
  .rl.md {
    color: var(--ink);
  }
  .pz {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    font-size: 11.5px;
    color: #ffb36b;
  }
  .do:disabled,
  .ch-go:disabled {
    opacity: 0.5;
    cursor: default;
  }
  .solo {
    display: grid;
    gap: 6px;
    padding: 10px 12px;
    border-radius: 12px;
    background: rgba(255, 255, 255, 0.03);
    border: 1px solid rgba(255, 255, 255, 0.06);
    font-size: 12px;
    color: var(--ink-3);
  }
  .solo b {
    color: #fff;
  }
  .sbar {
    height: 4px;
    border-radius: 99px;
    background: rgba(255, 255, 255, 0.08);
    overflow: hidden;
  }
  .sbar i {
    display: block;
    height: 100%;
    background: #2ed3a7;
  }
  .cap {
    margin-left: 4px;
    white-space: nowrap;
    font-size: 10.5px;
    font-weight: 700;
    color: var(--ink-3);
  }
  .srv {
    display: grid;
    gap: 8px;
    padding: 12px;
    border-radius: 16px;
    background: rgba(255, 255, 255, 0.025);
    border: 1px dashed rgba(255, 255, 255, 0.1);
  }
  .srv-h {
    display: flex;
    align-items: center;
    justify-content: space-between;
  }
  .srv-h .lbl {
    display: inline-flex;
    align-items: center;
    gap: 6px;
  }
  .soon {
    padding: 2px 8px;
    border-radius: 99px;
    font-size: 10.5px;
    font-weight: 800;
    letter-spacing: 0.04em;
    text-transform: uppercase;
    color: #ffc44d;
    background: rgba(255, 196, 77, 0.12);
  }
  .srv-x {
    font-size: 12px;
    line-height: 1.45;
    color: var(--ink-2);
  }
  .sc {
    display: flex;
    gap: 10px;
    align-items: flex-start;
    padding: 8px 10px;
    border-radius: 12px;
    background: rgba(14, 15, 21, 0.7);
  }
  .scr {
    display: grid;
    justify-items: end;
    gap: 6px;
  }
  .scb {
    display: flex;
    gap: 6px;
    margin-top: 6px;
  }
  .scb .lnk,
  .scb .go {
    display: inline-flex;
    gap: 5px;
    align-items: center;
    padding: 5px 10px;
    border-radius: 9px;
    border: 1px solid var(--line);
    background: rgba(255, 255, 255, 0.04);
    color: var(--ink-2);
    font: inherit;
    font-size: 12.5px;
    font-weight: 600;
    cursor: pointer;
  }
  .scb .go {
    border-color: var(--ac-line);
    background: var(--ac-soft);
    color: var(--ac);
  }
  .scb .go:disabled {
    opacity: 0.45;
    cursor: default;
  }
  .scl {
    padding: 4px 4px 8px 54px;
  }
  .sci {
    display: grid;
    place-items: center;
    flex: none;
    width: 34px;
    height: 34px;
    border-radius: 10px;
    background: rgba(255, 255, 255, 0.05);
    color: var(--ink-2);
  }
  .sct {
    flex: 1;
    min-width: 0;
    display: grid;
    gap: 1px;
  }
  .sct b {
    font-size: 13px;
  }
  .sct small {
    font-size: 11.5px;
    color: var(--ink-3);
  }
  /* ----- испытание недели ----- */
  .chal {
    position: relative;
    display: grid;
    gap: 8px;
    padding: 14px 16px 16px;
    border-radius: 18px;
    background: rgba(18, 14, 16, 0.92);
    border: 1px solid color-mix(in srgb, var(--tc) 45%, transparent);
    box-shadow: inset 0 1px 0 color-mix(in srgb, var(--tc) 25%, transparent);
    overflow: hidden;
    animation: up 220ms var(--ease) both;
  }
  .chal::before {
    content: '';
    position: absolute;
    left: 0;
    top: 0;
    bottom: 0;
    width: 3px;
    background: var(--tc);
  }
  .ch-top {
    display: flex;
    align-items: center;
    justify-content: space-between;
  }
  .ch-lbl {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    font-size: 11px;
    font-weight: 800;
    letter-spacing: 0.08em;
    text-transform: uppercase;
    color: var(--tc);
  }
  .big2 b {
    font-size: 18px;
  }
  .ch-t {
    font-family: var(--f-disp);
    font-size: 18px;
    line-height: 1.2;
  }
  .ch-x {
    font-size: 12.5px;
    line-height: 1.45;
    color: var(--ink-2);
  }
  .ch-go {
    justify-self: start;
    display: inline-flex;
    align-items: center;
    gap: 7px;
    padding: 8px 14px;
    border-radius: 11px;
    font-size: 13px;
    font-weight: 800;
    color: #fff;
    background: color-mix(in srgb, var(--tc) 30%, rgba(255, 255, 255, 0.04));
    border: 1px solid color-mix(in srgb, var(--tc) 55%, transparent);
  }
  .ch-go:hover {
    background: color-mix(in srgb, var(--tc) 42%, rgba(255, 255, 255, 0.04));
  }
  /* ----- уровень, сборка, правила ----- */
  .meta {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 6px;
    font-size: 11px;
    font-weight: 700;
    color: var(--ink-3);
  }
  .tier {
    color: var(--tc);
    font-weight: 800;
    letter-spacing: 0.02em;
  }
  .meta > * + *::before {
    content: '·';
    margin-right: 6px;
    color: var(--ink-4);
  }
  .rules {
    display: flex;
    flex-wrap: wrap;
    gap: 4px;
  }
  .rl {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    padding: 2px 7px;
    border-radius: 7px;
    font-size: 11px;
    font-weight: 700;
    color: var(--ink-2);
    background: rgba(255, 255, 255, 0.05);
    border: 1px solid rgba(255, 255, 255, 0.06);
  }
  .rl.pk {
    color: var(--ink);
  }
  .card.tiered {
    border-left: 3px solid color-mix(in srgb, var(--tc) 70%, transparent);
  }
  .hic {
    display: grid;
    place-items: center;
    width: 38px;
    height: 38px;
    border-radius: 12px;
    background: #f2b35e;
    color: #1b1206;
    box-shadow: 0 6px 18px rgba(255, 190, 90, 0.3);
  }
  .ht {
    flex: 1;
    display: grid;
    gap: 1px;
  }
  .ht h2 {
    font-size: 18px;
    font-weight: 700;
  }
  .ht span {
    font-size: 12px;
    color: var(--ink-3);
  }
  .qp {
    display: grid;
    gap: 14px;
    padding-bottom: 12px;
  }

  /* что на кону */
  .sum {
    display: flex;
    align-items: center;
    gap: 16px;
    padding: 16px;
    border-radius: 18px;
    background:
      radial-gradient(120% 140% at 0% 0%, rgba(92, 200, 255, 0.14), transparent 60%),
      radial-gradient(120% 140% at 100% 100%, rgba(139, 232, 108, 0.12), transparent 60%),
      rgba(255, 255, 255, 0.03);
    border: 1px solid rgba(255, 255, 255, 0.07);
  }
  .ring {
    display: grid;
    place-items: center;
    width: 72px;
    height: 72px;
    border-radius: 50%;
    flex: none;
    background:
      radial-gradient(closest-side, #12171f 78%, transparent 80%),
      conic-gradient(#2ed3a7 var(--p), rgba(255, 255, 255, 0.08) 0);
  }
  .ring b {
    font-size: 20px;
    font-weight: 800;
  }
  .ring small {
    font-size: 12px;
    color: var(--ink-3);
  }
  .st {
    display: grid;
    gap: 3px;
  }
  .big {
    display: inline-flex;
    align-items: center;
    gap: 8px;
  }
  .big b {
    font-size: 28px;
    font-weight: 800;
    color: #f2fff9;
  }
  .big small {
    font-size: 13px;
    color: var(--ink-2);
    font-weight: 700;
  }
  .sub {
    font-size: 12px;
    color: var(--ink-3);
  }
  .fire {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 10px 12px;
    border-radius: 12px;
    background: rgba(255, 140, 60, 0.1);
    font-size: 12.5px;
    color: var(--ink-2);
  }
  .fire b {
    color: #ffb36b;
  }
  .ft {
    flex: 1;
    display: grid;
    gap: 1px;
    min-width: 0;
  }
  .ft span {
    font-size: 11.5px;
    color: var(--ink-3);
  }
  /* неделя огоньками: горящие дни — пиксельное пламя */
  .wk {
    display: flex;
    gap: 3px;
  }
  .wk i {
    width: 8px;
    height: 12px;
    border-radius: 2px;
    background: rgba(255, 255, 255, 0.08);
  }
  .wk i.lit {
    background: linear-gradient(#ffd36b, #ff8a3c);
    box-shadow: 0 0 6px rgba(255, 138, 60, 0.45);
    transform-origin: bottom;
    animation: flick 2.4s ease-in-out calc(var(--k) * 0.3s) infinite;
  }
  @keyframes flick {
    50% {
      transform: scaleY(0.82);
      opacity: 0.85;
    }
  }
  .fi {
    display: grid;
    place-items: center;
    width: 26px;
    height: 26px;
    border-radius: 8px;
    background: rgba(255, 140, 60, 0.2);
    color: #ff9a4a;
  }

  /* карточки */
  .list {
    display: grid;
    gap: 10px;
  }
  .card {
    position: relative;
    display: flex;
    gap: 14px;
    padding: 14px;
    border-radius: 16px;
    background: rgba(255, 255, 255, 0.04);
    border: 1px solid rgba(255, 255, 255, 0.07);
    animation: up 0.35s var(--ease-in) both;
    transition:
      border-color var(--t-el),
      transform var(--t-micro) var(--ease);
  }
  .card:hover {
    border-color: rgba(255, 255, 255, 0.14);
  }
  .card.ready {
    background: #171d1c;
    border: 1.5px solid transparent;
    box-shadow: 0 10px 30px rgba(46, 211, 167, 0.15);
  }
  .card.done {
    opacity: 0.6;
  }
  .card.flash {
    animation: claimFlash 1.2s var(--ease);
  }
  .card.sk {
    height: 104px;
    background: linear-gradient(90deg, rgba(255, 255, 255, 0.03), rgba(255, 255, 255, 0.07), rgba(255, 255, 255, 0.03));
    background-size: 200% 100%;
    animation: shimmer 1.2s linear infinite;
  }
  .qi {
    display: grid;
    place-items: center;
    width: 44px;
    height: 44px;
    border-radius: 13px;
    background: var(--ac-soft);
    color: var(--ac);
    flex: none;
  }
  .ready .qi {
    background: #f2b35e;
    color: #1b1206;
    animation: wiggle 2.4s ease-in-out infinite;
  }
  .done .qi {
    background: var(--ok-soft);
    color: var(--ok);
  }
  .qb {
    flex: 1;
    min-width: 0;
    display: grid;
    gap: 8px;
  }
  .qt {
    font-size: 14.5px;
    line-height: 1.3;
  }
  .pr {
    display: flex;
    align-items: center;
    gap: 10px;
  }
  .bar {
    flex: 1;
    height: 8px;
    border-radius: 4px;
    background: rgba(255, 255, 255, 0.08);
    overflow: hidden;
  }
  .bar i {
    display: block;
    height: 100%;
    border-radius: 4px;
    background: #2ed3a7;
    box-shadow: 0 0 10px rgba(46, 211, 167, 0.5);
    transition: width 0.6s var(--ease);
  }
  .ready .bar i {
    background: #2ed3a7;
  }
  .pn {
    font-size: 12px;
    color: var(--ink-2);
  }
  .got {
    font-size: 12.5px;
    color: var(--ok);
  }
  .qa {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
  }
  .rw {
    display: inline-flex;
    align-items: center;
    gap: 6px;
  }
  .rw b {
    font-size: 15px;
    font-weight: 800;
    color: #6be8bd;
  }
  .rw.dim b {
    color: var(--ink-3);
  }
  .claim {
    display: inline-flex;
    align-items: center;
    gap: 7px;
    height: 34px;
    padding: 0 16px;
    border-radius: 11px;
    background: #2ed3a7;
    color: #0b1310;
    font-weight: 800;
    box-shadow: 0 6px 18px rgba(46, 211, 167, 0.3);
    transition: transform var(--t-micro) var(--ease);
  }
  .claim:hover {
    transform: translateY(-1px) scale(1.03);
  }
  .do {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    height: 32px;
    white-space: nowrap;
    flex: none;
    padding: 0 12px;
    border-radius: 10px;
    background: rgba(255, 255, 255, 0.06);
    font-size: 12.5px;
    font-weight: 700;
    color: var(--ink-2);
    transition:
      background-color var(--t-el),
      color var(--t-el);
  }
  .do:hover {
    background: var(--ac-soft);
    color: #fff;
  }
  .burst {
    position: absolute;
    right: 18px;
    top: 10px;
    font: 800 18px var(--f-mono);
    color: #6be8bd;
    pointer-events: none;
    animation: burstUp 1.2s var(--ease) forwards;
  }
  .empty {
    display: grid;
    justify-items: center;
    gap: 6px;
    padding: 28px 12px;
    text-align: center;
    color: var(--ink-3);
  }
  .empty b {
    color: #fff;
  }
  .ws {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 12px 14px;
    border-radius: 14px;
    background: rgba(255, 255, 255, 0.03);
    border: 1px dashed rgba(255, 255, 255, 0.12);
    font-size: 13px;
    font-weight: 700;
    color: var(--ink-2);
  }
  .ws :global(svg:last-child) {
    margin-left: auto;
  }
  .ws:hover {
    color: #fff;
    border-color: var(--ac-line);
  }
  @keyframes claimFlash {
    30% {
      transform: scale(1.02);
      box-shadow: 0 0 0 3px rgba(46, 211, 167, 0.5), 0 0 40px rgba(46, 211, 167, 0.4);
    }
  }
  @keyframes burstUp {
    from {
      opacity: 1;
      transform: translateY(0) scale(1);
    }
    to {
      opacity: 0;
      transform: translateY(-34px) scale(1.3);
    }
  }
  @keyframes wiggle {
    0%,
    86%,
    100% {
      transform: none;
    }
    90% {
      transform: rotate(-10deg) scale(1.08);
    }
    95% {
      transform: rotate(8deg) scale(1.08);
    }
  }
  @keyframes shimmer {
    to {
      background-position: -200% 0;
    }
  }
  @media (prefers-reduced-motion: reduce) {
    .ready .qi,
    .card.flash {
      animation: none;
    }
  }
</style>
