<!-- Конкурс Музея: тема, призы, сроки, правила; выставить свою работу (одну, открытую «всем»); голосовать (3 голоса,
     не за себя; счёт виден после конца голосования); итоги с победителями. -->
<script lang="ts">
  import Sheet from '../components/Sheet.svelte';
  import Icon from '../icons/Icon.svelte';
  import WorkCard from './WorkCard.svelte';
  import { hall, left, phaseText, type ContestFull, type Kind, type Work } from './hall';
  import { app } from '../state/app.svelte';
  import { toasts } from '../state/toasts.svelte';
  import { sfx } from '../sound/audio';

  let { id, onclose, onopen, onauthor }: { id: string; onclose: () => void; onopen: (w: Work) => void; onauthor: (id: string) => void } = $props();

  let c = $state<ContestFull | null>(null);
  let error = $state('');
  let picking = $state(false);
  let mine = $state<Work[] | null>(null);
  let busy = $state(false);

  async function load() {
    try {
      c = await hall.contest(id);
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    }
  }
  $effect(() => {
    void id;
    void load();
  });

  const KIND: Record<ContestFull['kinds'], string> = { build: 'постройки', shot: 'кадры и клипы', clip: 'клипы', any: 'постройки, кадры и клипы' };
  const fits = (k: Kind) => !!c && (c.kinds === 'any' || c.kinds === k || (c.kinds === 'shot' && k === 'clip'));
  const prize = (p: { vords: number; plusDays?: number }) => [p.vords ? `${p.vords} ворд` : '', p.plusDays ? `${p.plusDays} дн. VORDA+` : ''].filter(Boolean).join(' + ');

  async function pick() {
    picking = !picking;
    if (picking && !mine && app.account) mine = (await hall.author(app.account.id).catch(() => ({ items: [] as Work[] }))).items;
  }
  const eligible = $derived((mine ?? []).filter((w) => fits(w.type) && w.status !== 'hidden'));

  async function act(run: () => Promise<void>) {
    if (busy) return;
    busy = true;
    try {
      await run();
      await load();
    } catch (e) {
      toasts.error('Не получилось', e instanceof Error ? e.message : String(e));
    } finally {
      busy = false;
    }
  }
  const enter = (w: Work) =>
    act(async () => {
      if (!c) return;
      if (w.visibility !== 'all') throw new Error('Сначала открой работу «всем» — нажми на неё и поменяй «Кто увидит».');
      const r = await hall.enter(c.id, w.type, w.id);
      picking = false;
      sfx('ready');
      toasts.ok('Работа участвует', r.review === 'approved' ? 'Её уже видят все — зови друзей голосовать.' : 'Команда проверит её — после этого она появится в конкурсе для всех.');
    });
  const withdraw = () => act(async () => void (c && (await hall.leaveContest(c.id))));
  const vote = (w: Work) =>
    act(async () => {
      if (!c) return;
      await hall.vote(c.id, w.type, w.id, !w.votedByMe);
      if (!w.votedByMe) sfx('select');
    });
</script>

