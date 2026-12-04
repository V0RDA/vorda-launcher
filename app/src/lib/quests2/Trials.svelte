<script lang="ts">
  // «Испытания» (концепт launcher-v2.html, «Задания → Испытания»; идея владельца): одно испытание на всех — один сид и
  // одна сборка, — каждый проходит у себя, когда удобно; таблица «все / друзья» с подиумом, призы за места, мои отрезки
  // против лидера, честная игра, прошлые победители и что дальше. Мир создаёт лаунчер (trial.rs), отрезки пишет мод,
  // всё сверяет сайт (site/lib/trials.mjs). Ниже — прежние «Испытания VORDA» на серверах (challenges.svelte.ts).
  import Icon from '../icons/Icon.svelte';
  import SkinHead from '../auth/SkinHead.svelte';
  import VordMark from '../components/VordMark.svelte';
  import { type ChallengeItem, type TrialRow, type TrialsView } from '../bridge';
  import { challenges } from '../state/challenges.svelte';
  import { toasts } from '../state/toasts.svelte';
  import { countdown, fmtDelta, fmtTime, skinOf, splitRows, worstSegment } from './logic';
  import { trialRun } from './trialRun.svelte';

  let { trials, myName = null }: { trials: TrialsView; myName?: string | null } = $props();

  trialRun.init();
  void challenges.load();
  let scope = $state<'all' | 'friends'>('all');
  let now = $state(Date.now());
  $effect(() => {
    const t = setInterval(() => (now = Date.now()), 1000);
    return () => clearInterval(t);
  });

  const t = $derived(trials.trial);
  const live = $derived(t.phase === 'live');
  const cd = $derived(countdown(live ? t.end : t.start, now));
  const pad = (n: number) => String(n).padStart(2, '0');
  const rows = $derived(splitRows(t.segments, trials.me?.best?.splits, trials.leader?.splits));
  const worst = $derived(worstSegment(rows));
  const maxMs = $derived(Math.max(trials.leader?.timeMs ?? 0, trials.me?.best?.timeMs ?? 0, 1));
  const list = $derived<TrialRow[]>(scope === 'all' ? trials.board.top : trials.board.friends);
  const podium = $derived(scope === 'all' ? trials.board.top.slice(0, 3) : trials.board.friends.slice(0, 3));
  const restRows = $derived(list.slice(3));
  const dates = (a: string, b: string) => {
    const f = (x: number, m: boolean) => new Date(x).toLocaleDateString('ru-RU', { day: 'numeric', ...(m ? { month: 'long' } : {}), timeZone: 'Europe/Moscow' });
    const s = Date.parse(a), e = Date.parse(b) - 1;
    return new Date(s).getMonth() === new Date(e).getMonth() ? `${f(s, false)}–${f(e, true)}` : `${f(s, true)} – ${f(e, true)}`;
  };
  const GOAL: Record<string, string> = { dragon: 'От появления в мире до смерти дракона', diamond: 'От появления в мире до первого алмаза', fortress: 'От появления в мире до крепости Незера', boss: 'До победы над боссом сборки' };
  const run = $derived(trialRun.run);
  const STEPS: [string, string][] = [['preparing', 'Сборка и мир'], ['playing', 'В игре'], ['checking', 'Сверка итога']];
  const at = $derived(run ? STEPS.findIndex(([p]) => p === run.phase) : -1);
  function copySeed() {
    void navigator.clipboard?.writeText(t.seed).then(() => toasts.ok('Сид скопирован', t.seed));
  }
  const rec = (c: ChallengeItem) => (c.record?.timeMs != null ? `${fmtTime(c.record.timeMs)} · ${c.record.nickname ?? ''}` : 'рекорда пока нет');
</script>

