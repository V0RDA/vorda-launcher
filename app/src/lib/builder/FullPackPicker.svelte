<script lang="ts" module>
  // 28.11: находки VORDA AI на время сеанса — «Изменить выбор» → тот же выбор жанров снова не ждёт ИИ ещё раз
  const aiMemo = new Map<string, Promise<{ name: string; slug: string; why: string }[]>>();
</script>

<script lang="ts">
  import { plural } from '../logic/text';
  // «Собрать целиком» (OWNER 23.11): VORDA AI собирает полную сборку под версию и загрузчик конструктора.
  // Плитки жанров с иллюстрацией жанра кодом (art/GenreArt, владелец 27.11: без обложек), до 9, сколько модов (20/50/100/150 или своё число 10–150) → итог списком с «почему этот мод» и кнопкой «Собрать».
  // Логика — fullPack.ts; находки ИИ — команда моста ai_full_pack (сайт: режим build, <pick full>).
  import Icon from '../icons/Icon.svelte';
  import ModIcon from '../components/ModIcon.svelte';
  import GenreArt from '../art/GenreArt.svelte';
  import { call } from '../bridge';
  import { contentApi, type ContentTarget } from '../bridge/content';
  import type { CartItem } from '../content/logic';
  import { GENRES, GROUP_LABEL, MAX_GENRES, MAX_SIZE, MIN_SIZE, PACK_SIZES, buildFullPack, clampSize, fullPackRequest, genreOf, toggleGenre, type FullPack, type GenreId, type PackPick, type PackSize } from './fullPack';
  import { sfx } from '../sound/audio';
  import type { IconName } from '../icons/icons';

  let {
    target,
    cart,
    onadd,
    onbuild,
  }: {
    target: ContentTarget;
    cart: CartItem[];
    onadd: (items: CartItem[]) => void;
    /** Собрать сразу: позиции, название и готовый список установки (null — пусть конструктор проверит сам) */
    onbuild?: (items: CartItem[], name: string, install: { key: string; kind: CartItem['kind']; title?: string | null }[] | null) => void;
  } = $props();

  let genres = $state<GenreId[]>([]);
  let size = $state<PackSize>(50);
  // Своё число: пока вводят — строка, в размер попадает только допустимое (10–150)
  let own = $state('');
  const custom = $derived(!PACK_SIZES.includes(size));
  function setOwn(v: string) {
    own = v.replace(/D/g, '').slice(0, 3);
    if (own) size = clampSize(Number(own));
  }
  const genreLine = $derived(genres.length > 3 ? `${genres.length} ${genres.length < 5 ? 'жанра' : 'жанров'}` : genres.map((g) => genreOf(g).label).join(' + '));
  let running = $state(false);
  let stage = $state('');
  let result = $state<FullPack | null>(null);
  let removed = $state<string[]>([]);
  let error = $state<string | null>(null);
  let token = 0;
  // Итог считался для этой корзины и цели; поменялись — «Собрать» перепроверит планом
  let madeFor = '';
  const sigNow = $derived(`${target.minecraft}|${target.loader}#${cart.map((c) => c.key).join(',')}`);

  function pickGenre(id: GenreId) {
    sfx('select');
    genres = toggleGenre(genres, id);
  }
  async function start() {
    if (!genres.length || running) return;
    const my = ++token;
    running = true;
    error = null;
    result = null;
    removed = [];
    sfx('open');
    const t = target;
    const choice = { genres: [...genres], size };
    const now = cart.map(({ key, kind, title }) => ({ key, kind, title }));
    madeFor = sigNow;
    try {
      const api = await contentApi();
      const r = await buildFullPack(api, t, choice, now, {
        ai: (have) => {
          const memo = JSON.stringify([t.minecraft, t.loader, [...choice.genres].sort(), choice.size]);
          let p = aiMemo.get(memo);
          if (!p) {
            p = call('ai_full_pack', { request: fullPackRequest(t, choice, have) }).then((r) => r.mods);
            aiMemo.set(memo, p);
            p.catch(() => aiMemo.delete(memo)); // неудачу не запоминаем
          }
          return p;
        },
        onStage: (s) => my === token && (stage = s),
      });
      if (my !== token) return;
      result = r;
      if (!r.plan) error = r.message;
      sfx(r.picks.length ? 'ready' : 'error');
    } catch (e) {
      if (my === token) error = (e as Error).message;
    } finally {
      if (my === token) running = false;
    }
  }
  function cancel() {
    token++;
    running = false;
    stage = '';
  }
  const shown = $derived((result?.picks ?? []).filter((p) => !removed.includes(p.key)));
  /** Группы итога: FPS, основа, по жанрам, находки ИИ, ещё по теме. */
  const groups = $derived.by(() => {
    const out: { id: string; label: string; icon: IconName; tone: string | null; list: PackPick[] }[] = [];
    const push = (id: string, label: string, icon: IconName, tone: string | null, list: PackPick[]) => list.length && out.push({ id, label, icon, tone, list });
    push('fps', GROUP_LABEL.fps, 'bolt', null, shown.filter((p) => p.group === 'fps'));
    push('base', GROUP_LABEL.base, 'star', null, shown.filter((p) => p.group === 'base'));
    for (const g of result ? [...new Set(shown.filter((p) => p.group === 'genre').map((p) => p.genre!))] : []) {
      const gen = genreOf(g);
      push(`g-${g}`, gen.label, gen.icon, gen.tone, shown.filter((p) => p.group === 'genre' && p.genre === g));
    }
    push('ai', GROUP_LABEL.ai, 'ai', null, shown.filter((p) => p.group === 'ai'));
    push('extra', GROUP_LABEL.extra, 'puzzle', null, shown.filter((p) => p.group === 'extra'));
    return out;
  });
  const items = (): CartItem[] => shown.map((p) => ({ key: p.key, kind: p.kind, title: p.title, icon: p.icon, from: 'ai-pack' }));
  function toCart() {
    sfx('select');
    onadd(items());
    result = null;
  }
  function build() {
    if (!result) return;
    const untouched = !removed.length && madeFor === sigNow && !!result.plan?.ok;
    sfx('open');
    onbuild?.(items(), result.name, untouched ? result.plan!.install : null);
    result = null;
  }
  function drop(p: PackPick) {
    sfx('off');
    removed = [...removed, p.key];
  }
