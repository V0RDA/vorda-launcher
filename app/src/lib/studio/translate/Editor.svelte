<script lang="ts">
  // Студия → «Перевод» → редактор строк (концепт B): источники слева (группы сворачиваются), поиск, фильтр-сегменты
  // «не переведено / VORDA AI / вручную / не проверено / ошибки кодов». Строка раскрывается в широкое поле «было → стало»
  // с живой проверкой кодов, отметкой «проверено» и «Перевести снова» (08.12, удобство Студии).
  import Icon from '$lib/icons/Icon.svelte';
  import { toasts } from '$lib/state/toasts.svelte';
  import { duoRole, duoSaved, onDuoChanged } from '$lib/studio/duo/hook';
  import { api } from './api';
  import { codesProblem, FILTERS, groupSources, num, ORIGIN, pieces } from './logic';
  import type { Report, Row, RowFilter, RowPage } from './types';

  let {
    slug,
    report,
    source = null,
    running,
    onback,
    onrun,
    onapply,
  }: {
    slug: string;
    report: Report;
    source?: string | null;
    running: boolean;
    onback: () => void;
    onrun: (ids: string[], fresh: boolean) => void;
    onapply: () => void;
  } = $props();

  const PAGE = 60;
  let current = $state<string | null>(null);
  let filter = $state<RowFilter>('all');
  let search = $state('');
  let page = $state.raw<RowPage | null>(null);
  let rows = $state<Row[]>([]);
  let drafts = $state<Record<string, string>>({});
  let picked = $state<Record<string, boolean>>({});
  let folded = $state<Record<string, boolean>>({});
  // раскрытая строка: широкое поле «было → стало»
  let open = $state<string | null>(null);
  let loading = $state(false);
  let seq = 0;

  $effect.pre(() => {
    current = source;
  });

  const groups = $derived(groupSources(report.sources));
  const pickedIds = $derived(Object.keys(picked).filter((k) => picked[k]));
  const title = $derived(current ? (report.sources.find((s) => s.id === current)?.title ?? current) : 'Все источники');

  async function load(more = false) {
    const my = ++seq;
    loading = true;
    try {
      const p = await api.rows(slug, { source: current, filter, search: search.trim(), offset: more ? rows.length : 0, limit: PAGE });
      if (my !== seq) return;
      page = p;
      rows = more ? [...rows, ...p.rows] : p.rows;
      if (!more) {
        picked = {};
        if (open && !rows.some((r) => r.id === open)) open = null;
      }
    } catch (e) {
      toasts.error('Не удалось прочитать строки', e instanceof Error ? e.message : String(e));
    } finally {
      if (my === seq) loading = false;
    }
  }

  // перечитываем при смене источника/фильтра и с задержкой — при вводе поиска
  let timer: ReturnType<typeof setTimeout> | null = null;
  $effect(() => {
    void current;
    void filter;
    const q = search;
    if (timer) clearTimeout(timer);
    timer = setTimeout(() => void load(), q ? 220 : 0);
    return () => timer && clearTimeout(timer);
  });

  // Студия вдвоём: правка друга записана — перечитать строки (свои черновики в полях остаются)
  $effect(() => onDuoChanged(slug, 'translate', () => void load()));

  // перевод закончился — показываем свежие строки
  let wasRunning = false;
  $effect(() => {
    if (wasRunning && !running) void load();
    wasRunning = running;
  });

  const draftOf = (r: Row) => drafts[r.id] ?? r.ru ?? '';
  const dirty = (r: Row) => drafts[r.id] !== undefined && drafts[r.id] !== (r.ru ?? '');
  const liveProblem = (r: Row) => {
    const d = drafts[r.id];
    if (d === undefined) return r.problem;
    return d.trim() ? codesProblem(r.en, d, r.kind) : null;
  };
  const editable = (r: Row) => r.origin !== 'mod' && r.origin !== 'pack';

  async function save(r: Row): Promise<boolean> {
    const d = drafts[r.id];
    if (d === undefined || d === (r.ru ?? '')) {
      delete drafts[r.id];
      return true;
    }
    try {
      await api.edit(slug, [{ id: r.id, ru: d.trim() ? d : '' }]);
      const fresh = await api.rows(slug, { source: current, filter: 'all', search: r.key, offset: 0, limit: 5 });
      const got = fresh.rows.find((x) => x.id === r.id);
      rows = rows.map((x) => (x.id === r.id ? (got ?? { ...x, ru: d, origin: 'manual', problem: codesProblem(x.en, d, x.kind) }) : x));
      delete drafts[r.id];
      duoSaved(slug, 'translate');
      return true;
    } catch (e) {
      toasts.error('Правка не сохранилась', e instanceof Error ? e.message : String(e));
      return false;
    }
  }

  async function review(r: Row, ok: boolean) {
    rows = rows.map((x) => (x.id === r.id ? { ...x, ok } : x));
    await api
      .edit(slug, [{ id: r.id, ru: null, ok }])
      .then(() => duoSaved(slug, 'translate'))
      .catch(() => (rows = rows.map((x) => (x.id === r.id ? { ...x, ok: !ok } : x))));
  }

  /** Раскрыть строку; несохранённую правку прежней — сохранить (как раньше при уходе из поля). */
  async function openRow(id: string | null) {
    if (open === id) return;
    const was = rows.find((x) => x.id === open);
    if (was && dirty(was)) await save(was);
    open = id;
  }

  /** Сохранить и перейти к следующей правимой строке — переводчику не нужно тянуться к мыши. */
  async function saveNext(r: Row) {
    if (!(await save(r))) return;
    const i = rows.findIndex((x) => x.id === r.id);
    open = rows.slice(i + 1).find(editable)?.id ?? null;
  }

  function cancel(r: Row) {
    delete drafts[r.id];
    open = null;
  }

  function keydown(e: KeyboardEvent, r: Row) {
    if (e.key === 'Enter' && !e.shiftKey) {
      e.preventDefault();
      void saveNext(r);
    } else if (e.key === 'Escape') {
      e.stopPropagation();
      cancel(r);
    }
  }

  function rowKey(e: KeyboardEvent, r: Row) {
    if (e.target !== e.currentTarget) return;
    if (e.key === 'Enter' || e.key === ' ') {
      e.preventDefault();
      void openRow(open === r.id ? null : r.id);
    }
  }

  function focusEnd(el: HTMLTextAreaElement) {
    el.focus();
    el.setSelectionRange(el.value.length, el.value.length);
  }
