<script lang="ts">
  import { plural } from '../logic/text';
  // «Подобрать с VORDA AI» (владелец 27.11: плотнее и красивее, без обложек чужих сборок). Один экран вместо четырёх
  // полупустых шагов: крупное поле «опиши словами» с примерами → жанры (иллюстрации жанров кодом, art/GenreArt) →
  // с кем / сложность / размер рядом и строка про ПК → живой ход подбора → три сборки с понятными «почему».
  // Запрос к VORDA AI собирается из выбора и текста (logic/aiPick.ts → pickPrompt); ПК учитывает ядро.
  import Sheet from '../components/Sheet.svelte';
  import Cover from '../components/Cover.svelte';
  import Icon from '../icons/Icon.svelte';
  import GenreArt from '../art/GenreArt.svelte';
  import type { IconName } from '../icons/icons';
  import { call, type AiPick, type AiPickAnswers, type PackSummary } from '../bridge';
  import { PICK_EXAMPLES, PICK_LEVEL, PICK_SIZE, PICK_THEMES, PICK_WITH, pickPrompt, pickSummary, rankPicks, themesFromNote, toggleTheme, type PickOption, type PickTheme } from '../logic/aiPick';
  import { onMount } from 'svelte';
  import { app } from '../state/app.svelte';
  import { go } from '../state/router.svelte';
  import { sfx } from '../sound/audio';

  let { onclose }: { onclose: () => void } = $props();

  let innerWidth = $state(1280);
  const width = $derived(Math.round(Math.min(1180, Math.max(720, innerWidth * 0.68))));

  let play = $state<PickTheme[]>([]);
  let mate = $state<AiPickAnswers['with']>('solo');
  let level = $state<AiPickAnswers['difficulty']>('medium');
  // На слабом ПК по умолчанию — лёгкая сборка
  let size = $state<AiPickAnswers['size']>(app.system && app.system.ramMb < 8 * 1024 ? 'light' : 'big');
  let note = $state('');
  let busy = $state(false);
  let error = $state<string | null>(null);
  let res = $state.raw<AiPick[] | null>(null);
  let stage = $state(0);

  // Что поняли из текста — подсвечиваем и добавляем к выбору при подборе
  const heard = $derived(themesFromNote(note).filter((t) => !play.includes(t)));
  const chosen = $derived([...play, ...heard].slice(0, 3));
  const ready = $derived(chosen.length > 0 || note.trim().length >= 3);
  const answers = (): AiPickAnswers => ({ play: chosen, with: mate, difficulty: level, size, ...(note.trim() ? { note: note.trim() } : {}) });
  const pc = $derived(app.system ? `${Math.round(app.system.ramMb / 1024)} ГБ памяти · ${app.system.cpuThreads} потоков${app.system.gpuName ? ` · ${app.system.gpuName.replace(/\(R\)|\(TM\)|NVIDIA |AMD /g, '').trim()}` : ''}` : null);

  // Сразу подходит из каталога (высокий экран): тот же рейтинг, что у подбора, без запроса к VORDA AI — меняется с каждым кликом
  let pool = $state.raw<PackSummary[]>([]);
  onMount(() => {
    void call('catalog_recommend', { limit: 48 })
      .then((l) => (pool = l))
      .catch(() => {});
  });
  const quick = $derived(chosen.length ? rankPicks(pool, answers(), app.system, 4) : pool.slice(0, 4).map((p) => ({ pack: p, reason: p.phrase, badges: [] })));

  // Живой ход подбора: что сейчас делается (без выдуманных процентов)
  const STAGES = ['Смотрю каталог VORDA', 'Сверяю с твоим ПК', 'Выбираю три лучшие'];
  let timer: ReturnType<typeof setTimeout> | null = null;
  function tick() {
    if (!busy || stage >= STAGES.length - 1) return;
    timer = setTimeout(() => {
      stage += 1;
      tick();
    }, 900);
  }

  async function run() {
    if (!ready || busy) return;
    busy = true;
    error = null;
    res = null;
    stage = 0;
    sfx('select');
    tick();
    try {
      const a = answers();
      res = await call('catalog_ai_pick', { prompt: pickPrompt(a, app.system), answers: a });
      sfx('ready');
    } catch (e) {
      error = (e as Error).message;
    } finally {
      busy = false;
      if (timer) clearTimeout(timer);
    }
  }
  function example(i: number) {
    const ex = PICK_EXAMPLES[i];
    play = [...ex.play];
    mate = ex.with;
    level = ex.difficulty;
    size = ex.size;
    note = '';
    sfx('select');
  }
  function pickTheme(id: PickTheme) {
    play = toggleTheme(play, id);
    sfx('select');
  }
  function open(p: PackSummary) {
    onclose();
    go({ name: 'pack', id: p.id });
  }
  function again() {
    res = null;
    error = null;
    sfx('back');
  }
  const showing = $derived(busy || res !== null || error !== null);
