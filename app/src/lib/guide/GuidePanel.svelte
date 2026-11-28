<script lang="ts">
  // Вкладка «Путеводитель» на странице сборки (docs/features/guide.md): этапы по порядку, пройденные свёрнуты,
  // «Ты здесь» — крупно с подсказкой и «Рецептом» по items[0], «Дальше» — ниже. Цели из книги квестов —
  // с пометкой «из книги квестов». Прогресс — из последнего мира, считается здесь же (guide.ts), мир не уходит на сайт.
  // Медная кнопка на экране одна — «Играть» в шапке сборки, поэтому «Рецепт» и «Спросить» стеклянные.
  // Внутренний флаг (flag.ts): сюрприз к 01.12, в публичной сборке вкладки нет.
  import Icon from '../icons/Icon.svelte';
  import { call } from '../bridge';
  import { ui } from '../state/ui.svelte';
  import { sfx } from '../sound/audio';
  import { itemName, nextSteps, stageState, type Guide, type GuideDone, type GuideNext, type StageId } from './guide';

  let { slug, pack }: { slug: string; pack: { name: string; minecraft: string; loader: string } } = $props();

  let guide = $state.raw<Guide | null>(null);
  let err = $state<string | null>(null);
  let done = $state.raw<(GuideDone & { world: string | null }) | null>(null);
  let saved = $state(false);
  let open = $state<Record<string, boolean>>({});

  async function load() {
    err = null;
    try {
      const [g, d] = await Promise.all([call('guide_get', { slug, pack }), call('guide_progress', { slug })]);
      guide = g.guide;
      done = d;
      // мод покажет «Что дальше?» в игре без сети
      void call('guide_save', { slug, key: g.key, guide: g.guide }).then(() => (saved = true));
    } catch (e) {
      err = (e as Error).message || 'Путеводитель не собрался — попробуй позже.';
    }
  }
  async function refresh() {
    done = await call('guide_progress', { slug }).catch(() => done);
    sfx('select');
  }
  $effect(() => {
    void slug;
    void load();
  });

  const n = $derived<GuideNext | null>(guide && done ? nextSteps(guide, done) : null);
  const pct = $derived(n && n.progress.total ? n.progress.done / n.progress.total : 0);
  const quoteIds = $derived(new Set(guide?.stages.flatMap((s) => s.goals.filter((g) => g.quote).map((g) => g.id)) ?? []));
  const STAGE_ICON: Record<StageId, 'sun' | 'cube' | 'wrench' | 'fire' | 'crown'> = { early: 'sun', materials: 'cube', machines: 'wrench', bosses: 'fire', endgame: 'crown' };

  const recipe = (key: string) => ui.ai(`Как получить ${itemName(key)} (${key}) в сборке ${pack.name}? Рецепт и где взять материалы — коротко, по шагам.`);
  const ask = (title: string) => ui.ai(`Я в сборке ${pack.name}, следующая цель — «${title}». Что для неё сделать?`);
</script>

