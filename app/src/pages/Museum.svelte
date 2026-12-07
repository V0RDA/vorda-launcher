<!-- Музей VORDA (docs/features/museum.md §8–§11): постройки, кадры и клипы игроков.
     «Неделя» — конкурс, подборка команды и топ по свежим лайкам; «Лента» — весь Музей (только проверенное командой);
     «Друзья» — работы друзей; «Моё» — выложить постройку, скриншот или ролик и посмотреть, что с ними.
     Только в сборке с VITE_VORDA_MUSEUM=1 (lib/pages.ts). -->
<script lang="ts">
  import { untrack } from 'svelte';
  import { plural } from '$lib/logic/text';
  import Tabs from '$lib/components/Tabs.svelte';
  import Icon from '$lib/icons/Icon.svelte';
  import WorkCard from '$lib/museum/WorkCard.svelte';
  import BuildSheet from '$lib/museum/BuildSheet.svelte';
  import MediaSheet from '$lib/museum/MediaSheet.svelte';
  import AuthorSheet from '$lib/museum/AuthorSheet.svelte';
  import ContestSheet from '$lib/museum/ContestSheet.svelte';
  import ShotEditor from '$lib/museum/ShotEditor.svelte';
  import MyMuseum from '$lib/museum/MyMuseum.svelte';
  import { hall, left, phaseText, type Kind, type Week, type Work } from '$lib/museum/hall';
  import { router } from '$lib/state/router.svelte';
  import { app } from '$lib/state/app.svelte';
  import { sfx } from '$lib/sound/audio';
  import type { MuseumTab } from '$lib/logic/routes';
  import { CLIPS_ON } from '$lib/clips/flag';
  import { CLOUD_ON } from '$lib/cloud/flag';

  const loadClips = CLIPS_ON ? () => import('$lib/museum/ClipsToMuseum.svelte') : null;

  let tab = $state<MuseumTab>(router.route.name === 'museum' ? (router.route.tab ?? 'week') : 'week');
  let week = $state<Week | null>(null);
  let feed = $state<Work[] | null>(null);
  let friends = $state<Work[] | null>(null);
  let mine = $state<Work[] | null>(null);
  let kind = $state<'all' | Kind>('all');
  let sort = $state<'new' | 'top'>('new');
  let error = $state('');
  let openWork = $state<Work | null>(null);
  let author = $state<string | null>(null);
  let contest = $state<string | null>(null);
  let shots = $state(false);
  let mineKey = $state(0);
  /** Работа по ссылке vorda://museum/<id> (страница playvorda.ru/m/<id> → «Открыть в лаунчере»). */
  let linked = $state<string | null>(null);
  $effect(() => {
    const r = router.route;
    if (r.name === 'museum' && r.work) untrack(() => ((linked = r.work!), router.replace({ name: 'museum', tab: r.tab ?? 'feed' })));
  });

  async function load(t: MuseumTab) {
    error = '';
    try {
      if (t === 'week') week = await hall.week();
      if (t === 'feed') feed = await hall.feed(kind, sort);
      if (t === 'friends') friends = await hall.friendsFeed();
      if (t === 'mine' && app.account) mine = (await hall.author(app.account.id)).items;
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    }
  }
  $effect(() => {
    const t = tab;
    untrack(() => void load(t));
  });

  function open(w: Work) {
    sfx('open');
    openWork = w;
  }
  const refresh = () => void load(tab);
  const KINDS: [typeof kind, string][] = [['all', 'Всё'], ['build', 'Постройки'], ['shot', 'Кадры'], ['clip', 'Клипы'], ...(CLOUD_ON ? ([['world', 'Миры']] as [typeof kind, string][]) : [])];
  const c = $derived(week?.contest ?? null);
</script>

