<script lang="ts">
  // Студия → «Перевод» → редактор строк (концепт B): источники слева, поиск, фильтр «не переведено / VORDA AI / вручную /
  // не проверено / ошибки кодов», правка с живой проверкой кодов, отметка «проверено», «Перевести снова».
  import Icon from '$lib/icons/Icon.svelte';
  import { toasts } from '$lib/state/toasts.svelte';
  import { duoRole, duoSaved, onDuoChanged } from '$lib/studio/duo/hook';
  import { api } from './api';
  import { codesProblem, FILTERS, num, ORIGIN, pieces } from './logic';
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
  let loading = $state(false);
  let seq = 0;

  $effect.pre(() => {
    current = source;
  });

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
      if (!more) picked = {};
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
  const liveProblem = (r: Row) => {
    const d = drafts[r.id];
    if (d === undefined) return r.problem;
    return d.trim() ? codesProblem(r.en, d, r.kind) : null;
  };

  async function save(r: Row) {
    const d = drafts[r.id];
    if (d === undefined || d === (r.ru ?? '')) {
      delete drafts[r.id];
      return;
    }
    try {
      await api.edit(slug, [{ id: r.id, ru: d.trim() ? d : '' }]);
      const fresh = await api.rows(slug, { source: current, filter: 'all', search: r.key, offset: 0, limit: 5 });
      const got = fresh.rows.find((x) => x.id === r.id);
      rows = rows.map((x) => (x.id === r.id ? (got ?? { ...x, ru: d, origin: 'manual', problem: codesProblem(x.en, d, x.kind) }) : x));
      delete drafts[r.id];
      duoSaved(slug, 'translate');
    } catch (e) {
      toasts.error('Правка не сохранилась', e instanceof Error ? e.message : String(e));
    }
  }

  async function review(r: Row, ok: boolean) {
    rows = rows.map((x) => (x.id === r.id ? { ...x, ok } : x));
    await api
      .edit(slug, [{ id: r.id, ru: null, ok }])
      .then(() => duoSaved(slug, 'translate'))
      .catch(() => (rows = rows.map((x) => (x.id === r.id ? { ...x, ok: !ok } : x))));
  }

  function keydown(e: KeyboardEvent, r: Row) {
    if (e.key === 'Enter' && !e.shiftKey) {
      e.preventDefault();
      (e.currentTarget as HTMLTextAreaElement).blur();
    } else if (e.key === 'Escape') {
      delete drafts[r.id];
      (e.currentTarget as HTMLTextAreaElement).blur();
    }
  }

  const editable = (r: Row) => r.origin !== 'mod' && r.origin !== 'pack';
</script>

