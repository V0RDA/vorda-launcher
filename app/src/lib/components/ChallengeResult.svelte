<script lang="ts">
  // Экран результата испытания (docs/quests/CHALLENGES.md, шаг 4): время, место в таблице недели, награда,
  // «Ещё раз» (медная — одна) / «Позвать друга». Пока сайт принимает результат — «Сверяем результат…».
  import Sheet from './Sheet.svelte';
  import Icon from '../icons/Icon.svelte';
  import VordMark from './VordMark.svelte';
  import ChallengeBoard from './ChallengeBoard.svelte';
  import { app } from '../state/app.svelte';
  import { challenges, mmss } from '../state/challenges.svelte';
  import { go } from '../state/router.svelte';
  import { toasts } from '../state/toasts.svelte';
  import { sfx } from '../sound/audio';

  const run = $derived(challenges.run!);
  // статус награды от сайта (результат попытки)
  const REWARD: Record<string, string> = {
    repeat: 'уже получена',
    review: 'после проверки',
    capped: 'потолок недели',
    budget: 'на следующей неделе',
    ineligible: 'пока недоступна',
    none: 'нет',
  };
  const NOTE: Record<string, string> = {
    repeat: 'Ворды за испытание — раз в неделю. Рекорды и место в таблице — без ограничений.',
    review: 'Топ-результат: команда VORDA посмотрит повтор, и ворды придут после проверки.',
    capped: 'Ворды с испытаний на этой неделе уже на максимуме — рекорд и место засчитаны.',
    budget: 'Недельный запас вордов на испытания закончился — с понедельника снова.',
    ineligible: 'Ворды за испытания — аккаунтам с подтверждённой почтой и не новее нескольких дней.',
  };

  function again() {
    const c = run.c;
    challenges.close();
    void challenges.start(c);
  }
  function invite() {
    const c = run.c;
    challenges.close();
    go({ name: 'friends' });
    toasts.show({ title: `Позови друга в «${c.title}»`, text: 'Он нажмёт «Начать» у себя — мир у всех одинаковый, а время сравните в таблице недели.', icon: 'trophy' });
  }
  function close() {
    challenges.close();
    sfx('close');
  }
</script>