<Sheet title={c?.title ?? 'Конкурс'} width={920} {onclose}>
  {#if error}
    <p class="err"><Icon name="alert" size={18} />{error}</p>
  {:else if c}
    <section class="hero">
      <span class="ph {c.phase}">{phaseText[c.phase]}</span>
      <h2 class="disp">{c.title}</h2>
      <p class="theme">Тема: <b>{c.theme}</b></p>
      {#if c.about}<p class="about">{c.about}</p>{/if}
      <div class="facts">
        <span><Icon name="cube" size={14} />Принимаем: {KIND[c.kinds]}</span>
        {#if c.phase === 'soon'}<span><Icon name="clock" size={14} />Старт через {left(c.startsAt)}</span>{/if}
        {#if c.phase === 'open'}<span><Icon name="clock" size={14} />Приём работ ещё {left(c.endsAt)}</span>{/if}
        {#if c.phase === 'open' || c.phase === 'voting'}<span><Icon name="star" size={14} />Голосование ещё {left(c.voteUntil)}</span>{/if}
      </div>
      {#if c.prizes.length}
        <ul class="prizes">
          {#each c.prizes as p (p.place)}<li class="p{p.place}"><Icon name="trophy" size={16} /><b>{p.place} место</b><span>{prize(p)}</span></li>{/each}
        </ul>
      {/if}
    </section>

    {#if c.phase === 'done' && c.winners?.length}
      <h3 class="sub">Победители</h3>
      <div class="grid">
        {#each c.winners as w (w.place)}
          {@const item = c.items.find((x) => x.id === w.itemId)}
          {#if item}<WorkCard work={item} {onopen} {onauthor} badge="{w.place} место · {w.votes}" />{/if}
        {/each}
      </div>
    {/if}

    {#if c.phase === 'open' && app.account}
      <div class="mine panel">
        {#if c.myEntry}
          <p><Icon name="check" size={16} />Твоя работа участвует. Позови друзей проголосовать!</p>
          <button class="btn sm ghost fx" onclick={withdraw} disabled={busy}>Забрать работу</button>
        {:else}
          <p>Выставь одну свою работу — открытую «всем». Лучшие по голосам игроков получат призы.</p>
          <button class="btn primary fx" onclick={pick}><Icon name="upload" />Выставить работу</button>
        {/if}
      </div>
      {#if picking}
        <div class="pick">
          {#if mine === null}<p class="muted">Загружаем твои работы…</p>
          {:else if !eligible.length}<p class="muted">Подходящих работ нет. Выложи {KIND[c.kinds]} в «Моё» и открой «всем».</p>
          {:else}
            <div class="grid small">
              {#each eligible as w (w.type + w.id)}
                <div class="cand">
                  <WorkCard work={w} onopen={() => enter(w)} />
                  <button class="btn sm fx" class:primary={w.visibility === 'all'} class:glass={w.visibility !== 'all'} onclick={() => enter(w)} disabled={busy}>{w.visibility === 'all' ? 'Выставить' : 'Только друзьям — открой «всем»'}</button>
                </div>
              {/each}
            </div>
          {/if}
        </div>
      {/if}
    {/if}

    <h3 class="sub">Работы участников <span class="muted">· {c.items.length}</span>
      {#if c.phase === 'open' || c.phase === 'voting'}<span class="votes">голосов осталось: <b>{c.votesLeft}</b> из 3</span>{/if}</h3>
    {#if c.items.length}
      <div class="grid">
        {#each c.items as w (w.type + w.id)}
          <WorkCard
            work={w}
            {onopen}
            {onauthor}
            vote={(c.phase === 'open' || c.phase === 'voting') && !w.mine ? { on: !!w.votedByMe, disabled: busy || c.votesLeft <= 0, toggle: () => vote(w) } : null}
          />
        {/each}
      </div>
    {:else}
      <p class="muted empty">Пока никто не выставил работу — стань первым.</p>
    {/if}
    <p class="rules muted">Голосуют аккаунты старше 3 дней, у каждого 3 голоса, за себя нельзя. Сколько у кого голосов — видно после конца голосования. Работы проверяет команда VORDA; накрутка — снятие с конкурса.</p>
  {:else}
    <div class="wait"><Icon name="loader" size={22} />Открываем конкурс…</div>
  {/if}
</Sheet>

<style>
  .hero {
    display: grid;
    gap: 8px;
    padding: 20px;
    border-radius: var(--r2);
    background: radial-gradient(120% 140% at 0% 0%, var(--ac-soft), transparent 60%), var(--fill);
    border: 1px solid var(--ac-line);
  }
  .hero h2 {
    margin: 0;
    font-size: 26px;
  }
  .ph {
    justify-self: start;
    padding: 3px 10px;
    border-radius: 999px;
    font-size: 12px;
    font-weight: 700;
    background: var(--fill-2);
    color: var(--ink-2);
  }
  .ph.open,
  .ph.voting {
    background: var(--ok-soft);
    color: var(--ok);
  }
  .theme,
  .about {
    margin: 0;
    color: var(--ink-2);
  }
  .about {
    font-size: 13.5px;
    white-space: pre-line;
  }
  .facts {
    display: flex;
    flex-wrap: wrap;
    gap: 14px;
    color: var(--ink-3);
    font-size: 13px;
  }
  .facts span {
    display: inline-flex;
    align-items: center;
    gap: 5px;
  }
  .prizes {
    list-style: none;
    margin: 4px 0 0;
    padding: 0;
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
  }
  .prizes li {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    padding: 8px 14px;
    border-radius: 14px;
    background: var(--ac-soft);
    color: var(--ac);
  }
  .prizes li span {
    color: var(--ink);
  }
  .prizes li.p2,
  .prizes li.p3 {
    background: var(--fill-2);
    color: var(--ink-2);
  }
  .sub {
    display: flex;
    align-items: baseline;
    gap: 8px;
    margin: 22px 0 12px;
    font-family: var(--f-disp);
    font-size: 17px;
  }
  .votes {
    margin-left: auto;
    font-family: var(--f-body, inherit);
    font-size: 13px;
    color: var(--ink-3);
  }
  .mine {
    display: flex;
    align-items: center;
    gap: 12px;
    margin-top: 14px;
    padding: 14px;
  }
  .mine p {
    flex: 1;
    margin: 0;
    display: inline-flex;
    gap: 6px;
    align-items: center;
  }
  .pick {
    margin-top: 12px;
  }
  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(220px, 1fr));
    gap: 14px;
  }
  .grid.small {
    grid-template-columns: repeat(auto-fill, minmax(190px, 1fr));
  }
  .cand {
    display: grid;
    gap: 6px;
  }
  .rules {
    margin-top: 18px;
    font-size: 12.5px;
  }
  .empty {
    padding: 10px 0;
  }
  .err,
  .wait {
    display: flex;
    gap: 8px;
    align-items: center;
    padding: 24px;
  }
  .err {
    color: var(--bad);
  }
</style>
