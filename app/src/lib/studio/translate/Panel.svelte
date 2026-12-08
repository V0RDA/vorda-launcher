<script lang="ts">
  // Студия → «Перевод» (07.12, концепт docs/concepts-07-12/studio-translate.html, варианты A + B): сводка по сборке —
  // сколько строк на русском и откуда, цена и лимит VORDA AI, «Поставить в сборку» со снимком и откатом; по кнопке —
  // редактор строк. Ядро: src-tauri/src/studio_translate.rs; сайт: lib/studio-translate.mjs.
  import { onDestroy, onMount } from 'svelte';
  import Icon from '$lib/icons/Icon.svelte';
  import { toasts } from '$lib/state/toasts.svelte';
  import type { StudioPanelProps } from '../modules';
  import { duoRole, duoSaved, onDuoChanged } from '$lib/studio/duo/hook';
  import { api } from './api';
  import Editor from './Editor.svelte';
  import { groupSources, lines, minutesText, num, percent, quotaPlan, runText, segments, stopText, stoppedByUser } from './logic';
  import type { Quota, Report, RunStatus } from './types';

  let { slug, pack }: StudioPanelProps = $props();

  let report = $state.raw<Report | null>(null);
  let quota = $state.raw<Quota | null>(null);
  let status = $state.raw<RunStatus | null>(null);
  let error = $state<string | null>(null);
  let view = $state<'summary' | 'editor'>('summary');
  let source = $state<string | null>(null);
  let busy = $state<'' | 'apply' | 'undo' | 'run'>('');
  let showAll = $state(false);
  // свёрнутые группы источников (моды / квесты / книги)
  let folded = $state<Record<string, boolean>>({});
  const FIRST = 7;
  // Студия вдвоём: гость правит строки и может перевести своим лимитом, а ставит в сборку и откатывает — хозяин
  let guest = $state(false);
  let poll: ReturnType<typeof setInterval> | null = null;

  const running = $derived(!!status?.running);
  const plan = $derived(report ? quotaPlan(report.estimate.unique, quota) : null);
  const groups = $derived(report ? groupSources(report.sources) : []);
  const restOf = (list: typeof groups[number]['sources']) => list.slice(FIRST).reduce((a, s) => ({ n: a.n + 1, total: a.total + s.counts.total, none: a.none + s.counts.none }), { n: 0, total: 0, none: 0 });
  const fullName = (s: { title: string; version: string | null; note: string | null }) => [s.title, s.version, s.note].filter(Boolean).join(' · ');
  const newOnes = $derived(report ? report.counts.cache + report.counts.ai + report.counts.manual + report.counts.game : 0);

  async function load() {
    error = null;
    guest = duoRole(slug) === 'guest';
    try {
      report = await api.scan(slug);
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    }
  }

  async function tick() {
    status = await api.status(slug).catch(() => status);
    if (!status?.running && poll) {
      clearInterval(poll);
      poll = null;
      await load();
      // итог прогона — другу (пакетами, studio_duo)
      if (status && (status.ai || status.cache)) duoSaved(slug, 'translate');
      quota = await api.quota().catch(() => quota);
      // своя остановка — зелёная плашка; лимит, вход, ошибка сайта — красная, понятным текстом
      if (status?.stopped) (stoppedByUser(status.stopped) ? toasts.ok : toasts.error)('Перевод остановлен', stopText(status.stopped));
    }
  }

  function watch() {
    poll ??= setInterval(() => void tick(), 700);
  }

  async function run(ai: boolean, ids?: string[], fresh = false) {
    busy = 'run';
    try {
      await api.run(slug, { ai, ids, fresh });
      status = await api.status(slug);
      watch();
    } catch (e) {
      toasts.error('Не удалось начать перевод', e instanceof Error ? e.message : String(e));
    } finally {
      busy = '';
    }
  }

  async function apply() {
    busy = 'apply';
    try {
      const r = await api.apply(slug);
      toasts.ok(`Перевод в сборке: ${lines(r.lines)}`, 'Ресурспак vorda_studio_ru включён. Снимок — в «Машине времени».');
      await load();
    } catch (e) {
      toasts.error('Не удалось поставить перевод', e instanceof Error ? e.message : String(e));
    } finally {
      busy = '';
    }
  }

  async function undo() {
    busy = 'undo';
    try {
      await api.undo(slug);
      toasts.ok('Вернули как было', 'Ресурспак перевода убран, квесты и язык — как до перевода. Твои правки сохранены.');
      await load();
    } catch (e) {
      toasts.error('Не удалось откатить', e instanceof Error ? e.message : String(e));
    } finally {
      busy = '';
    }
  }

  function openEditor(id: string | null) {
    source = id;
    view = 'editor';
  }

  onMount(() => {
    // правку друга уже записали в work.json — перечитать
    const off = onDuoChanged(slug, 'translate', () => void load());
    void load();
    void api.quota().then((q) => (quota = q));
    void api.status(slug).then((s) => {
      status = s;
      if (s.running) watch();
    });
    return off;
  });
  onDestroy(() => poll && clearInterval(poll));