<Sheet title="Испытание" onclose={close} width={440}>
  <div class="cr">
    <span class="lbl"><Icon name="trophy" size={13} />{run.c.title}</span>

    {#if run.phase === 'checking'}
      <div class="wait" role="status"><span class="dot" aria-hidden="true"></span><b>Сверяем результат с сервером испытаний…</b></div>
    {:else if run.phase === 'error'}
      <p class="err" role="alert"><Icon name="alert" size={16} />{run.text}</p>
      <div class="acts">
        <button class="btn primary big fx" onclick={again}><Icon name="refresh" />Ещё раз</button>
        <button class="btn glass fx" onclick={close}>Закрыть</button>
      </div>
    {:else if run.phase === 'result'}
      {@const r = run.r}
      <div class="hero" class:best={r.kind === 'improved'}>
        {#if r.kind === 'improved' && r.timeMs !== null}
          <span class="time mono">{mmss(r.timeMs)}</span>
          <span class="sub">{r.bestBefore === null ? 'Первое прохождение на этой неделе' : `Новый личный рекорд — было ${mmss(r.bestBefore)}`}</span>
        {:else if r.timeMs !== null}
          <span class="time mono">{mmss(r.timeMs)}</span>
          <span class="sub">Пройдено{r.bestBefore !== null ? ` — твой лучший за неделю ${mmss(r.bestBefore)}` : ''}</span>
        {:else}
          <span class="time mono dim">{r.bestBefore !== null ? mmss(r.bestBefore) : '—'}</span>
          <span class="sub">{r.status ? 'Не пройдено — не уложился во время или вышел раньше' : r.bestBefore !== null ? 'Твой лучший результат недели не изменился' : 'Не засчитано — не уложился во время или вышел раньше'}</span>
        {/if}
      </div>

      <div class="facts">
        <div class="f"><span class="k">Место за неделю</span><b class="mono">{r.place ? `#${r.place}` : '—'}</b></div>
        <div class="f"><span class="k">Награда</span>
          {#if r.reward}<b class="rw"><VordMark size={16} shine /><span class="mono">+{r.reward}</span></b>
          {:else}<b class="muted">{r.status ? (REWARD[r.status] ?? 'нет') : r.rewardedBefore ? 'уже получена' : 'нет'}</b>{/if}
        </div>
        <div class="f"><span class="k">Рекорд недели</span><b class="mono">{r.record?.timeMs ? mmss(r.record.timeMs) : '—'}</b>{#if r.record?.nickname}<small>{r.record.nickname}</small>{/if}</div>
      </div>
      {#if !r.reward && r.status && NOTE[r.status]}<p class="note muted">{NOTE[r.status]}</p>
      {:else if !r.reward && !r.status && r.rewardedBefore}<p class="note muted">{NOTE.repeat}</p>{/if}

      <div class="acts">
        <button class="btn primary big fx" onclick={again}><Icon name="refresh" />Ещё раз</button>
        <button class="btn glass fx" onclick={invite}><Icon name="userPlus" size={16} />Позвать друга</button>
      </div>

      <span class="lbl">Таблица недели</span>
      <ChallengeBoard id={run.c.id} me={app.account?.nick ?? null} />
    {/if}
  </div>
</Sheet>

<style>
  .cr {
    display: grid;
    gap: 14px;
  }
  .lbl {
    display: flex;
    gap: 6px;
    align-items: center;
    font-size: 12px;
    text-transform: uppercase;
    letter-spacing: 0.05em;
    color: var(--ink-3);
  }
  .hero {
    display: grid;
    justify-items: center;
    gap: 4px;
    padding: 20px 12px;
    border-radius: 16px;
    background: var(--bg-3);
    box-shadow: inset 0 0 0 1px var(--line);
    text-align: center;
  }
  .hero.best {
    background: linear-gradient(160deg, var(--ac-soft), transparent 70%), var(--bg-3);
    box-shadow: inset 0 0 0 1px var(--ac-line);
  }
  .time {
    font-size: 52px;
    font-weight: 800;
    line-height: 1;
    letter-spacing: -0.02em;
  }
  .time.dim {
    color: var(--ink-3);
  }
  .sub {
    color: var(--ink-2);
    font-size: 14px;
  }
  .facts {
    display: grid;
    grid-template-columns: repeat(3, 1fr);
    gap: 8px;
  }
  .f {
    display: grid;
    gap: 4px;
    padding: 10px 12px;
    border-radius: 12px;
    background: var(--bg-3);
  }
  .k {
    font-size: 12px;
    color: var(--ink-3);
  }
  .f b {
    font-size: 18px;
  }
  .f small {
    font-size: 12px;
    color: var(--ink-3);
  }
  .rw {
    display: flex;
    gap: 6px;
    align-items: center;
    color: var(--ac);
  }
  .muted {
    color: var(--ink-3);
  }
  .f b.muted {
    font-size: 14px;
    font-weight: 600;
  }
  .note {
    margin: 0;
    font-size: 13px;
  }
  .acts {
    display: flex;
    gap: 10px;
    flex-wrap: wrap;
  }
  .wait {
    display: flex;
    gap: 12px;
    align-items: center;
    padding: 24px 4px;
  }
  .dot {
    width: 10px;
    height: 10px;
    border-radius: 50%;
    background: var(--ac);
    animation: blink 1.4s ease-in-out infinite;
  }
  @keyframes blink {
    50% {
      opacity: 0.25;
    }
  }
  .err {
    display: flex;
    gap: 8px;
    align-items: flex-start;
    margin: 0;
    color: var(--ink-2);
  }
  @media (prefers-reduced-motion: reduce) {
    .dot {
      animation: none;
    }
  }
</style>