<div class="gd">
  {#if err}
    <div class="panel empty">
      <Icon name="alert" />
      <div><b>{err}</b></div>
      <button class="btn glass fx" onclick={load}><Icon name="refresh" size={16} />Повторить</button>
    </div>
  {:else if !guide || !n}
    <div class="panel sk" aria-busy="true"><span></span><span></span><span></span></div>
  {:else}
    <header class="top panel">
      <div class="ring" style:--p={pct} aria-hidden="true"><span class="mono">{Math.round(pct * 100)}%</span></div>
      <div class="tt">
        <span class="lbl">{n.stage ? 'Ты здесь' : 'Всё пройдено'}</span>
        <b>{n.stage?.title ?? 'Сборка твоя'}</b>
        <span class="sub">{n.progress.done} из {n.progress.total} целей{done?.world ? ` · по миру «${done.world}»` : ' · миров ещё нет'} · {guide.basis === 'quests' ? 'по книге квестов сборки' : `по цепочкам ${guide.coverage?.chains.map((c) => (c === 'vanilla' ? 'Minecraft' : c[0].toUpperCase() + c.slice(1))).join(', ') ?? 'Minecraft'}`}</span>
      </div>
      <button class="ibtn fx" onclick={refresh} aria-label="Обновить прогресс" title="Обновить прогресс из мира"><Icon name="refresh" size={18} /></button>
    </header>

    {#if n.here}
      <section class="here panel">
        <span class="lbl">Дальше</span>
        <h3>{n.here.title}</h3>
        {#if n.here.quote}<span class="quote">— из книги квестов</span>{/if}
        {#if n.here.hint}<p class="hint">{n.here.hint}</p>{/if}
        {#if n.here.items.length}
          <div class="items">{#each n.here.items.slice(0, 4) as it (it)}<span class="chip mono" title={it}>{itemName(it)}</span>{/each}</div>
        {/if}
        <div class="acts">
          {#if n.here.items[0]}<button class="btn glass fx" onclick={() => n?.here && recipe(n.here.items[0])}><Icon name="grid" size={16} />Рецепт</button>{/if}
          <button class="btn glass fx" onclick={() => n?.here && ask(n.here.title)}><Icon name="ai" size={16} />Спросить VORDA AI</button>
        </div>
      </section>
      {#if n.next.length}
        <div class="next">
          {#each n.next as g (g.id)}
            <div class="nx panel">
              <span class="lbl">Потом</span>
              <b>{g.title}</b>
              {#if g.quote}<span class="quote">— из книги квестов</span>{/if}
              {#if g.hint}<span class="sub">{g.hint}</span>{/if}
            </div>
          {/each}
        </div>
      {/if}
    {:else}
      <section class="here panel won">
        <Icon name="trophy" />
        <h3>Всё пройдено — сборка твоя</h3>
      </section>
    {/if}

    <section class="stages">
      {#each guide.stages as s, idx (s.id)}
        {@const st = stageState(s, n)}
        {@const left = s.goals.filter((g) => !n.doneIds.has(g.id)).length}
        {@const expanded = open[s.id] ?? st === 'here'}
        <div class="stg panel" class:done={st === 'done'} class:cur={st === 'here'}>
          <button class="sh fx" aria-expanded={expanded} onclick={() => (open = { ...open, [s.id]: !expanded })}>
            <span class="num" aria-hidden="true">{#if st === 'done'}<Icon name="check" size={16} />{:else}{idx + 1}{/if}</span>
            <span class="st"><b>{s.title}</b><span>{st === 'done' ? `Пройдено · ${s.goals.length} ${s.goals.length === 1 ? 'цель' : s.goals.length < 5 ? 'цели' : 'целей'}` : st === 'here' ? `Сейчас · осталось ${left}` : `Впереди · ${s.goals.length} ${s.goals.length < 5 ? 'цели' : 'целей'}`}</span></span>
            <Icon name={STAGE_ICON[s.id]} size={18} />
            <Icon name={expanded ? 'up' : 'down'} size={16} />
          </button>
          {#if expanded}
            {#if s.intro}<p class="intro">{s.intro}</p>{/if}
            <ul class="goals">
              {#each s.goals as g (g.id)}
                {@const ok = n.doneIds.has(g.id)}
                <li class:ok class:now={n.here?.id === g.id}>
                  <span class="ck" aria-hidden="true">{#if ok}<Icon name="check" size={14} />{/if}</span>
                  <span class="gt"><b>{g.title}</b>{#if quoteIds.has(g.id)}<span class="quote">— из книги квестов</span>{/if}{#if !ok && g.hint}<span>{g.hint}</span>{/if}</span>
                  {#if ok}<span class="sr">выполнено</span>{/if}
                </li>
              {/each}
            </ul>
          {/if}
        </div>
      {/each}
    </section>

    <p class="foot muted"><Icon name="keyboard" size={14} />{saved ? 'В игре: клавиша G — «Что дальше?» (VORDA Nexus), работает без сети.' : 'Кладём путеводитель в сборку для подсказки в игре…'}</p>
  {/if}
</div>

<style>
  .gd {
    display: grid;
    gap: 14px;
    max-width: 880px;
  }
  .lbl {
    font-size: 12px;
    text-transform: uppercase;
    letter-spacing: 0.05em;
    color: var(--ink-3);
  }
  .sub,
  .hint,
  .intro {
    color: var(--ink-3);
    font-size: 14px;
  }
  .top {
    display: flex;
    gap: 16px;
    align-items: center;
    padding: 16px 18px;
  }
  .ring {
    --p: 0;
    flex: none;
    width: 64px;
    height: 64px;
    border-radius: 50%;
    display: grid;
    place-items: center;
    background:
      radial-gradient(closest-side, var(--bg-2) 76%, transparent 78%),
      conic-gradient(var(--ac) calc(var(--p) * 360deg), var(--line) 0);
    font-size: 14px;
    font-weight: 600;
  }
  .tt {
    flex: 1;
    display: grid;
    gap: 3px;
    min-width: 0;
  }
  .tt b {
    font-size: 22px;
  }
  .here {
    display: grid;
    gap: 8px;
    padding: 20px 22px;
    border-color: var(--ac-line);
    background: linear-gradient(135deg, var(--ac-soft), transparent 60%), var(--glass-solid);
  }
  .here h3 {
    margin: 0;
    font-size: 26px;
    line-height: 1.2;
  }
  .here .hint {
    margin: 0;
    font-size: 16px;
    color: var(--ink-2);
  }
  .here.won {
    justify-items: start;
  }
  .items {
    display: flex;
    gap: 6px;
    flex-wrap: wrap;
  }
  .chip {
    padding: 4px 10px;
    border-radius: 99px;
    background: var(--bg-3);
    font-size: 13px;
    box-shadow: inset 0 0 0 1px var(--line);
  }
  .acts {
    display: flex;
    gap: 10px;
    margin-top: 6px;
    flex-wrap: wrap;
  }
  .quote {
    font-size: 13px;
    font-style: italic;
    color: var(--ac);
  }
  .next {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(240px, 1fr));
    gap: 10px;
  }
  .nx {
    display: grid;
    gap: 4px;
    padding: 14px 16px;
  }
  .stages {
    display: grid;
    gap: 8px;
  }
  .stg {
    padding: 0;
    overflow: hidden;
  }
  .stg.done {
    opacity: 0.78;
  }
  .stg.cur {
    border-color: var(--ac-line);
  }
  .sh {
    width: 100%;
    display: flex;
    gap: 12px;
    align-items: center;
    padding: 12px 16px;
    border: 0;
    background: none;
    color: var(--ink);
    font: inherit;
    text-align: left;
    cursor: pointer;
  }
  .num {
    flex: none;
    width: 28px;
    height: 28px;
    border-radius: 50%;
    display: grid;
    place-items: center;
    background: var(--bg-3);
    font-weight: 600;
    font-size: 14px;
  }
  .done .num {
    background: var(--ok-soft, color-mix(in srgb, #5fd38d 18%, transparent));
    color: var(--ok, #5fd38d);
  }
  .cur .num {
    background: var(--ac);
    color: var(--ac-ink);
  }
  .st {
    flex: 1;
    display: grid;
    gap: 2px;
  }
  .st span {
    font-size: 13px;
    color: var(--ink-3);
  }
  .intro {
    margin: 0 16px 8px 56px;
  }
  .goals {
    list-style: none;
    margin: 0;
    padding: 0 16px 14px 56px;
    display: grid;
    gap: 8px;
  }
  .goals li {
    display: flex;
    gap: 10px;
    align-items: flex-start;
  }
  .ck {
    flex: none;
    width: 18px;
    height: 18px;
    margin-top: 2px;
    border-radius: 5px;
    display: grid;
    place-items: center;
    box-shadow: inset 0 0 0 1.5px var(--line);
  }
  .ok .ck {
    background: var(--ok, #5fd38d);
    color: #08130c;
    box-shadow: none;
  }
  .now .ck {
    box-shadow: inset 0 0 0 2px var(--ac);
  }
  .gt {
    display: grid;
    gap: 2px;
  }
  .ok .gt b {
    color: var(--ink-3);
    font-weight: 500;
  }
  .gt span {
    font-size: 13px;
    color: var(--ink-3);
  }
  .sr {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip: rect(0 0 0 0);
  }
  .foot {
    display: flex;
    gap: 8px;
    align-items: center;
    font-size: 13px;
  }
  .empty {
    display: flex;
    gap: 14px;
    align-items: center;
    padding: 18px;
  }
  .empty div {
    flex: 1;
    display: grid;
    gap: 4px;
  }
  .sk {
    display: grid;
    gap: 12px;
    padding: 20px;
  }
  .sk span {
    height: 18px;
    border-radius: 8px;
    background: var(--line);
    animation: sk 1.4s ease-in-out infinite;
  }
  .sk span:first-child {
    height: 32px;
    width: 50%;
  }
  @keyframes sk {
    50% {
      opacity: 0.4;
    }
  }
  @media (prefers-reduced-motion: reduce) {
    .sk span {
      animation: none;
    }
  }
</style>