</script>

<section class="fp" aria-label="Собрать целиком с VORDA AI">
  <div class="hd">
    <Icon name="ai" size={16} /><b>Собрать целиком</b>
    <span class="muted">Minecraft {target.minecraft} · {target.loader}</span>
  </div>

  {#if !result && !running}
    <div class="genres" role="group" aria-label="Жанры — можно несколько">
      {#each GENRES as g, i (g.id)}
        {@const on = genres.includes(g.id)}
        <button class="gt fx" class:on style:--tone={g.tone} style:animation-delay="{i * 40}ms" aria-pressed={on} onclick={() => pickGenre(g.id)}>
          <span class="gart"><GenreArt id={g.id} active={on} /></span>
          <span class="gtx"><b>{g.label}</b><small>{g.hint}</small></span>
          {#if on}<span class="ok"><Icon name="check" size={13} /></span>{/if}
        </button>
      {/each}
    </div>
    <div class="ctl">
      <div class="sizes" role="radiogroup" aria-label="Сколько модов">
        <span class="muted small">Модов:</span>
        {#each PACK_SIZES as n (n)}
          <button class="sz fx" class:on={size === n} role="radio" aria-checked={size === n} onclick={() => ((size = n), (own = ''), sfx('select'))}>{n}</button>
        {/each}
        <label class="own" class:on={custom}>
          <span class="muted small">или</span>
          <input type="text" inputmode="numeric" placeholder="своё" value={own} oninput={(e) => setOwn(e.currentTarget.value)} onblur={() => own && (own = String(size))} aria-label="Своё число модов, от {MIN_SIZE} до {MAX_SIZE}" />
        </label>
      </div>
      <button class="btn primary fx" disabled={!genres.length} onclick={start}>
        <Icon name="sparkles" size={16} />{genres.length ? `Подобрать: ${genreLine} · ${size}` : `Выбери жанры (до ${MAX_GENRES})`}
      </button>
    </div>
    {#if error}<p class="err small" role="alert">{error}</p>{/if}
  {:else if running}
    <div class="run" aria-live="polite">
      <span class="spin"></span>
      <div>
        <b>{stage || 'Собираю…'}</b>
        <p class="muted small">{genreLine} · {size} {plural(size, ['мод', 'мода', 'модов'])}</p>
      </div>
      <button class="btn sm ghost fx" onclick={cancel}>Отмена</button>
    </div>
    <div class="skel">{#each [0, 1, 2, 3, 4, 5] as k (k)}<span style:animation-delay="{k * 90}ms"></span>{/each}</div>
  {:else if result}
    <div class="sum">
      <div>
        <b class="nm">{result.name}</b>
        <span class="muted small">{shown.length} из {result.picks.length} · {result.message}{result.aiUsed ? ' · с находками VORDA AI' : ''}</span>
      </div>
      <div class="acts">
        <button class="btn ghost sm fx" onclick={() => ((result = null), sfx('back'))}>Изменить выбор</button>
        <button class="btn sm fx" disabled={!shown.length} onclick={toCart}>В корзину</button>
        <button class="btn primary fx" disabled={!shown.length || !onbuild} onclick={build}><Icon name="download" size={16} />Собрать</button>
      </div>
    </div>
    <div class="groups">
      {#each groups as gr (gr.id)}
        <div class="grp" style:--tone={gr.tone ?? 'var(--ac)'}>
          <h4><Icon name={gr.icon} size={14} />{gr.label}<em>{gr.list.length}</em></h4>
          <ul>
            {#each gr.list as p (p.key)}
              <li>
                <ModIcon src={p.icon} title={p.title} size={28} />
                <span class="pt"><b>{p.title}</b><small>{p.why}</small></span>
                <button class="ibtn tight fx" onclick={() => drop(p)} aria-label="Убрать {p.title}"><Icon name="x" size={13} /></button>
              </li>
            {/each}
          </ul>
        </div>
      {/each}
    </div>
    {#if result.deps.length}
      <details class="more"><summary>Библиотеки и зависимости — добавим сами ({result.deps.length})</summary><p class="muted small">{result.deps.map((d) => d.title).join(', ')}</p></details>
    {/if}
    {#if result.dropped.length}
      <details class="more"><summary>Не вошло — не встанет в эту сборку ({result.dropped.length})</summary>
        <ul class="drops">{#each result.dropped as d (d.title)}<li><b>{d.title}</b> — {d.reason}</li>{/each}</ul>
      </details>
    {/if}
    {#if error}<p class="err small" role="alert">{error}</p>{/if}
  {/if}
</section>

<style>
  .fp {
    display: grid;
    gap: 12px;
    padding: 14px;
    border-radius: var(--r2);
    border: 1px solid var(--ac-line);
    background: linear-gradient(180deg, var(--ac-soft), transparent 80%);
    animation: up var(--t-panel) var(--ease-in) both;
  }
  .hd {
    display: flex;
    align-items: center;
    gap: 8px;
    color: var(--ac);
    flex-wrap: wrap;
  }
  .hd b {
    color: #fff;
  }
  .hd .muted {
    font-size: 12px;
  }
  .genres {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(100px, 1fr));
    gap: 8px;
  }
  .gt {
    position: relative;
    display: grid;
    align-content: start;
    gap: 0;
    padding: 0;
    overflow: hidden;
    border-radius: var(--r2);
    border: 1px solid var(--line);
    background: var(--fill);
    color: inherit;
    text-align: left;
    cursor: pointer;
    animation: pop var(--t-el) var(--ease-in) both;
    transition: transform var(--t-el), border-color var(--t-el), background var(--t-el);
  }
  .gt:hover {
    transform: translateY(-2px);
    border-color: color-mix(in srgb, var(--tone) 60%, transparent);
  }
  .gt.on {
    border-color: var(--tone);
    background: color-mix(in srgb, var(--tone) 16%, var(--fill));
  }
  .gart {
    display: block;
    aspect-ratio: 16 / 9;
    overflow: hidden;
    filter: saturate(0.9) brightness(0.92);
    transition: filter var(--t-el);
  }
  .gt:hover .gart,
  .gt.on .gart {
    filter: none;
  }
  .gtx {
    display: grid;
    gap: 1px;
    padding: 7px 10px 9px;
  }
  .gt b {
    font-size: 13px;
  }
  .gt small {
    font-size: 11px;
    color: var(--ink-3);
    line-height: 1.25;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .gtx {
    min-width: 0;
  }
  .ok {
    position: absolute;
    top: 8px;
    right: 8px;
    display: grid;
    place-items: center;
    width: 22px;
    height: 22px;
    border-radius: 50%;
    background: var(--tone);
    color: #111;
  }
  .ctl {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
  }
  .sizes {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 6px;
  }
  .sz {
    min-width: 52px;
    padding: 7px 10px;
    border-radius: 999px;
    border: 1px solid var(--line);
    background: var(--fill);
    color: inherit;
    font-weight: 600;
    cursor: pointer;
  }
  .own {
    display: inline-flex;
    align-items: center;
    gap: 6px;
  }
  .own input {
    width: 64px;
    padding: 7px 10px;
    border-radius: 999px;
    border: 1px solid var(--line);
    background: var(--fill);
    color: inherit;
    font-weight: 600;
    text-align: center;
  }
  .own.on input {
    border-color: var(--ac);
  }
  .sz.on {
    border-color: var(--ac);
    background: var(--ac);
    color: #111;
  }
  .err {
    color: var(--bad, #e5534b);
    margin: 0;
  }
  .run {
    display: flex;
    align-items: center;
    gap: 12px;
  }
  .run > div {
    flex: 1;
  }
  .run p {
    margin: 2px 0 0;
  }
  .spin {
    width: 22px;
    height: 22px;
    border-radius: 50%;
    border: 3px solid var(--ac-line);
    border-top-color: var(--ac);
    animation: spin 0.9s linear infinite;
  }
  @keyframes spin {
    to {
      transform: rotate(360deg);
    }
  }
  .skel {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(220px, 1fr));
    gap: 8px;
  }
  .skel span {
    height: 44px;
    border-radius: var(--r1, 8px);
    background: var(--fill);
    animation: pulse 1.4s infinite;
  }
  .sum {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
  }
  .sum > div:first-child {
    display: grid;
    gap: 2px;
  }
  .nm {
    font-size: 16px;
  }
  .acts {
    display: flex;
    gap: 8px;
    flex-wrap: wrap;
  }
  .groups {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(280px, 1fr));
    gap: 10px;
    max-height: 520px;
    overflow: auto;
    padding-right: 4px;
    scrollbar-width: thin;
  }
  .grp {
    border: 1px solid var(--line);
    border-radius: var(--r2);
    background: var(--fill);
    padding: 8px 10px;
    align-self: start;
  }
  .grp h4 {
    display: flex;
    align-items: center;
    gap: 6px;
    margin: 0 0 6px;
    font-size: 12.5px;
    color: var(--tone);
  }
  .grp h4 em {
    margin-left: auto;
    font-style: normal;
    color: var(--ink-3);
  }
  .grp ul {
    list-style: none;
    margin: 0;
    padding: 0;
    display: grid;
    gap: 6px;
  }
  .grp li {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .pt {
    flex: 1;
    min-width: 0;
    display: grid;
  }
  .pt b {
    font-size: 13px;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .pt small {
    font-size: 11.5px;
    color: var(--ink-3);
    line-height: 1.25;
  }
  .more summary {
    cursor: pointer;
    font-size: 12.5px;
    color: var(--ink-3);
  }
  .drops {
    margin: 6px 0 0;
    padding-left: 18px;
    font-size: 12px;
    color: var(--ink-3);
  }
  :global(:root[data-gfx='low']) :is(.gt, .fp) {
    animation: none;
  }
</style>