<div class="ed">
  <aside class="panel src">
    <button class="btn sm ghost fx back" onclick={onback}><Icon name="back" size={14} />Сводка</button>
    <button class={['it fx', !current && 'on']} onclick={() => (current = null)}>
      <span>Все источники</span><span class="mono muted">{num(report.counts.total)}</span>
    </button>
    {#each report.sources as s (s.id)}
      <button class={['it fx', current === s.id && 'on']} onclick={() => (current = s.id)} title={s.note ?? s.title}>
        <span class="t">{s.title}</span>
        <span class={['mono', s.counts.none ? 'warnc' : 'muted']}>{s.counts.none ? num(s.counts.none) : '✓'}</span>
      </button>
    {/each}
  </aside>

  <section class="panel list" aria-label="Строки перевода">
    <header>
      <div class="hrow">
        <h3>{title}</h3>
        <label class="search">
          <Icon name="search" size={15} />
          <input class="input" type="search" placeholder="Ключ, английский или русский текст" bind:value={search} />
        </label>
      </div>
      <div class="chips" role="group" aria-label="Фильтр">
        {#each FILTERS as f (f.id)}
          <button class={['chip fx', filter === f.id && 'on']} onclick={() => (filter = f.id)}>
            {f.label}{#if page} <span class="mono">{num(page.filters[f.id] ?? 0)}</span>{/if}
          </button>
        {/each}
      </div>
    </header>

    <div class="rows" aria-busy={loading}>
      {#each rows as r (r.id)}
        {@const problem = liveProblem(r)}
        <div class={['line', problem && 'bad']}>
          <input type="checkbox" class="pick" aria-label="Выбрать строку" bind:checked={picked[r.id]} />
          <div class="en">
            <div class="key mono">{r.key}</div>
            <div class="txt">{#each pieces(r.en, r.kind) as p, i (i)}{#if p.code}<code>{p.t}</code>{:else}{p.t}{/if}{/each}</div>
          </div>
          <div class="ru">
            {#if editable(r)}
              <textarea
                class="input"
                rows={Math.min(5, Math.max(1, Math.ceil(r.en.length / 52)))}
                placeholder="Перевод…"
                value={draftOf(r)}
                oninput={(e) => (drafts[r.id] = e.currentTarget.value)}
                onblur={() => save(r)}
                onkeydown={(e) => keydown(e, r)}
              ></textarea>
            {:else}
              <div class="txt fixed">{r.ru}</div>
            {/if}
            {#if problem}
              <div class="prob"><Icon name="alert" size={13} />{problem}{#if r.origin === 'ai'} <button class="link fx" disabled={running} onclick={() => onrun([r.id], true)}>Перевести снова</button>{/if}</div>
            {/if}
          </div>
          <div class="meta">
            <span class={['tag', 't-' + ORIGIN[r.origin].tone]}>{ORIGIN[r.origin].label}</span>
            {#if r.ru && editable(r)}
              <label class="ok fx" title="Проверено человеком"><input type="checkbox" checked={r.ok} onchange={(e) => review(r, e.currentTarget.checked)} />проверено</label>
            {/if}
          </div>
        </div>
      {:else}
        <p class="empty muted">{loading ? 'Читаю…' : search ? 'Ничего не нашлось.' : 'Здесь пусто — для этого фильтра строк нет.'}</p>
      {/each}
      {#if page && rows.length < page.total}
        <button class="btn sm ghost fx more" disabled={loading} onclick={() => load(true)}>Ещё {num(Math.min(PAGE, page.total - rows.length))} из {num(page.total - rows.length)}</button>
      {/if}
    </div>

    <footer>
      <span class="muted small">Enter — сохранить, Esc — отменить. Строки «в моде» не правятся — их перевёл автор мода.</span>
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
    grid-template-columns: 240px minmax(0, 1fr);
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
  .it {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto;
    gap: 8px;
    min-width: 0;
    padding: 7px 10px;
    border-radius: var(--r1);
    font-size: 13px;
    color: var(--ink-2);
    text-align: left;
  }
  .it:hover {
    background: var(--fill);
  }
  .it.on {
    background: var(--ac-soft);
    color: var(--ink);
  }
  .it > span:first-child {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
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
  }
  .hrow h3 {
    font-size: 15px;
  }
  .search {
    position: relative;
    flex: 0 1 340px;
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
  .chips {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
  .chips .mono {
    opacity: 0.6;
    margin-left: 4px;
  }
  .rows {
    max-height: 62vh;
    overflow: auto;
  }
  .line {
    display: grid;
    grid-template-columns: 20px minmax(0, 1fr) minmax(0, 1.1fr) 118px;
    gap: 12px;
    padding: 10px 16px;
    border-bottom: 1px solid var(--line);
    align-items: start;
  }
  .line.bad {
    background: var(--bad-soft);
  }
  .pick {
    margin-top: 3px;
  }
  .key {
    font-size: 11px;
    color: var(--ink-4);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    margin-bottom: 3px;
  }
  .txt {
    font-size: 13px;
    line-height: 1.45;
    white-space: pre-wrap;
    word-break: break-word;
  }
  .fixed {
    color: var(--ink-2);
    padding: 6px 0;
  }
  code {
    font-family: var(--f-mono);
    font-size: 12px;
    padding: 0 3px;
    border-radius: 4px;
    background: var(--fill-2);
    color: var(--warn);
  }
  textarea {
    width: 100%;
    resize: vertical;
    font: inherit;
    font-size: 13px;
    line-height: 1.45;
    min-height: 34px;
  }
  .prob {
    display: flex;
    align-items: center;
    gap: 6px;
    margin-top: 5px;
    font-size: 12px;
    color: var(--bad);
  }
  .link {
    color: var(--ac);
    text-decoration: underline;
    text-underline-offset: 2px;
  }
  .meta {
    display: grid;
    gap: 6px;
    justify-items: start;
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
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    padding: 12px 16px;
    border-top: 1px solid var(--line);
  }
  .btns {
    display: flex;
    gap: 8px;
    flex: none;
  }
  .small {
    font-size: 12px;
  }
  .warnc {
    color: var(--warn);
  }
  @media (max-width: 1000px) {
    .ed {
      grid-template-columns: 1fr;
    }
    .src {
      position: static;
      max-height: 200px;
    }
    .line {
      grid-template-columns: 20px 1fr;
    }
    .ru,
    .meta {
      grid-column: 2;
    }
  }
</style>