</script>

{#if view === 'editor' && report}
  <Editor {slug} {report} {source} {running} onback={() => ((view = 'summary'), void load())} onrun={(ids, fresh) => run(true, ids, fresh)} onapply={apply} />
{:else}
  <div class="tr">
    {#if error}
      <div class="panel err"><Icon name="alert" size={18} /><span>{error}</span><button class="btn sm fx" onclick={load}>Повторить</button></div>
    {:else if !report}
      <div class="panel load"><span class="spin"></span>Читаю моды, квесты и книги сборки…</div>
    {:else}
      <div class="grid">
        <section class="panel main" aria-labelledby="tr-h">
          <div class="top">
            <div class="ring" style="--a:{segments(report.counts)[0].pct}%;--b:{segments(report.counts)[0].pct + segments(report.counts)[1].pct}%;--c:{100 - (report.counts.none / (report.counts.total || 1)) * 100}%">
              <span class="disp">{percent(report.counts)}%</span>
            </div>
            <div class="sum">
              <h3 id="tr-h"><span class="big disp">{num(report.counts.total - report.counts.none)}</span> <span class="muted">из {lines(report.counts.total)} на русском</span></h3>
              <div class="legend">
                {#each segments(report.counts) as s (s.cls)}<span><i class={s.cls}></i>{s.label} {num(s.n)}</span>{/each}
                <span><i class="b-none"></i>на английском {num(report.counts.none)}</span>
              </div>
              <p class="muted small">
                {pack.loader} · {report.minecraft} · словарь игры: {num(report.gameTerms)} названий{#if report.quests !== 'none'}{' · '}квесты FTB ({report.quests === 'lang' ? 'файл языка' : 'строки в главах'}){/if}{#if report.books}{' · '}книги Patchouli: {report.books} стр.{/if}
              </p>
              {#if report.scriptLines || report.dataBooks}
                <p class="muted small">
                  Не переводится автоматически:{#if report.scriptLines}{' '}{lines(report.scriptLines)} в скриптах KubeJS (текст в коде){/if}{#if report.scriptLines && report.dataBooks}{', '}{/if}{#if report.dataBooks}{' '}{report.dataBooks} кн. Patchouli в data/ — ресурспаком их не перекрыть{/if}.
                </p>
              {/if}
            </div>
          </div>
          <table>
            <colgroup><col /><col class="c-bar" /><col class="c-n" /><col class="c-n" /><col class="c-tag" /></colgroup>
            <thead><tr><th>Источник</th><th>На русском</th><th class="n">Строк</th><th class="n">Осталось</th><th></th></tr></thead>
            {#each groups as g (g.kind)}
              {@const open = !folded[g.kind]}
              {@const more = restOf(g.sources)}
              <tbody>
                <tr class="grp">
                  <td colspan="5">
                    <button class="grp-b fx" aria-expanded={open} onclick={() => (folded[g.kind] = open)}>
                      <span class={['chev', open && 'open']} aria-hidden="true"><Icon name="down" size={14} /></span>
                      <b>{g.label}</b><span class="muted">{g.sources.length}</span>
                      <span class="grp-n mono muted">{lines(g.total)}{#if g.none}{' · '}осталось {num(g.none)}{/if}</span>
                    </button>
                  </td>
                </tr>
                {#if open}
                  {#each showAll ? g.sources : g.sources.slice(0, FIRST) as s (s.id)}
                    <tr class="fx src" tabindex="0" onclick={() => openEditor(s.id)} onkeydown={(e) => e.key === 'Enter' && openEditor(s.id)} title={`${fullName(s)} — открыть строки в редакторе`}>
                      <td class="name"><b>{s.title}</b>{#if s.version}<span class="muted ver">{s.version}</span>{/if}{#if s.note}<div class="note">{s.note}</div>{/if}</td>
                      <td><div class="bar2">{#each segments(s.counts) as seg (seg.cls)}<i class={seg.cls} style="width:{seg.pct}%"></i>{/each}</div></td>
                      <td class="n mono">{num(s.counts.total)}</td>
                      <td class="n mono">{s.counts.none ? num(s.counts.none) : '—'}</td>
                      <td>
                        {#if s.counts.none === 0}<span class="tag ok">готово</span>
                        {:else if s.kind === 'quest'}<span class="tag">автор</span>
                        {:else if s.counts.none < s.counts.total}<span class="tag warn">частично</span>
                        {:else}<span class="tag">английский</span>{/if}
                      </td>
                    </tr>
                  {/each}
                  {#if more.n && !showAll}
                    <tr class="fx more" tabindex="0" onclick={() => (showAll = true)} onkeydown={(e) => e.key === 'Enter' && (showAll = true)}>
                      <td class="muted">Показать ещё {more.n}</td><td></td><td class="n mono muted">{num(more.total)}</td><td class="n mono muted">{num(more.none)}</td><td></td>
                    </tr>
                  {/if}
                {/if}
              </tbody>
            {/each}
          </table>
        </section>

        <div class="side">
          <section class="panel ai" aria-labelledby="tr-ai">
            <h3 id="tr-ai">Перевести с VORDA AI</h3>
            {#if running && status}
              <div class="prog">
                <div class="bar2 tall"><i class="b-cache" style="width:{status.total ? (status.cache / status.total) * 100 : 0}%"></i><i class="b-ai" style="width:{status.total ? ((status.ai + status.failed) / status.total) * 100 : 0}%"></i></div>
                <p class="small">{runText(status)}</p>
                <button class="btn sm ghost fx" onclick={() => api.cancel(slug)}><Icon name="stop" size={14} />Остановить</button>
              </div>
            {:else}
              <div class="kv"><span>Строк на английском</span><b class="mono">{num(report.estimate.lines)}</b></div>
              <div class="kv"><span>Разных текстов</span><b class="mono">{num(report.estimate.unique)}</b></div>
              <div class="kv"><span>Лимит на сегодня</span><b class="mono">{quota?.daily ? `${num(quota.remaining)} из ${num(quota.daily)}` : '—'}</b></div>
              <div class="kv"><span>Цена</span><b class="okc">{quota?.price.text ?? 'Бесплатно'}</b></div>
              <div class="kv"><span>Время</span><b>{minutesText(report.estimate.minutes)}</b></div>
              {#if status?.phase === 'done' && (status.stopped || status.error || status.total)}<p class="small note2">{runText(status)}</p>{/if}
              {#if plan?.later}<p class="small muted">{plan.text}</p>{/if}
              {#if quota && !quota.signedIn}<p class="small warnc">Войди в аккаунт VORDA — перевод идёт через сайт.</p>{/if}
              <button class="btn primary fx wide" disabled={busy !== '' || !report.estimate.lines || (quota !== null && !quota.signedIn)} onclick={() => run(true)}>
                <Icon name="translate" size={16} />{report.estimate.lines ? `Перевести ${lines(report.estimate.lines)}` : 'Всё уже на русском'}
              </button>
              <button class="btn sm ghost fx wide" disabled={busy !== '' || !report.estimate.lines} onclick={() => run(false)} title="Взять только то, что VORDA уже перевела для других игроков, — лимит не тратится">Только готовое у VORDA</button>
              <p class="small muted">Словарь: официальные названия из русской версии игры и глоссарий VORDA. Коды §, %s, {'{0}'}, переносы проверяются в каждой строке.</p>
            {/if}
          </section>

          <section class="panel inpack" aria-labelledby="tr-pack">
            <div class="row"><h3 id="tr-pack">В сборке</h3>{#if report.applied}<span class="tag ok">включено</span>{:else}<span class="tag">не стоит</span>{/if}</div>
            {#if report.applied}
              <div class="kv"><span>Строк</span><b class="mono">{num(report.applied.lines)}</b></div>
              <div class="kv"><span>Что поменяли</span><b class="mono files" title={report.applied.changed.join('\n')}>{report.applied.changed.join(', ')}</b></div>
              <div class="kv"><span>Поставлено</span><b>{new Date(report.applied.at).toLocaleString('ru-RU', { day: 'numeric', month: 'short', hour: '2-digit', minute: '2-digit' })}</b></div>
            {:else}
              <p class="small muted">Файлы модов не меняются: перевод — отдельный ресурспак <b class="mono">vorda_studio_ru</b>{#if report.quests !== 'none'} и файл квестов{/if}. Перед этим — снимок «Машины времени».</p>
            {/if}
            <div class="btns">
              {#if !guest}<button class="btn primary fx" disabled={busy !== '' || running || !newOnes} onclick={apply}>{busy === 'apply' ? 'Ставлю…' : report.applied ? 'Обновить в сборке' : 'Поставить в сборку'}</button>{/if}
              <button class="btn fx" onclick={() => openEditor(null)}><Icon name="list" size={16} />Редактор</button>
              {#if report.applied && !guest}<button class="btn ghost fx" disabled={busy !== ''} onclick={undo}><Icon name="undo" size={16} />{busy === 'undo' ? 'Откатываю…' : 'Вернуть как было'}</button>{/if}
            </div>
            {#if guest}<p class="small muted">Поставить перевод в сборку и откатить может хозяин сборки — твои правки уходят ему сразу.</p>{/if}
          </section>
          <p class="small muted lic">Перевод — для игры в этой сборке. Тексты модов принадлежат их авторам: выпуск сборки не включает этот пак без их разрешения.</p>
        </div>
      </div>
    {/if}
  </div>
{/if}

<style>
  .tr {
    --sky: #7cc4ff;
    --vio: #b79cff;
    display: grid;
    gap: 12px;
  }
  .grid {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 320px;
    gap: 12px;
    align-items: start;
  }
  .main {
    padding: 6px 6px 8px;
    min-width: 0;
  }
  .top {
    display: flex;
    gap: 20px;
    align-items: center;
    padding: 14px 12px 12px;
  }
  .ring {
    --size: 108px;
    flex: none;
    width: var(--size);
    height: var(--size);
    border-radius: 50%;
    display: grid;
    place-items: center;
    background: conic-gradient(var(--ok) 0 var(--a), var(--sky) var(--a) var(--b), var(--vio) var(--b) var(--c), var(--fill-2) var(--c) 100%);
  }
  .ring span {
    width: calc(var(--size) - 22px);
    height: calc(var(--size) - 22px);
    border-radius: 50%;
    background: var(--bg-2);
    display: grid;
    place-items: center;
    font-size: 22px;
  }
  .sum {
    display: grid;
    gap: 8px;
    min-width: 0;
  }
  .sum h3 {
    font-size: 14px;
    font-weight: 600;
  }
  .big {
    font-size: 26px;
  }
  .legend {
    display: flex;
    flex-wrap: wrap;
    gap: 4px 14px;
    font-size: 12px;
    color: var(--ink-3);
  }
  .legend i {
    display: inline-block;
    width: 9px;
    height: 9px;
    border-radius: 3px;
    margin-right: 6px;
    vertical-align: -1px;
  }
  .b-mod {
    background: var(--ok);
  }
  .b-cache {
    background: var(--sky);
  }
  .b-ai {
    background: var(--vio);
  }
  .b-man {
    background: var(--ac);
  }
  .b-none {
    background: var(--fill-3);
  }
  .small {
    font-size: 12.5px;
    line-height: 1.45;
  }
  table {
    width: 100%;
    border-collapse: collapse;
    table-layout: fixed;
  }
  .c-bar {
    width: 26%;
  }
  .c-n {
    width: 78px;
  }
  .c-tag {
    width: 104px;
  }
  .name b {
    overflow-wrap: anywhere;
  }
  .grp td {
    padding: 0;
    border-top: 1px solid var(--line);
  }
  .grp-b {
    display: flex;
    align-items: center;
    gap: 8px;
    width: 100%;
    padding: 10px 10px 8px;
    font-size: 12.5px;
    text-align: left;
    color: var(--ink-2);
  }
  .grp-b:hover {
    background: var(--fill);
  }
  .grp-n {
    margin-left: auto;
    font-size: 12px;
  }
  .chev {
    display: inline-grid;
    transform: rotate(-90deg);
    transition: transform var(--t-el);
  }
  .chev.open {
    transform: none;
  }
  th {
    text-align: left;
    font-size: 11px;
    letter-spacing: 0.1em;
    text-transform: uppercase;
    color: var(--ink-4);
    padding: 6px 10px;
  }
  td {
    padding: 8px 10px;
    border-top: 1px solid var(--line);
    font-size: 13px;
    vertical-align: middle;
  }
  tbody tr.src,
  tbody tr.more {
    cursor: pointer;
    transition: background-color var(--t-el);
  }
  tbody tr.src:hover,
  tbody tr.more:hover {
    background: var(--fill);
  }
  .n {
    text-align: right;
  }
  .ver {
    margin-left: 6px;
  }
  .note {
    font-size: 11.5px;
    color: var(--ink-3);
    margin-top: 2px;
  }
  .bar2 {
    display: flex;
    width: 100%;
    max-width: 160px;
    height: 6px;
    border-radius: 99px;
    overflow: hidden;
    background: var(--fill-2);
  }
  .bar2 i {
    display: block;
    height: 100%;
    transition: width 0.4s var(--ease);
  }
  .bar2.tall {
    width: 100%;
    height: 10px;
  }
  .side {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 12px;
    min-width: 0;
  }
  .ai,
  .inpack {
    display: grid;
    gap: 8px;
    padding: 14px 16px 16px;
  }
  .ai {
    background: radial-gradient(120% 80% at 100% 0, rgba(183, 156, 255, 0.14), transparent 60%), var(--bg-2);
  }
  .ai h3,
  .inpack h3 {
    font-size: 15px;
    margin-bottom: 4px;
  }
  .kv {
    display: flex;
    justify-content: space-between;
    gap: 12px;
    font-size: 13px;
    color: var(--ink-3);
  }
  .kv b {
    color: var(--ink);
    text-align: right;
  }
  .files {
    font-size: 11.5px;
    overflow-wrap: anywhere;
  }
  .okc {
    color: var(--ok) !important;
  }
  .warnc {
    color: var(--warn);
  }
  .note2 {
    color: var(--ink-2);
  }
  .wide {
    width: 100%;
    white-space: normal;
    text-align: center;
  }
  .row {
    display: flex;
    align-items: center;
    justify-content: space-between;
  }
  .btns {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    margin-top: 4px;
  }
  .prog {
    display: grid;
    gap: 10px;
  }
  .lic {
    padding: 0 4px;
  }
  .err,
  .load {
    display: flex;
    gap: 10px;
    align-items: center;
    padding: 16px;
  }
  .spin {
    width: 16px;
    height: 16px;
    border-radius: 50%;
    border: 2px solid var(--fill-3);
    border-top-color: var(--ac);
    animation: spin 0.9s linear infinite;
  }
  @keyframes spin {
    to {
      transform: rotate(360deg);
    }
  }
  @media (prefers-reduced-motion: reduce) {
    .spin {
      animation-duration: 2.4s;
    }
    .bar2 i {
      transition: none;
    }
  }
  @media (max-width: 1100px) {
    .grid {
      grid-template-columns: 1fr;
    }
  }
</style>