<div class="trials">
  <div class="main">
    {#if run}
      <section class="run {run.phase} in" style:--i={0} aria-live="polite">
        <span class="ri">{#if trialRun.busy}<span class="spin"></span>{:else}<Icon name={run.phase === 'finished' ? 'check' : 'alert'} size={18} />{/if}</span>
        <span class="rt">
          <b>{run.title}</b>
          {#if run.phase === 'failed'}<span class="re">{run.error}</span>
          {:else if run.phase === 'finished' && run.result}<span>{run.result.completed ? `${fmtTime(run.result.timeMs)} · ${run.result.place ?? '—'} место${run.result.status === 'review' ? ' · запись на проверке' : ''}` : 'Цель не достигнута — в таблицу не идёт'}</span>
          {:else if run.phase === 'playing'}<span>Таймер идёт с первой секунды в мире. Выйди из игры, когда закончишь, — итог уйдёт сам.</span>
          {:else}<span>{run.phase === 'checking' ? 'Сайт сверяет запись мода…' : `Ставлю ${run.packName ?? 'сборку'} и создаю мир с сидом испытания…`}</span>{/if}
        </span>
        {#if trialRun.busy}
          <ol class="steps">{#each STEPS as [ph, label], i (ph)}<li class:on={i === at} class:ok={i < at}>{label}</li>{/each}</ol>
        {:else}
          <button class="ibtn fx tight" onclick={() => trialRun.close()} aria-label="Скрыть"><Icon name="x" size={14} /></button>
        {/if}
      </section>
    {/if}

    <section class="hero in" style:--i={0}>
      <div class="sky" aria-hidden="true"></div>
      <div class="hc">
        <div class="tags">
          <span class="tag ac"><Icon name="trophy" size={12} />{live ? 'Главное испытание недели' : t.phase === 'soon' ? 'Скоро' : 'Завершено'}</span>
          <span class="tag">{dates(t.start, t.end)}</span>
          <span class="tag blue"><Icon name="home" size={12} />соло · в своём мире</span>
        </div>
        <h2 class="disp">{t.title}</h2>
        <p>{t.text}</p>
        <div class="mine">
          <div><span class="lbl">Твой лучший</span><b class="mono big">{fmtTime(trials.me?.best?.timeMs)}</b>{#if trials.me?.place}<small>· {trials.me.place} место{trials.me.best?.status === 'review' ? ' · на проверке' : ''}</small>{/if}</div>
          <div class="st"><span><b>{trials.stats.players.toLocaleString('ru-RU')}</b> пробуют · <b>{trials.stats.finished.toLocaleString('ru-RU')}</b> дошли до цели</span>
            {#if trials.board.friends.length}<span>из друзей — {trials.board.friendsTotal}, лучший {trials.board.friends[0].nickname}</span>{/if}</div>
        </div>
        <div class="act">
          <button class="go fx" disabled={!live || !t.ready || trialRun.busy} onclick={() => trialRun.start(t.id)}><Icon name="play" size={16} />{trialRun.busy ? 'Попытка идёт…' : trials.me?.best ? 'Ещё попытка' : 'Начать попытку'}</button>
          {#if trials.me?.gapAhead && trials.me.place && trials.me.place > 1}<span class="gap"><Icon name="bolt" size={14} />до {trials.me.place - 1} места — {fmtDelta(trials.me.gapAhead).replace('+', '')}</span>{/if}
          {#if !t.ready}<span class="gap">Сборку испытания ещё готовим</span>{/if}
        </div>
      </div>
      <div class="cdw">
        <span class="lbl">{live ? 'До конца испытания' : 'До начала'}</span>
        <div class="cdn mono"><div><b>{pad(cd.d)}</b><small>дн</small></div><i>:</i><div><b>{pad(cd.h)}</b><small>ч</small></div><i>:</i><div><b>{pad(cd.m)}</b><small>мин</small></div><i>:</i><div><b>{pad(cd.s)}</b><small>сек</small></div></div>
      </div>
    </section>

    <div class="facts in" style:--i={1}>
      <button class="fact fx" onclick={copySeed} title="Скопировать сид"><span class="lbl"><Icon name="globe" size={12} />Сид</span><b class="mono">{t.seed}</b><small>одинаковый у всех, выдаётся при старте</small></button>
      <div class="fact"><span class="lbl"><Icon name="cube" size={12} />Сборка</span><b>{t.packName}</b><small>{t.loader === 'fabric' ? 'ванилла + мод VORDA Nexus' : t.loader}, ставится сама</small></div>
      <div class="fact"><span class="lbl"><Icon name="clock" size={12} />Что засчитывается</span><b>{GOAL[t.goal] ?? 'До цели испытания'}</b><small>реальное время, пауза не останавливает</small></div>
      <div class="fact"><span class="lbl"><Icon name="refresh" size={12} />Попытки</span><b>Без ограничений</b><small>в таблицу идёт лучшая{trials.me?.attempts ? ` · у тебя ${trials.me.attempts}` : ''}</small></div>
    </div>

    <div class="two in" style:--i={2}>
      <section class="splits">
        <header><b>Отрезки · твоя лучшая попытка</b><span class="lbl">против лидера</span></header>
        {#if trials.leader}
          {#each [{ n: trials.leader.nickname, sp: trials.leader.splits, total: trials.leader.timeMs, me: false }, ...(trials.me?.best ? [{ n: myName ?? 'Ты', sp: trials.me.best.splits, total: trials.me.best.timeMs, me: true }] : [])] as line (line.n + line.me)}
            <div class="line" class:me={line.me}>
              <span class="who">{line.me ? 'Ты' : line.n}</span>
              <span class="track">
                <i class="fill" style:--w="{(line.total / maxMs) * 100}%"></i>
                {#each line.sp as s (s.id)}<i class="tick" style:--x="{(s.ms / maxMs) * 100}%" title="{t.segments.find((g) => g.id === s.id)?.title ?? s.id}: {fmtTime(s.ms)}"></i>{/each}
              </span>
              <b class="mono">{fmtTime(line.total)}</b>
            </div>
          {/each}
          <table class="seg">
            <thead><tr><th></th>{#each rows as r (r.id)}<th>{r.title}</th>{/each}</tr></thead>
            <tbody>
              <tr><td>Лидер</td>{#each rows as r (r.id)}<td class="mono">{r.leader != null ? fmtTime(r.leader) : '—'}</td>{/each}</tr>
              {#if trials.me?.best}<tr><td>Ты</td>{#each rows as r (r.id)}<td class="mono" class:bad={(r.delta ?? 0) > 0}>{r.mine != null ? fmtTime(r.mine) : '—'}</td>{/each}</tr>{/if}
            </tbody>
          </table>
          {#if worst}<p class="tip"><Icon name="bolt" size={14} />Больше всего теряешь на отрезке «{worst.title}»: <b>{fmtTime(worst.mine)}</b> против <b>{fmtTime(worst.leader)}</b> у лидера.</p>{/if}
        {:else}
          <p class="m">Пока никто не дошёл до цели — первая законченная попытка станет рекордом.</p>
        {/if}
      </section>
      <section class="fair">
        <header><b><Icon name="shield" size={14} />Честная игра</b>{#if trials.stats.finished}<span class="tag ok">проверено: {trials.stats.finished}</span>{/if}</header>
        <ul>
          <li>Мир создаёт лаунчер: сид задан, читы выключены, только «Выживание».</li>
          <li>Мод VORDA Nexus сверяет сид, читы и режим всю попытку, пишет отрезки по достижениям игры и короткую запись.</li>
          <li>Ключ попытки — от сайта и одноразовый; сайт проверяет подпись, порядок отрезков и что время не больше прошедшего.</li>
          <li>Топ-10 проверяем по записи до выдачи призов — подозрительное снимается.</li>
        </ul>
      </section>
    </div>

    <div class="two in" style:--i={3}>
      <section class="past">
        <header><b>Прошлые победители</b></header>
        {#if trials.past.length}
          <ul>{#each trials.past as p (p.id)}<li><SkinHead name={p.nickname} url={skinOf(p.mcName)} size={22} /><b>{p.nickname}</b><span>{p.title}</span><span class="mono">{fmtTime(p.timeMs)}</span></li>{/each}</ul>
        {:else}<p class="m">Это первое испытание сезона.</p>{/if}
      </section>
      <section class="next">
        <header><b>Что дальше</b></header>
        <ul>{#each trials.next as n (n.id)}<li><span class="nd">{dates(n.start, n.end)}</span><span><b>{n.title}</b><small>{n.packName}{n.ready ? '' : ' · сборку готовим'}</small></span></li>{/each}</ul>
      </section>
    </div>

    {#if challenges.board?.enabled && challenges.board.items.length}
      <section class="srv in" style:--i={4}>
        <header><b>Испытания на серверах VORDA</b><span class="lbl">играешь на сервере испытаний · ворды раз в неделю</span></header>
        <ul>
          {#each challenges.board.items as c (c.id)}
            <li>
              <span class="sn"><b>{c.title}</b><small>{c.text}</small></span>
              <span class="rec"><small>рекорд недели</small><span class="mono">{rec(c)}</span></span>
              <span class="sw"><VordMark size={16} />{c.rewardThisWeek > 0 ? `+${c.rewardThisWeek}` : '—'}</span>
              <button class="btn sm glass fx" disabled={!!challenges.run || trialRun.busy} onclick={() => challenges.start(c)}><Icon name="play" size={13} />Начать</button>
            </li>
          {/each}
        </ul>
      </section>
    {/if}
  </div>

  <aside class="board in" style:--i={1}>
    <header>
      <b>Таблица</b>
      <span class="seg2" role="tablist">
        <button role="tab" aria-selected={scope === 'all'} class:on={scope === 'all'} onclick={() => (scope = 'all')}>Все · {trials.board.total}</button>
        <button role="tab" aria-selected={scope === 'friends'} class:on={scope === 'friends'} onclick={() => (scope = 'friends')}>Друзья · {trials.board.friendsTotal}</button>
      </span>
    </header>
    {#if podium.length}
      <div class="podium">
        {#each [podium[1], podium[0], podium[2]] as r, k (k)}
          {#if r}
            <div class="pod p{r.place}">
              <SkinHead name={r.nickname} url={r.me ? skinOf(myName) : skinOf(r.mcName)} size={r.place === 1 ? 46 : 38} />
              <b>{r.me ? 'Ты' : r.nickname}</b>
              <span class="mono">{fmtTime(r.timeMs)}</span>
              <span class="step"><i>{r.place}</i></span>
            </div>
          {:else}<div class="pod"></div>{/if}
        {/each}
      </div>
    {:else}
      <p class="m">{scope === 'friends' ? 'Из друзей ещё никто не дошёл до цели.' : 'Таблица пуста — стань первым.'}</p>
    {/if}
    <ol class="rows">
      {#each restRows as r (r.place + r.nickname)}
        <li class:me={r.me}><span class="pl mono">{r.place}</span><SkinHead name={r.nickname} url={r.me ? skinOf(myName) : skinOf(r.mcName)} size={22} /><span class="nm">{r.me ? 'Ты' : r.nickname}{#if r.overall}<small>{r.overall} в общей</small>{/if}</span><span class="mono">{fmtTime(r.timeMs)}</span></li>
      {/each}
      {#if scope === 'all' && trials.board.around.length}
        <li class="gapr">…</li>
        {#each trials.board.around as r (r.place)}
          <li class:me={r.me}><span class="pl mono">{r.place}</span><SkinHead name={r.nickname} url={r.me ? skinOf(myName) : skinOf(r.mcName)} size={22} /><span class="nm">{r.me ? 'Ты' : r.nickname}{#if r.me && trials.me?.gapAhead}<small>до {r.place - 1} места {fmtDelta(trials.me.gapAhead).replace('+', '')}</small>{/if}</span><span class="mono">{fmtTime(r.timeMs)}</span></li>
        {/each}
      {/if}
    </ol>
    <div class="prizes">
      <span class="lbl">Призы за места</span>
      {#each trials.prizes as p (p.from)}
        <div class="pz"><span class="pm">{p.from === p.to ? p.from : `${p.from}–${p.to}`}</span><span>{p.title}</span></div>
      {/each}
      <div class="pz"><span class="pm sm">топ-{Math.round(trials.xp.topShare * 100)}%</span><span>+{trials.xp.top} опыта Тропы</span></div>
      <div class="pz"><span class="pm sm ok">финиш</span><span>+{trials.xp.finish} опыта Тропы</span></div>
      <small class="m">Призы — после конца испытания и проверки записей топ-10.</small>
    </div>
  </aside>
</div>

<style>
  .trials {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 320px;
    gap: var(--s4);
    height: 100%;
    min-height: 0;
  }
  .main {
    display: flex;
    flex-direction: column;
    gap: var(--s3);
    overflow: auto;
    min-height: 0;
    padding-bottom: var(--s4);
  }
  .main > :global(*) {
    flex-shrink: 0;
  }
  .in {
    animation: rise 0.42s var(--ease) both;
    animation-delay: calc(var(--i) * 60ms);
  }
  @keyframes rise {
    from {
      opacity: 0;
      transform: translate3d(0, 8px, 0);
    }
  }
  @media (prefers-reduced-motion: reduce) {
    .in {
      animation-duration: 0.2s;
    }
  }
  section,
  .board {
    border-radius: var(--r3);
    background: var(--bg-2);
    box-shadow: inset 0 0 0 1px var(--line);
  }
  header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    margin-bottom: 10px;
  }
  header b {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    font-size: 14px;
  }
  .run {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 12px 14px;
  }
  .run.failed {
    box-shadow: inset 0 0 0 1px color-mix(in srgb, var(--bad) 45%, transparent);
  }
  .run.finished {
    box-shadow: inset 0 0 0 1px color-mix(in srgb, var(--ok) 45%, transparent);
  }
  .ri {
    width: 34px;
    height: 34px;
    display: grid;
    place-items: center;
    border-radius: 10px;
    background: var(--fill);
  }
  .rt {
    flex: 1;
    display: flex;
    flex-direction: column;
    font-size: 12.5px;
    color: var(--ink-3);
  }
  .rt b {
    color: var(--ink);
    font-size: 13.5px;
  }
  .re {
    color: var(--bad);
  }
  .spin {
    width: 18px;
    height: 18px;
    border-radius: 50%;
    border: 2px solid var(--fill-2);
    border-top-color: var(--ac);
    animation: spin 0.9s linear infinite;
  }
  @keyframes spin {
    to {
      transform: rotate(1turn);
    }
  }
  .steps {
    display: flex;
    gap: 10px;
    list-style: none;
    margin: 0;
    padding: 0;
    font-size: 11.5px;
    color: var(--ink-4);
  }
  .steps .on {
    color: var(--ac);
  }
  .steps .ok {
    color: var(--ok);
  }
  .hero {
    position: relative;
    overflow: hidden;
    display: flex;
    justify-content: space-between;
    align-items: flex-end;
    gap: var(--s4);
    padding: 20px 22px;
    min-height: 250px;
  }
  .sky {
    position: absolute;
    inset: 0;
    background:
      radial-gradient(1.2px 1.2px at 12% 22%, #fff8 50%, transparent 51%),
      radial-gradient(1px 1px at 34% 12%, #fff6 50%, transparent 51%),
      radial-gradient(1.4px 1.4px at 58% 30%, #fff7 50%, transparent 51%),
      radial-gradient(1px 1px at 76% 16%, #fff5 50%, transparent 51%),
      radial-gradient(1.2px 1.2px at 88% 40%, #fff6 50%, transparent 51%),
      radial-gradient(60% 80% at 78% 100%, rgba(167, 139, 250, 0.32), transparent 70%),
      radial-gradient(40% 50% at 70% 70%, rgba(236, 72, 153, 0.12), transparent 70%),
      linear-gradient(180deg, #0d0a19, #120e22 60%, #1a1430);
  }
  .sky::after {
    content: '';
    position: absolute;
    right: 9%;
    bottom: 0;
    width: 300px;
    height: 170px;
    background:
      linear-gradient(#2a2340, #2a2340) 20px 30px / 20px 140px no-repeat,
      linear-gradient(#332a4d, #332a4d) 90px 0 / 24px 170px no-repeat,
      linear-gradient(#2a2340, #2a2340) 170px 50px / 20px 120px no-repeat,
      linear-gradient(#251f39, #251f39) 240px 80px / 18px 90px no-repeat,
      radial-gradient(70% 40% at 50% 100%, #3b3256, transparent 70%);
    opacity: 0.9;
  }
  .hc,
  .cdw {
    position: relative;
  }
  .hc {
    max-width: 560px;
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .tags {
    display: flex;
    gap: 6px;
    flex-wrap: wrap;
  }
  .tag {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    font-size: 11px;
    padding: 3px 8px;
    border-radius: 6px;
    background: rgba(255, 255, 255, 0.08);
    color: var(--ink-2);
  }
  .tag.ac {
    background: var(--ac-soft);
    color: var(--ac);
  }
  .tag.blue {
    background: rgba(91, 198, 250, 0.14);
    color: var(--brand);
  }
  .tag.ok {
    background: var(--ok-soft);
    color: var(--ok);
  }
  .hero h2 {
    margin: 2px 0 0;
    font-size: 30px;
  }
  .hero p {
    margin: 0;
    font-size: 13px;
    color: var(--ink-2);
  }
  .mine {
    display: flex;
    gap: var(--s5);
    align-items: flex-end;
    margin-top: 6px;
  }
  .mine > div {
    display: flex;
    flex-direction: column;
  }
  .big {
    font-size: 24px;
  }
  .mine small,
  .st {
    font-size: 12px;
    color: var(--ink-3);
  }
  .st b {
    color: var(--ink);
  }
  .act {
    display: flex;
    align-items: center;
    gap: 12px;
    margin-top: 8px;
  }
  .go {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    padding: 13px 22px;
    border-radius: 14px;
    font-weight: 700;
    color: var(--ac-ink);
    background: var(--ac);
    box-shadow: 0 8px 22px -10px var(--ac);
  }
  .go:disabled {
    opacity: 0.5;
  }
  .go:hover:not(:disabled) {
    filter: brightness(1.06);
  }
  .gap {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    font-size: 12.5px;
    color: var(--warn);
  }
  .cdw {
    display: flex;
    flex-direction: column;
    gap: 6px;
    align-items: flex-end;
    padding: 10px 12px 8px;
    border-radius: 14px;
    background: rgba(10, 8, 16, 0.78);
    box-shadow: inset 0 0 0 1px var(--line);
  }
  .cdn {
    display: flex;
    align-items: flex-start;
    gap: 4px;
  }
  .cdn div {
    display: flex;
    flex-direction: column;
    align-items: center;
    min-width: 40px;
    padding: 6px 4px;
    border-radius: 8px;
    background: var(--fill);
  }
  .cdn b {
    font-size: 18px;
  }
  .cdn small {
    font-size: 10px;
    color: var(--ink-4);
  }
  .cdn i {
    font-style: normal;
    color: var(--ink-4);
    padding-top: 8px;
  }
  .facts {
    display: grid;
    grid-template-columns: repeat(4, 1fr);
    gap: 10px;
  }
  .fact {
    display: flex;
    flex-direction: column;
    gap: 3px;
    padding: 12px;
    border-radius: var(--r2);
    background: var(--bg-2);
    box-shadow: inset 0 0 0 1px var(--line);
    text-align: left;
  }
  button.fact:hover {
    box-shadow: inset 0 0 0 1px var(--line-2);
  }
  .fact .lbl {
    display: inline-flex;
    gap: 5px;
    align-items: center;
  }
  .fact b {
    font-size: 13px;
  }
  .fact small {
    font-size: 11px;
    color: var(--ink-4);
  }
  .two {
    display: grid;
    grid-template-columns: minmax(0, 1.4fr) minmax(0, 1fr);
    gap: 10px;
  }
  .two > section {
    padding: 14px 16px;
  }
  .line {
    display: grid;
    grid-template-columns: 90px 1fr auto;
    align-items: center;
    gap: 10px;
    margin-bottom: 8px;
    font-size: 12.5px;
  }
  .who {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .track {
    position: relative;
    height: 8px;
    border-radius: 4px;
    background: var(--fill);
  }
  .fill {
    position: absolute;
    left: 0;
    top: 0;
    bottom: 0;
    width: var(--w);
    border-radius: 4px;
    background: rgba(91, 198, 250, 0.5);
  }
  .me .fill {
    background: color-mix(in srgb, var(--ac) 65%, transparent);
  }
  .tick {
    position: absolute;
    top: -3px;
    left: var(--x);
    width: 8px;
    height: 14px;
    margin-left: -4px;
    transform: rotate(45deg) scale(0.6);
    background: var(--ink);
    border-radius: 2px;
  }
  .seg {
    width: 100%;
    border-collapse: collapse;
    font-size: 11.5px;
    margin-top: 6px;
  }
  .seg th {
    font-weight: 500;
    color: var(--ink-4);
    text-align: left;
    padding: 4px;
  }
  .seg td {
    padding: 4px;
    color: var(--ink-2);
  }
  .seg td.bad {
    color: var(--warn);
  }
  .tip {
    margin: 8px 0 0;
    font-size: 12px;
    color: var(--ink-3);
  }
  .tip :global(svg) {
    vertical-align: -2px;
    color: var(--warn);
  }
  .fair ul,
  .past ul,
  .next ul,
  .srv ul {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .fair li {
    font-size: 12px;
    color: var(--ink-3);
    padding-left: 14px;
    position: relative;
  }
  .fair li::before {
    content: '';
    position: absolute;
    left: 0;
    top: 6px;
    width: 6px;
    height: 6px;
    border-radius: 50%;
    background: var(--ok);
  }
  .past li {
    display: grid;
    grid-template-columns: auto auto 1fr auto;
    gap: 8px;
    align-items: center;
    font-size: 12.5px;
  }
  .past li span:nth-child(3) {
    color: var(--ink-3);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .next li {
    display: flex;
    gap: 10px;
    align-items: center;
    font-size: 12.5px;
  }
  .next li > span:last-child {
    display: flex;
    flex-direction: column;
  }
  .next small {
    font-size: 11px;
    color: var(--ink-4);
  }
  .nd {
    font-size: 11px;
    padding: 3px 7px;
    border-radius: 6px;
    background: var(--fill);
    white-space: nowrap;
  }
  .srv {
    padding: 14px 16px;
  }
  .srv li {
    display: grid;
    grid-template-columns: 1fr 150px 60px auto;
    gap: 10px;
    align-items: center;
    font-size: 12.5px;
  }
  .sn,
  .rec {
    display: flex;
    flex-direction: column;
    min-width: 0;
  }
  .sn small,
  .rec small {
    font-size: 11px;
    color: var(--ink-4);
  }
  .sw {
    display: inline-flex;
    gap: 4px;
    align-items: center;
  }
  .board {
    display: flex;
    flex-direction: column;
    gap: 10px;
    padding: 14px;
    overflow: auto;
    min-height: 0;
  }
  .seg2 {
    display: inline-flex;
    padding: 3px;
    border-radius: 10px;
    background: var(--fill);
  }
  .seg2 button {
    padding: 4px 10px;
    border-radius: 8px;
    font-size: 12px;
    color: var(--ink-3);
  }
  .seg2 button.on {
    background: var(--fill-3);
    color: var(--ink);
  }
  .podium {
    display: grid;
    grid-template-columns: 1fr 1fr 1fr;
    align-items: end;
    gap: 6px;
    padding-top: 8px;
  }
  .pod {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 4px;
    font-size: 11.5px;
  }
  .pod b {
    max-width: 90px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .pod .mono {
    color: var(--ink-3);
  }
  .step {
    width: 100%;
    height: 34px;
    border-radius: 8px 8px 4px 4px;
    background: var(--fill);
    display: grid;
    place-items: center;
  }
  .p1 .step {
    height: 52px;
    background: linear-gradient(180deg, rgba(255, 211, 107, 0.25), var(--fill));
  }
  .p2 .step {
    height: 42px;
  }
  .step i {
    font-style: normal;
    width: 24px;
    height: 24px;
    border-radius: 50%;
    display: grid;
    place-items: center;
    font-weight: 700;
    background: var(--bg-3);
  }
  .p1 .step i {
    background: var(--warn);
    color: #2a1f00;
  }
  .rows {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .rows li {
    display: grid;
    grid-template-columns: 30px auto 1fr auto;
    gap: 8px;
    align-items: center;
    padding: 6px 8px;
    border-radius: 8px;
    font-size: 12.5px;
  }
  .rows li.me {
    background: var(--ac-soft);
    box-shadow: inset 0 0 0 1px var(--ac-line);
  }
  .rows .gapr {
    display: block;
    text-align: center;
    color: var(--ink-4);
    padding: 0;
  }
  .pl {
    color: var(--ink-4);
  }
  .nm {
    display: flex;
    flex-direction: column;
    min-width: 0;
  }
  .nm small {
    font-size: 10.5px;
    color: var(--ink-4);
  }
  .prizes {
    display: flex;
    flex-direction: column;
    gap: 6px;
    padding: 12px;
    border-radius: var(--r2);
    background: var(--bg-3);
    margin-top: auto;
  }
  .pz {
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 12px;
  }
  .pm {
    min-width: 26px;
    height: 22px;
    padding: 0 6px;
    border-radius: 11px;
    display: grid;
    place-items: center;
    font-size: 11px;
    font-weight: 700;
    background: var(--warn-soft);
    color: var(--warn);
  }
  .pm.sm {
    background: var(--fill);
    color: var(--ink-3);
    font-weight: 500;
  }
  .pm.ok {
    color: var(--ok);
  }
  .m {
    margin: 0;
    font-size: 12px;
    color: var(--ink-4);
  }
</style>