</script>

<div class="ed">
  <aside class="panel src" aria-label="Источники">
    <button class="btn sm ghost fx back" onclick={onback}><Icon name="back" size={14} />Сводка</button>
    <button class={['it fx', !current && 'on']} onclick={() => (current = null)}>
      <span class="t">Все источники</span><span class="mono muted">{num(report.counts.total)}</span>
    </button>
    {#each groups as g (g.kind)}
      {@const shown = !folded[g.kind]}
      <button class="grp fx" aria-expanded={shown} onclick={() => (folded[g.kind] = shown)}>
        <span class={['chev', shown && 'open']} aria-hidden="true"><Icon name="down" size={13} /></span>
        <span class="t">{g.label}</span>
        <span class={['mono', g.none ? 'warnc' : 'muted']}>{g.none ? num(g.none) : '✓'}</span>
      </button>
      {#if shown}
        {#each g.sources as s (s.id)}
          <button class={['it sub fx', current === s.id && 'on']} onclick={() => (current = s.id)} title={[s.title, s.version, s.note].filter(Boolean).join(' · ')}>
            <span class="t">{s.title}</span>
            <span class={['mono', s.counts.none ? 'warnc' : 'muted']}>{s.counts.none ? num(s.counts.none) : '✓'}</span>
          </button>
        {/each}
      {/if}
    {/each}
  </aside>

  <section class="panel list" aria-label="Строки перевода">
    <header>
      <div class="hrow">
        <h3 title={title}>{title}</h3>
        <label class="search">
          <Icon name="search" size={15} />
          <input class="input" type="search" placeholder="Ключ, английский или русский текст" bind:value={search} />
        </label>
      </div>
      <div class="seg" role="radiogroup" aria-label="Какие строки показать">
        {#each FILTERS as f (f.id)}
          <button role="radio" aria-checked={filter === f.id} class={['fx', filter === f.id && 'on']} onclick={() => (filter = f.id)}>
            {f.label}{#if page}<span class="mono">{num(page.filters[f.id] ?? 0)}</span>{/if}
          </button>
        {/each}
      </div>
    </header>

    <div class="rows" aria-busy={loading}>
      {#each rows as r (r.id)}
        {@const problem = liveProblem(r)}
        {@const isOpen = open === r.id}
        <div class={['line', problem && 'bad', isOpen && 'open']}>
          <input type="checkbox" class="pick" aria-label="Выбрать строку" bind:checked={picked[r.id]} />
          <div class="head fx" role="button" tabindex="0" aria-expanded={isOpen} onclick={() => openRow(isOpen ? null : r.id)} onkeydown={(e) => rowKey(e, r)}>
            <div class="en">
              <div class="key mono" title={r.key}>{r.key}</div>
              <div class="txt">{#each pieces(r.en, r.kind) as p, i (i)}{#if p.code}<code>{p.t}</code>{:else}{p.t}{/if}{/each}</div>
            </div>
            <div class="ru">
              {#if dirty(r)}<div class="txt">{drafts[r.id]}</div><span class="draft">черновик</span>
              {:else if r.ru}<div class={['txt', !editable(r) && 'fixed']}>{r.ru}</div>
              {:else}<div class="txt muted">нет перевода</div>{/if}
              {#if problem && !isOpen}<div class="prob"><Icon name="alert" size={13} />{problem}</div>{/if}
            </div>
            <div class="meta">
              <span class={['tag', 't-' + ORIGIN[r.origin].tone]}>{ORIGIN[r.origin].label}</span>
              {#if r.ok}<span class="okm"><Icon name="check" size={12} />проверено</span>{/if}
            </div>
          </div>

          {#if isOpen}
            <div class="wide">
              {#if editable(r)}
                <div class="was">
                  <div class="lbl">Было · {ORIGIN[r.origin].label}</div>
                  <div class={['box', !r.ru && 'muted']}>{r.ru || 'нет перевода — в игре английский'}</div>
                </div>
                <span class="arrow" aria-hidden="true"><Icon name="arrow" size={16} /></span>
                <div class="now">
                  <label class="lbl" for="tr-now-{r.id}">Стало</label>
                  <textarea
                    id="tr-now-{r.id}"
                    class="input"
                    rows={Math.min(8, Math.max(3, Math.ceil(r.en.length / 70) + 1))}
                    placeholder="Перевод…"
                    value={draftOf(r)}
                    oninput={(e) => (drafts[r.id] = e.currentTarget.value)}
                    onkeydown={(e) => keydown(e, r)}
                    use:focusEnd
                  ></textarea>
                  {#if problem}<div class="prob"><Icon name="alert" size={13} />{problem} — исправь код, иначе строка останется на английском</div>{/if}
                </div>
                <div class="acts">
                  <button class="btn sm primary fx" onclick={() => saveNext(r)}><Icon name="check" size={14} />Сохранить</button>
                  <button class="btn sm ghost fx" onclick={() => cancel(r)}>Отмена</button>
                  <button class="btn sm ghost fx" disabled={running} onclick={() => onrun([r.id], true)} title="Новый вариант от VORDA AI"><Icon name="translate" size={14} />Перевести снова</button>
                  {#if r.ru}
                    <label class="ok fx" title="Проверено человеком"><input type="checkbox" checked={r.ok} onchange={(e) => review(r, e.currentTarget.checked)} />проверено</label>
                  {/if}
                  <span class="hint muted">Enter — сохранить и дальше · Shift+Enter — новая строка · Esc — отмена</span>
                </div>
              {:else}
                <p class="small muted ro">Эту строку перевёл автор {r.origin === 'pack' ? 'ресурспака' : 'мода'} — она не правится. Свой вариант не нужен: в игре уже русский.</p>
              {/if}
            </div>
          {/if}
        </div>
      {:else}
        <p class="empty muted">{loading ? 'Читаю…' : search ? 'Ничего не нашлось.' : 'Здесь пусто — для этого фильтра строк нет.'}</p>
      {/each}
      {#if page && rows.length < page.total}
        <button class="btn sm ghost fx more" disabled={loading} onclick={() => load(true)}>Ещё {num(Math.min(PAGE, page.total - rows.length))} из {num(page.total - rows.length)}</button>
      {/if}
    </div>

    <footer>
      <span class="muted small">Нажми на строку, чтобы править. Строки «в моде» перевёл автор мода — они не правятся.</span>
      <div class="btns">
        <button class="btn fx" disabled={running || !pickedIds.length} onclick={() => onrun(pickedIds, true)}>
          <Icon name="translate" size={15} />{pickedIds.length ? `Перевести выбранные (${pickedIds.length})` : 'Перевести выбранные'}
        </button>
        {#if duoRole(slug) !== 'guest'}<button class="btn primary fx" disabled={running} onclick={onapply}>Поставить в сборку</button>{/if}
      </div>
    </footer>
  </section>
</div>

<style>
  .ed {
    --sky: #7cc4ff;
    --vio: #b79cff;
    display: grid;
    grid-template-columns: 232px minmax(0, 1fr);
    gap: 12px;
    align-items: start;
  }
  .src {
    display: grid;
    gap: 2px;
    padding: 8px;
    max-height: 72vh;
    overflow: hidden auto;
    position: sticky;
    top: 0;
  }
  .back {
    justify-self: start;
    margin-bottom: 6px;
  }
  .it,
  .grp {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto;
    align-items: center;
    gap: 8px;
    min-width: 0;
    padding: 7px 10px;
    border-radius: var(--r1);
    font-size: 13px;
    color: var(--ink-2);
    text-align: left;
  }
  .grp {
    grid-template-columns: 14px minmax(0, 1fr) auto;
    margin-top: 6px;
    font-size: 11.5px;
    letter-spacing: 0.08em;
    text-transform: uppercase;
    color: var(--ink-4);
  }
  .it.sub {
    padding-left: 22px;
  }
  .it:hover,
  .grp:hover {
    background: var(--fill);
  }
  .it.on {
    background: var(--ac-soft);
    color: var(--ink);
  }
  /* длинные названия — в две строки, полное — в подсказке */
  .t {
    display: -webkit-box;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    -webkit-box-orient: vertical;
    overflow: hidden;
    overflow-wrap: anywhere;
    line-height: 1.3;
  }
  .chev {
    display: inline-grid;
    transform: rotate(-90deg);
    transition: transform var(--t-el);
  }
  .chev.open {
    transform: none;
  }
  .list {
    display: grid;
    grid-template-rows: auto 1fr auto;
    min-width: 0;
    padding: 0;
  }
  header {
    display: grid;
    gap: 10px;
    padding: 14px 16px 10px;
    border-bottom: 1px solid var(--line);
  }
  .hrow {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 16px;
    min-width: 0;
  }
  .hrow h3 {
    font-size: 15px;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .search {
    position: relative;
    flex: 0 1 340px;
    min-width: 180px;
    color: var(--ink-4);
  }
  .search :global(svg) {
    position: absolute;
    left: 10px;
    top: 50%;
    transform: translateY(-50%);
  }
  .search input {
    width: 100%;
    padding-left: 32px;
  }
  /* фильтр — сегменты; TODO: общий контрол из $lib/ui, когда его выложит studio-quests */
  .seg {
    display: flex;
    flex-wrap: wrap;
    gap: 2px;
    padding: 3px;
    border-radius: var(--r2, 10px);
    background: var(--fill);
    justify-self: start;
    max-width: 100%;
  }
  .seg button {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    padding: 5px 10px;
    border-radius: var(--r1);
    font-size: 12.5px;
    color: var(--ink-3);
    white-space: nowrap;
  }
  .seg button:hover {
    color: var(--ink);
  }
  .seg button.on {
    background: var(--bg-2);
    color: var(--ink);
    box-shadow: 0 1px 0 var(--line);
  }
  .seg .mono {
    font-size: 11.5px;
    opacity: 0.6;
  }
  .rows {
    max-height: 62vh;
    overflow: auto;
  }
  .line {
    display: grid;
    grid-template-columns: 20px minmax(0, 1fr);
    column-gap: 10px;
    padding: 0 16px 0 16px;
    border-bottom: 1px solid var(--line);
    align-items: start;
  }
  .line.bad {
    background: var(--bad-soft);
  }
  .line.open {
    background: var(--fill);
  }
  .pick {
    margin-top: 13px;
  }
  .head {
    display: grid;
    grid-template-columns: minmax(0, 1fr) minmax(0, 1fr) 104px;
    gap: 12px;
    padding: 10px 0;
    cursor: pointer;
    border-radius: var(--r1);
    min-width: 0;
  }
  .head:focus-visible {
    outline: 2px solid var(--ac);
    outline-offset: 2px;
  }
  .key {
    font-size: 11px;
    color: var(--ink-4);
    overflow-wrap: anywhere;
    margin-bottom: 3px;
  }
  .txt {
    font-size: 13px;
    line-height: 1.45;
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }
  .fixed {
    color: var(--ink-2);
  }
  .draft {
    display: inline-block;
    margin-top: 4px;
    font-size: 11px;
    color: var(--warn);
  }
  code {
    font-family: var(--f-mono);
    font-size: 12px;
    padding: 0 3px;
    border-radius: 4px;
    background: var(--fill-2);
    color: var(--warn);
  }
  .prob {
    display: flex;
    align-items: center;
    gap: 6px;
    margin-top: 5px;
    font-size: 12px;
    color: var(--bad);
  }
  .meta {
    display: grid;
    gap: 6px;
    justify-items: start;
  }
  .okm {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    font-size: 11.5px;
    color: var(--ok);
  }
  /* широкое поле: было → стало */
  .wide {
    grid-column: 2;
    display: grid;
    grid-template-columns: minmax(0, 1fr) 24px minmax(0, 1.4fr);
    gap: 10px 12px;
    align-items: start;
    padding: 2px 0 14px;
  }
  .lbl {
    display: block;
    font-size: 11px;
    letter-spacing: 0.08em;
    text-transform: uppercase;
    color: var(--ink-4);
    margin-bottom: 6px;
  }
  .box {
    padding: 8px 10px;
    border-radius: var(--r1);
    background: var(--bg-2);
    border: 1px solid var(--line);
    font-size: 13px;
    line-height: 1.45;
    white-space: pre-wrap;
    overflow-wrap: anywhere;
    min-height: 34px;
  }
  .arrow {
    display: grid;
    place-items: center;
    margin-top: 30px;
    color: var(--ink-4);
  }
  textarea {
    width: 100%;
    resize: vertical;
    font: inherit;
    font-size: 13.5px;
    line-height: 1.5;
    min-height: 72px;
  }
  .acts {
    grid-column: 1 / -1;
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px;
  }
  .hint {
    margin-left: auto;
    font-size: 11.5px;
  }
  .ro {
    grid-column: 1 / -1;
  }
  .t-sky {
    background: rgba(124, 196, 255, 0.14);
    color: var(--sky);
  }
  .t-vio {
    background: rgba(183, 156, 255, 0.16);
    color: var(--vio);
  }
  .t-ac {
    background: var(--ac-soft);
    color: var(--ac);
  }
  .t-ok {
    background: var(--ok-soft);
    color: var(--ok);
  }
  .ok {
    display: flex;
    align-items: center;
    gap: 6px;
    font-size: 12px;
    color: var(--ink-3);
    cursor: pointer;
  }
  .empty {
    padding: 28px 16px;
    text-align: center;
  }
  .more {
    margin: 10px auto;
    display: flex;
  }
  footer {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 8px 12px;
    padding: 12px 16px;
    border-top: 1px solid var(--line);
  }
  .btns {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
  }
  .small {
    font-size: 12px;
  }
  .warnc {
    color: var(--warn);
  }
  @media (prefers-reduced-motion: reduce) {
    .chev {
      transition: none;
    }
  }
  /* на ноутбуке (1366) «было» над «стало» — поле во всю ширину списка */
  @media (max-width: 1500px) {
    .wide {
      grid-template-columns: minmax(0, 1fr);
    }
    .arrow {
      display: none;
    }
    .hint {
      margin-left: 0;
    }
  }
  @media (max-width: 1000px) {
    .ed {
      grid-template-columns: 1fr;
    }
    .src {
      position: static;
      max-height: 220px;
    }
    .head {
      grid-template-columns: minmax(0, 1fr);
    }
  }
</style>