<div class="mp">
  <div class="head">
    <h1 class="disp">Музей</h1>
    <Tabs
      label="Музей"
      bind:value={tab}
      onchange={(t) => router.replace({ name: 'museum', tab: t })}
      tabs={[
        { id: 'week', label: 'Неделя', icon: 'star' },
        { id: 'feed', label: 'Лента', icon: 'grid' },
        { id: 'friends', label: 'Друзья', icon: 'friends' },
        { id: 'mine', label: 'Моё', icon: 'upload' },
      ]}
    />
    <div class="quick">
      <button class="btn primary fx" onclick={() => ((tab = 'mine'), router.replace({ name: 'museum', tab: 'mine' }))}><Icon name="upload" size={18} />Выложить</button>
    </div>
  </div>

  <div class="body">
    {#if error}
      <p class="err"><Icon name="alert" size={18} />{error} <button class="btn sm glass" onclick={refresh}>Ещё раз</button></p>
    {:else if tab === 'week'}
      {#if !week}
        <div class="wait"><Icon name="loader" size={22} />Открываем Музей…</div>
      {:else}
        {#if c}
          <button class="contest fx" onclick={() => (contest = c.id)}>
            <span class="cl">
              <span class="ph {c.phase}"><Icon name="trophy" size={14} />Конкурс · {phaseText[c.phase]}</span>
              <b class="disp">{c.title}</b>
              <span class="th">{c.theme}</span>
              <span class="meta">
                {#if c.phase === 'open'}Приём работ ещё {left(c.endsAt)}{:else if c.phase === 'voting'}Голосование ещё {left(c.voteUntil)}{:else if c.phase === 'soon'}Старт через {left(c.startsAt)}{:else}Смотри победителей{/if}
                {#if c.entries} · работ: {c.entries}{/if}
              </span>
            </span>
            {#if c.prizes.length}
              <span class="pz">
                {#each c.prizes.slice(0, 3) as p (p.place)}<span><b>{p.place}</b>{p.vords ? `${p.vords} ${plural(p.vords, ['ворд', 'ворда', 'вордов'])}` : ''}{p.plusDays ? ` + ${p.plusDays} дн. VORDA+` : ''}</span>{/each}
              </span>
            {/if}
            <span class="go">{c.phase === 'open' ? 'Участвовать' : c.phase === 'voting' ? 'Голосовать' : 'Открыть'}<Icon name="next" size={16} /></span>
          </button>
        {/if}

        {#if week.picks.length}
          <h2 class="sub"><Icon name="star" size={18} />Подборка недели<span class="muted">· выбор команды VORDA</span></h2>
          <div class="grid big">
            {#each week.picks as w (w.type + w.id)}<WorkCard work={w} big onopen={open} onauthor={(id) => (author = id)} badge="Выбор команды" />{/each}
          </div>
        {/if}

        <h2 class="sub"><Icon name="fire" size={18} />Топ недели<span class="muted">· по лайкам за 7 дней</span></h2>
        {#if week.top.length}
          <div class="grid">
            {#each week.top as w, i (w.type + w.id)}<WorkCard work={w} onopen={open} onauthor={(id) => (author = id)} badge={i < 3 ? `#${i + 1}` : null} />{/each}
          </div>
        {:else}
          <div class="empty">
            <Icon name="sparkles" size={34} />
            <b>Музей только открылся</b>
            <p class="muted">Выложи постройку (клавиша O в игре), скриншот (F2) или ролик — лучшие работы недели попадут сюда, а команда выберет подборку.</p>
            <button class="btn primary fx" onclick={() => (tab = 'mine')}><Icon name="upload" />Выложить первым</button>
          </div>
        {/if}

        <ul class="how">
          <li><Icon name="heart" size={18} /><b>Лайкай</b><span>Лучшее за неделю поднимается в топ, а команда собирает подборку.</span></li>
          <li><Icon name="trophy" size={18} /><b>Участвуй в конкурсах</b><span>Тема, неделя на работу, голоса игроков — и ворды победителям.</span></li>
          <li><Icon name="download" size={18} /><b>Забирай себе</b><span>Понравилась постройка — «Поставить себе»: схема для WorldEdit и Litematica.</span></li>
        </ul>
      {/if}
    {:else if tab === 'feed'}
      <div class="filters">
        <div class="chips" role="radiogroup" aria-label="Что показывать">
          {#each KINDS as [k, label] (k)}<button role="radio" aria-checked={kind === k} class="chip" class:on={kind === k} onclick={() => ((kind = k), (feed = null), refresh())}>{label}</button>{/each}
        </div>
        <div class="chips" role="radiogroup" aria-label="Порядок">
          <button role="radio" aria-checked={sort === 'new'} class="chip" class:on={sort === 'new'} onclick={() => ((sort = 'new'), (feed = null), refresh())}>Новое</button>
          <button role="radio" aria-checked={sort === 'top'} class="chip" class:on={sort === 'top'} onclick={() => ((sort = 'top'), (feed = null), refresh())}>Лучшее за месяц</button>
        </div>
      </div>
      {#if feed === null}
        <div class="wait"><Icon name="loader" size={22} />Загружаем…</div>
      {:else if feed.length}
        <div class="grid">
          {#each feed as w (w.type + w.id)}<WorkCard work={w} onopen={open} onauthor={(id) => (author = id)} />{/each}
        </div>
      {:else}
        <p class="muted empty">Здесь пока пусто. Всё, что выложено «всем», появляется после проверки командой.</p>
      {/if}
    {:else if tab === 'friends'}
      {#if friends === null}
        <div class="wait"><Icon name="loader" size={22} />Загружаем…</div>
      {:else if friends.length}
        <div class="grid">
          {#each friends as w (w.type + w.id)}<WorkCard work={w} onopen={open} onauthor={(id) => (author = id)} />{/each}
        </div>
      {:else}
        <p class="muted empty">Друзья ещё ничего не выложили. Позови их — постройки и кадры видно сразу, без проверки.</p>
      {/if}
    {:else}
      <div class="pub">
        <button class="pc fx" onclick={() => ((shots = true), sfx('open'))}>
          <Icon name="camera" size={26} /><b>Скриншот из игры</b><span>F2 в игре → обрезать → выложить</span>
        </button>
        <div class="pc static">
          <Icon name="cube" size={26} /><b>Постройка</b><span>O в игре — отметь две точки (Ctrl+O — умное выделение). Снимки появятся ниже.</span>
        </div>
        {#if loadClips}
          <div class="pc static wide">
            {#await loadClips() then M}<M.default ondone={() => (mineKey++, refresh())} />{/await}
          </div>
        {/if}
      </div>
      {#key mineKey}<MyMuseum />{/key}
      {#if mine && mine.some((w) => w.type !== 'build')}
        <h2 class="sub"><Icon name="image" size={18} />Мои кадры и клипы</h2>
        <div class="grid">
          {#each mine.filter((w) => w.type !== 'build') as w (w.type + w.id)}<WorkCard work={w} onopen={open} />{/each}
        </div>
      {/if}
      <p class="muted rules">«Только друзьям» видно сразу. «Весь Музей» — после проверки командой (первые 3 работы; дальше — сразу). Нельзя: чужие личные данные, оскорбления, реклама, 18+. На любую работу можно пожаловаться — 3 жалобы скрывают её до решения команды.</p>
    {/if}
  </div>
</div>

{#if openWork}
  {#if openWork.type === 'build'}
    <BuildSheet source={{ kind: 'site', id: openWork.id }} onclose={() => (openWork = null)} onchange={refresh} />
  {:else}
    <MediaSheet id={openWork.id} onclose={() => (openWork = null)} onauthor={(id) => ((openWork = null), (author = id))} onchange={refresh} />
  {/if}
{/if}
{#if linked}<MediaSheet id={linked} onclose={() => (linked = null)} onauthor={(id) => ((linked = null), (author = id))} onchange={refresh} />{/if}
{#if author}<AuthorSheet id={author} onclose={() => (author = null)} onopen={(w) => ((author = null), open(w))} />{/if}
{#if contest}<ContestSheet id={contest} onclose={() => ((contest = null), refresh())} onopen={open} onauthor={(id) => ((contest = null), (author = id))} />{/if}
{#if shots}<ShotEditor contest={c} onclose={() => (shots = false)} ondone={() => ((shots = false), (tab = 'mine'), refresh())} />{/if}

<style>
  .mp {
    height: 100%;
    display: flex;
    flex-direction: column;
    padding: 8px 0 0 48px;
  }
  .head {
    display: flex;
    align-items: center;
    gap: 24px;
    padding-right: 32px;
  }
  .head > :global(.tabs) {
    flex: none;
  }
  h1 {
    font-size: 26px;
    font-weight: 700;
  }
  .quick {
    margin-left: auto;
  }
  .body {
    flex: 1;
    overflow: auto;
    padding: 18px 32px 40px 0;
  }
  .contest {
    width: 100%;
    display: flex;
    align-items: center;
    gap: 24px;
    padding: 22px 24px;
    margin-bottom: 8px;
    border-radius: 22px;
    border: 1px solid var(--ac-line);
    background: radial-gradient(120% 160% at 0% 0%, var(--ac-soft), transparent 55%), rgba(14, 15, 21, 0.92);
    color: inherit;
    text-align: left;
    cursor: pointer;
    box-shadow: 0 18px 40px -26px var(--ac);
  }
  .cl {
    flex: 1;
    display: grid;
    gap: 6px;
    min-width: 0;
  }
  .cl b {
    font-size: 24px;
  }
  .th {
    color: var(--ink-2);
  }
  .meta {
    color: var(--ink-3);
    font-size: 13px;
  }
  .ph {
    justify-self: start;
    display: inline-flex;
    align-items: center;
    gap: 6px;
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
  .pz {
    display: grid;
    gap: 6px;
  }
  .pz span {
    display: inline-flex;
    gap: 8px;
    align-items: center;
    font-size: 13px;
    color: var(--ink-2);
  }
  .pz b {
    display: grid;
    place-items: center;
    width: 22px;
    height: 22px;
    border-radius: 50%;
    background: var(--ac);
    color: var(--ac-ink);
    font-size: 12px;
  }
  .go {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    padding: 10px 16px;
    border-radius: 14px;
    background: var(--ac);
    color: var(--ac-ink);
    font-weight: 700;
    white-space: nowrap;
  }
  .sub {
    display: flex;
    align-items: center;
    gap: 8px;
    margin: 26px 0 12px;
    font-family: var(--f-disp);
    font-size: 18px;
  }
  .sub .muted {
    font-family: inherit;
    font-size: 13px;
    font-weight: 400;
  }
  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(230px, 1fr));
    gap: 16px;
  }
  .grid.big {
    grid-template-columns: repeat(auto-fill, minmax(320px, 1fr));
  }
  .how {
    list-style: none;
    margin: 30px 0 0;
    padding: 0;
    display: grid;
    grid-template-columns: repeat(3, 1fr);
    gap: 14px;
  }
  .how li {
    display: grid;
    gap: 4px;
    padding: 16px;
    border-radius: var(--r2);
    background: var(--fill);
    border: 1px solid var(--line);
    color: var(--ac);
  }
  .how b {
    color: var(--ink);
  }
  .how span {
    color: var(--ink-3);
    font-size: 13px;
  }
  .filters {
    display: flex;
    flex-wrap: wrap;
    justify-content: space-between;
    gap: 10px;
    margin-bottom: 16px;
  }
  .chips {
    display: flex;
    gap: 6px;
  }
  .chip {
    padding: 7px 14px;
    border-radius: 999px;
    border: 1px solid var(--line);
    background: var(--fill);
    color: inherit;
    font-size: 13px;
    cursor: pointer;
  }
  .chip.on {
    border-color: var(--ac);
    background: var(--ac-soft);
    color: var(--ac);
  }
  .pub {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 14px;
    margin-bottom: 22px;
  }
  .pc {
    display: grid;
    gap: 6px;
    justify-items: start;
    padding: 18px;
    border-radius: var(--r2);
    border: 1px solid var(--line);
    background: var(--fill);
    color: var(--ac);
    text-align: left;
    cursor: pointer;
  }
  .pc.static {
    cursor: default;
  }
  .pc.wide {
    grid-column: 1 / -1;
    justify-items: stretch;
    color: inherit;
  }
  .pc b {
    color: var(--ink);
    font-size: 16px;
  }
  .pc span {
    color: var(--ink-3);
    font-size: 13px;
  }
  button.pc:hover {
    border-color: var(--ac-line);
    background: var(--fill-2);
  }
  .empty {
    display: grid;
    justify-items: center;
    gap: 8px;
    padding: 40px 20px;
    text-align: center;
    color: var(--ink-3);
  }
  .empty b {
    color: var(--ink);
    font-size: 17px;
  }
  .empty p {
    max-width: 520px;
  }
  .rules {
    margin-top: 22px;
    font-size: 12.5px;
    max-width: 900px;
  }
  .err,
  .wait {
    display: flex;
    gap: 8px;
    align-items: center;
    padding: 24px 0;
  }
  .err {
    color: var(--bad);
  }
  @media (max-width: 1100px) {
    .how {
      grid-template-columns: 1fr;
    }
    .pub {
      grid-template-columns: 1fr;
    }
  }
</style>