</script>

<svelte:window bind:innerWidth />

{#snippet seg<T extends string>(label: string, list: PickOption<T>[], current: T, set: (v: T) => void)}
  <div class="grp">
    <span class="gl">{label}</span>
    <div class="seg" role="radiogroup" aria-label={label}>
      {#each list as o (o.id)}
        <button class="sg fx" role="radio" aria-checked={current === o.id} class:on={current === o.id} style:--tone={o.tone} title={o.hint} onclick={() => (set(o.id), sfx('select'))}>
          <Icon name={o.icon as IconName} size={16} />{o.label}
        </button>
      {/each}
    </div>
  </div>
{/snippet}

<Sheet title="Подобрать с VORDA AI" {onclose} {width}>
  <div class="pick">
    <!-- крупный запрос: можно просто написать, можно кликать -->
    <form class="ask" onsubmit={(e) => (e.preventDefault(), void run())}>
      <span class="ai"><Icon name="ai" size={22} /></span>
      <input class="q" bind:value={note} maxlength="300" placeholder="Опиши, во что хочешь поиграть: «магия и боссы, играем вдвоём»" aria-label="Пожелание к сборке" />
      <button class="btn primary fx go" type="submit" disabled={!ready || busy}><Icon name="sparkles" size={16} />{busy ? 'Подбираю…' : 'Подобрать'}</button>
    </form>
    <div class="ex" aria-label="Примеры">
      {#each PICK_EXAMPLES as ex, i (ex.label)}
        <button class="chip fx tight" onclick={() => example(i)}>{ex.label}</button>
      {/each}
    </div>

    {#if !showing}
      <section class="genres-wrap" aria-label="Во что играть">
        <h3 class="lbl">Во что играть <small>до трёх · {chosen.length}/3</small>{#if heard.length}<span class="heard"><Icon name="check" size={13} />понял из текста: {heard.map((t) => PICK_THEMES.find((x) => x.id === t)?.label).join(', ')}</span>{/if}</h3>
        <div class="genres">
          {#each PICK_THEMES as t, i (t.id)}
            {@const on = chosen.includes(t.id)}
            <button class="gt fx" class:on aria-pressed={on} style:animation-delay="{i * 30}ms" onclick={() => pickTheme(t.id)}>
              <span class="art"><GenreArt id={t.id} active={on} /></span>
              <span class="gc"><b>{t.label}</b><small>{t.hint}</small></span>
              {#if on}<span class="tick"><Icon name="check" size={13} /></span>{/if}
            </button>
          {/each}
        </div>
      </section>

      <div class="opts">
        {@render seg('С кем', PICK_WITH, mate, (v) => (mate = v))}
        {@render seg('Сложность', PICK_LEVEL, level, (v) => (level = v))}
        {@render seg('Сборка', PICK_SIZE, size, (v) => (size = v))}
      </div>

      <footer class="act">
        <span class="pc">{#if pc}<Icon name="cpu" size={15} />Твой ПК: {pc} — возьмём только то, что потянет{:else}<Icon name="cpu" size={15} />ПК учтём сами{/if}</span>
        <span class="sum">{pickSummary(answers()) || 'Выбери жанр или напиши, во что хочешь'}</span>
        <button class="btn primary big fx" disabled={!ready} onclick={run}><Icon name="sparkles" size={17} />Подобрать 3 сборки</button>
      </footer>
      {#if quick.length}
        <section class="quick" aria-label="Сразу подходит из каталога">
          <h3 class="lbl">{chosen.length ? 'Сразу подходит из каталога' : 'Популярное в каталоге'} <small>VORDA AI подберёт точнее</small></h3>
          <div class="qrow">
            {#each quick as r (r.pack.id)}
              <button class="qc fx" onclick={() => open(r.pack)}>
                <span class="qcv"><Cover src={r.pack.cover} id={r.pack.id} name={r.pack.name} loader={r.pack.loader} width={240} height={135} /></span>
                <span class="qt"><b>{r.pack.name}</b><small>{(r.badges ?? []).slice(0, 2).map((b) => b.label).join(' · ') || r.pack.phrase}</small></span>
              </button>
            {/each}
          </div>
        </section>
      {/if}
    {:else}
      <div class="head2">
        <span class="sum2"><Icon name="ai" size={16} />{pickSummary(answers())}</span>
        {#if !busy}<button class="btn sm ghost fx" onclick={again}><Icon name="back" size={14} />Изменить выбор</button>{/if}
      </div>

      {#if busy}
        <ol class="steps" aria-live="polite">
          {#each STAGES as s, i (s)}
            <li class:ok={i < stage} class:now={i === stage}><span class="sd">{#if i < stage}<Icon name="check" size={12} />{:else if i === stage}<span class="spin"></span>{:else}{i + 1}{/if}</span>{s}</li>
          {/each}
        </ol>
        <div class="res">{#each [0, 1, 2] as k (k)}<div class="card sk" style:animation-delay="{k * 120}ms"></div>{/each}</div>
      {:else if error}
        <div class="errbox" role="alert">
          <Icon name="alert" size={20} />
          <span>{error}</span>
          <button class="btn sm fx" onclick={run}><Icon name="refresh" size={14} />Ещё раз</button>
        </div>
      {:else if res}
        {#if res.length}
          <div class="res">
            {#each res as r, i (r.pack.id)}
              <article class="card" style:animation-delay="{i * 90}ms">
                <button class="cv fx" onclick={() => open(r.pack)} aria-label="Открыть {r.pack.name}">
                  <Cover src={r.pack.cover} id={r.pack.id} name={r.pack.name} loader={r.pack.loader} version={r.pack.version} modCount={r.pack.modCount} width={360} height={200} />
                  <span class="rank">{i + 1}</span>
                </button>
                <div class="cb">
                  <b class="cn">{r.pack.name}</b>
                  <span class="meta">{r.pack.loader.charAt(0).toUpperCase() + r.pack.loader.slice(1)} {r.pack.version}{r.pack.modCount ? ` · ${r.pack.modCount} ${plural(r.pack.modCount, ['мод', 'мода', 'модов'])}` : ''}</span>
                  {#if r.pack.phrase}<p class="ph">{r.pack.phrase}</p>{/if}
                  <span class="badges">
                    {#each r.badges ?? [] as b (b.label)}<span class="bd"><Icon name={b.icon as IconName} size={13} />{b.label}</span>{/each}
                  </span>
                  <button class="btn sm primary fx open" onclick={() => open(r.pack)}>Открыть<Icon name="next" size={14} /></button>
                </div>
              </article>
            {/each}
          </div>
        {:else}
          <div class="errbox"><Icon name="search" size={20} /><span>Под такой выбор ничего не нашлось — убери жанр или напиши словами.</span></div>
        {/if}
      {/if}
    {/if}
  </div>
</Sheet>

<style>
  .pick {
    display: grid;
    gap: 14px;
  }
  /* запрос */
  .ask {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 8px 8px 8px 14px;
    border-radius: var(--r2);
    background: var(--bg-3);
    border: 1px solid var(--line-2);
    transition: border-color var(--t-el), box-shadow var(--t-el);
  }
  .ask:focus-within {
    border-color: var(--ac);
    box-shadow: 0 0 0 3px var(--ac-soft);
  }
  .ai {
    flex: none;
    color: var(--ac);
  }
  .q {
    flex: 1;
    min-width: 0;
    height: 44px;
    border: 0;
    outline: 0;
    background: transparent;
    color: var(--ink);
    font: inherit;
    font-size: 16px;
  }
  .q::placeholder {
    color: var(--ink-3);
  }
  .go {
    flex: none;
  }
  .ex {
    display: flex;
    flex-wrap: nowrap;
    overflow: hidden;
    mask-image: linear-gradient(90deg, #000 88%, transparent);
    align-items: center;
    gap: 6px;
    margin-top: -6px;
  }
  .ex .chip {
    flex: none;
    height: 28px;
    font-size: 12.5px;
  }
  .heard {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    margin-left: 4px;
    font-size: 12px;
    color: var(--ok);
  }
  /* жанры */
  .genres-wrap {
    display: grid;
    gap: 8px;
  }
  .lbl small {
    margin-left: 6px;
    font-weight: 500;
    color: var(--ink-3);
    text-transform: none;
    letter-spacing: 0;
  }
  .genres {
    display: grid;
    grid-template-columns: repeat(5, minmax(0, 1fr));
    gap: 10px;
  }
  .gt {
    position: relative;
    display: grid;
    grid-template-rows: auto auto;
    padding: 0;
    border: 1px solid var(--line);
    border-radius: var(--r2);
    background: var(--fill);
    color: inherit;
    text-align: left;
    overflow: hidden;
    cursor: pointer;
    animation: pop var(--t-el) var(--ease-in) both;
    transition: transform 160ms var(--ease), border-color var(--t-el), box-shadow var(--t-el);
  }
  .gt:hover {
    transform: translateY(-2px);
    border-color: var(--line-2);
  }
  .gt.on {
    border-color: var(--ac);
    box-shadow: 0 0 0 2px var(--ac-soft), 0 10px 26px rgba(0, 0, 0, 0.4);
  }
  .art {
    display: block;
    aspect-ratio: 16 / 9;
    overflow: hidden;
    filter: saturate(0.9) brightness(0.92);
    transition: filter var(--t-el);
  }
  .gt:hover .art,
  .gt.on .art {
    filter: none;
  }
  /* подпись поверх картинки — плитка ниже, экран помещается на 1280×720 */
  .gc {
    position: absolute;
    left: 0;
    right: 0;
    bottom: 0;
    display: grid;
    gap: 0;
    padding: 18px 10px 7px;
    background: linear-gradient(180deg, transparent, rgba(6, 7, 12, 0.82) 55%);
    pointer-events: none;
  }
  .gc b {
    font-size: 13.5px;
  }
  .gc small {
    font-size: 11px;
    color: rgba(255, 255, 255, 0.62);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .tick {
    position: absolute;
    top: 7px;
    right: 7px;
    display: grid;
    place-items: center;
    width: 22px;
    height: 22px;
    border-radius: 50%;
    background: var(--ac);
    color: #111;
    animation: pop var(--t-el) var(--ease-in) both;
  }
  /* с кем / сложность / размер */
  .opts {
    display: grid;
    grid-template-columns: 1.15fr 1.15fr 0.8fr;
    gap: 10px;
  }
  .grp {
    display: grid;
    gap: 6px;
    padding: 10px;
    border-radius: var(--r2);
    background: var(--fill);
    border: 1px solid var(--line);
  }
  .gl {
    font-size: 11.5px;
    font-weight: 700;
    letter-spacing: 0.04em;
    text-transform: uppercase;
    color: var(--ink-3);
  }
  .seg {
    display: flex;
    gap: 4px;
  }
  .sg {
    flex: 1;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 6px;
    min-width: 0;
    height: 36px;
    padding: 0 8px;
    border-radius: 10px;
    border: 1px solid transparent;
    background: var(--bg-3);
    color: var(--ink-2);
    font: inherit;
    font-size: 13px;
    font-weight: 600;
    white-space: nowrap;
    cursor: pointer;
  }
  .sg :global(svg) {
    color: var(--tone, var(--ac));
  }
  .sg.on {
    color: #fff;
    border-color: color-mix(in srgb, var(--tone, var(--ac)) 70%, transparent);
    background: color-mix(in srgb, var(--tone, var(--ac)) 22%, var(--bg-3));
  }
  /* низ */
  .act {
    position: sticky;
    bottom: 0;
    display: grid;
    grid-template-columns: 1fr auto;
    grid-template-areas: 'pc go' 'sum go';
    align-items: center;
    gap: 2px 14px;
    padding: 12px 14px;
    border-radius: var(--r2);
    background: color-mix(in srgb, var(--bg-2) 92%, transparent);
    border: 1px solid var(--line);
    backdrop-filter: blur(6px);
  }
  .pc {
    grid-area: pc;
    display: inline-flex;
    align-items: center;
    gap: 6px;
    font-size: 12px;
    color: var(--ink-3);
    min-width: 0;
  }
  .sum {
    grid-area: sum;
    font-size: 14px;
    font-weight: 700;
    color: var(--ink);
  }
  .act .btn {
    grid-area: go;
  }
  /* ход и результат */
  .head2 {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
  }
  .sum2 {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    font-weight: 700;
    color: var(--ink);
  }
  .steps {
    display: flex;
    gap: 8px;
    margin: 0;
    padding: 0;
    list-style: none;
  }
  .steps li {
    flex: 1;
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 10px 12px;
    border-radius: var(--r2);
    background: var(--fill);
    border: 1px solid var(--line);
    font-size: 13px;
    color: var(--ink-3);
    transition: color var(--t-el), border-color var(--t-el);
  }
  .steps li.now {
    color: #fff;
    border-color: var(--ac-line);
  }
  .steps li.ok {
    color: var(--ink-2);
  }
  .sd {
    display: grid;
    place-items: center;
    width: 20px;
    height: 20px;
    flex: none;
    border-radius: 7px;
    background: var(--bg-3);
    font-size: 11px;
    font-weight: 800;
  }
  .steps li.ok .sd {
    background: var(--ok-soft);
    color: var(--ok);
  }
  .res {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: 12px;
  }
  .card {
    display: grid;
    grid-template-rows: auto 1fr;
    border: 1px solid var(--line);
    border-radius: var(--r2);
    background: var(--fill);
    overflow: hidden;
    animation: pop var(--t-el) var(--ease-in) both;
  }
  .card.sk {
    min-height: 300px;
    animation: pulse 1.4s infinite;
  }
  .cv {
    position: relative;
    display: block;
    aspect-ratio: 16 / 9;
    padding: 0;
    border: 0;
    overflow: hidden;
    cursor: pointer;
  }
  .rank {
    position: absolute;
    top: 8px;
    left: 8px;
    display: grid;
    place-items: center;
    width: 26px;
    height: 26px;
    border-radius: 8px;
    background: rgba(0, 0, 0, 0.6);
    color: #fff;
    font-weight: 800;
    font-size: 13px;
  }
  .cb {
    display: grid;
    align-content: start;
    gap: 6px;
    padding: 10px 12px 12px;
  }
  .cn {
    font-size: 15px;
  }
  .meta {
    font-size: 12px;
    color: var(--ink-3);
  }
  .ph {
    margin: 0;
    font-size: 12.5px;
    line-height: 1.4;
    color: var(--ink-2);
    display: -webkit-box;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    -webkit-box-orient: vertical;
    overflow: hidden;
  }
  .badges {
    display: flex;
    flex-wrap: wrap;
    gap: 4px;
  }
  .bd {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    padding: 3px 7px;
    border-radius: 999px;
    background: var(--fill-2);
    font-size: 11.5px;
    color: var(--ink-2);
  }
  .open {
    justify-self: start;
    margin-top: 4px;
  }
  .errbox {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 14px;
    border-radius: var(--r2);
    background: var(--fill);
    color: var(--ink-2);
  }
  .errbox .btn {
    margin-left: auto;
  }
  .quick {
    display: none;
    gap: 8px;
  }
  .qrow {
    display: grid;
    grid-template-columns: repeat(4, minmax(0, 1fr));
    gap: 10px;
  }
  .qc {
    display: grid;
    padding: 0;
    border: 1px solid var(--line);
    border-radius: var(--r2);
    background: var(--fill);
    color: inherit;
    text-align: left;
    overflow: hidden;
    cursor: pointer;
    transition: transform 160ms var(--ease), border-color var(--t-el);
  }
  .qc:hover {
    transform: translateY(-2px);
    border-color: var(--line-2);
  }
  .qcv {
    display: block;
    aspect-ratio: 2 / 1;
    overflow: hidden;
  }
  .qt {
    display: grid;
    gap: 1px;
    padding: 7px 10px 9px;
    min-width: 0;
  }
  .qt b,
  .qt small {
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .qt small {
    font-size: 11.5px;
    color: var(--ink-3);
  }
  /* высокий экран (1920×1080): крупнее жанры и выбор — экран заполнен по делу, без пустого низа */
  @media (min-height: 900px) {
    .pick {
      gap: 18px;
    }
    .q {
      height: 52px;
      font-size: 17px;
    }
    .art {
      aspect-ratio: 4 / 3;
    }
    .gc b {
      font-size: 15px;
    }
    .gc small {
      font-size: 12px;
    }
    .sg {
      height: 42px;
      font-size: 14px;
    }
    .grp {
      padding: 12px;
    }
    .act {
      padding: 16px 18px;
    }
    .card.sk {
      min-height: 380px;
    }
    .quick {
      display: grid;
    }
  }
  @media (max-width: 1100px) {
    .genres {
      grid-template-columns: repeat(4, minmax(0, 1fr));
    }
    .opts {
      grid-template-columns: 1fr 1fr;
    }
  }
  @media (max-width: 760px) {
    .genres {
      grid-template-columns: repeat(2, minmax(0, 1fr));
    }
    .opts,
    .res,
    .steps {
      grid-template-columns: 1fr;
      flex-direction: column;
    }
  }
  :global(:root[data-gfx='low']) .gt,
  :global(:root[data-gfx='low']) .card {
    animation: none;
  }
</style>
