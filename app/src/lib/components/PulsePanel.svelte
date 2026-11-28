<script lang="ts">
  // Вкладка «Пульс» на странице сборки (docs/features/pulse.md): совет по последней игре и график последних сессий.
  // Один ряд — средний FPS сессии (медь); сессии с лагами — предупреждение (цвет + значок + подпись).
  import { onMount } from 'svelte';
  import Icon from '../icons/Icon.svelte';
  import PulseActions from './PulseActions.svelte';
  import { call, type PulseSession, type PulseStatus } from '../bridge';
  import { ui } from '../state/ui.svelte';

  let { slug }: { slug: string } = $props();

  let status = $state.raw<PulseStatus | null>(null);
  let error = $state<string | null>(null);
  let hover = $state<number | null>(null);
  let table = $state(false);

  async function load() {
    try {
      status = await call('pulse_status', { slug });
      error = null;
    } catch (e) {
      error = (e as Error).message;
    }
  }
  onMount(() => void load());

  const advice = $derived(status?.advice ?? null);
  const c = $derived(advice?.culprit ?? null);
  const sessions = $derived((status?.history ?? []).slice(-12));
  const maxFps = $derived(Math.max(30, ...sessions.map((s) => Math.max(s.avgFps, s.normalFps))) * 1.1);
  const normal = $derived(sessions.at(-1)?.normalFps ?? 0);

  const fmtDate = (iso: string) => new Date(iso).toLocaleDateString('ru-RU', { day: 'numeric', month: 'short' });
  const lag = (s: PulseSession) => Math.round(s.fpsLagSeconds + s.tpsLagSeconds);
  const topText = (s: PulseSession) => (s.top ? `${s.top.id} — ${Math.round(Math.max(s.top.frame, s.top.tick) * 100)} %` : '—');
  const applied: Record<string, string> = { disable: 'мод выключен', replace: 'мод заменён', boost: 'включён бустер', memory: 'больше памяти' };
</script>

<div class="pp">
  {#if error}
    <p class="muted">{error}</p>
  {:else if !status}
    <p class="muted">Загружаю…</p>
  {:else if !status.report && !sessions.length}
    <div class="empty panel">
      <span class="eic"><Icon name="gauge" size={26} /></span>
      <h3 class="disp">Пульс появится после игры</h3>
      <p>Нужен VORDA Nexus в сборке.</p>
    </div>
  {:else}
    {#if advice?.laggy}
      <section class="adv panel" aria-labelledby="pp-t">
        <div class="ah">
          <span class="ic warn"><Icon name="alert" size={18} /></span>
          <div>
            <h3 id="pp-t" class="disp">{c ? (c.role === 'engine' ? `Тяжелее всего шёл рендер (${c.name})` : `Игру тормозил ${c.name}`) : 'Игра тормозила'}</h3>
            {#if c}<span class="sub mono">{c.percent} % времени {c.where === 'frame' ? 'кадра' : 'тика мира'} · {c.kindLabel}</span>{/if}
          </div>
        </div>
        <p>{advice.explain}</p>
        {#if advice.actions.length}<PulseActions {slug} {advice} canUndo={status.canUndo} copper={false} onchange={load} />{/if}
        <button class="lnk fx tight" onclick={() => ui.ai(advice.aiPrompt)}><Icon name="ai" size={14} />Объяснить с VORDA AI</button>
      </section>
    {:else if advice}
      <section class="adv panel ok">
        <div class="ah">
          <span class="ic okc"><Icon name="check" size={18} /></span>
          <div><h3 class="disp">Последняя игра шла ровно</h3><span class="sub mono">{advice.avgFps} FPS в среднем</span></div>
        </div>
        {#if status.canUndo}<PulseActions {slug} advice={{ ...advice, actions: [] }} canUndo onchange={load} />{/if}
      </section>
    {/if}

    {#if sessions.length}
      <section class="chart panel" aria-labelledby="pp-c">
        <div class="ch">
          <h3 id="pp-c" class="lbl">Последние сессии · средний FPS</h3>
          <div class="legend" aria-hidden="true">
            <span><i class="sw"></i>ровно</span>
            <span><i class="sw lag"></i><Icon name="alert" size={12} />были лаги</span>
            {#if normal}<span><i class="sw dash"></i>обычно {normal}</span>{/if}
          </div>
        </div>
        <div class="plot" role="group" aria-label="Средний FPS по сессиям" onmouseleave={() => (hover = null)}>
          <div class="area" aria-hidden="true">{#if normal}<div class="norm" style:bottom="{(normal / maxFps) * 100}%"></div>{/if}</div>
          {#each sessions as s, i (s.at + i)}
            <button
              type="button"
              class="col"
              aria-label="{fmtDate(s.at)}: {s.avgFps} FPS{s.laggy ? `, лаги ${lag(s)} с, главный мод ${topText(s)}` : ', ровно'}"
              onmouseenter={() => (hover = i)}
              onfocus={() => (hover = i)}
              onblur={() => (hover = null)}
            >
              {#if s.laggy}<span class="flag"><Icon name="alert" size={12} /></span>{/if}
              <span class="bar" class:lag={s.laggy} class:hot={hover === i} style:height="{Math.max(2, (s.avgFps / maxFps) * 100)}%"></span>
              <span class="x">{fmtDate(s.at)}</span>
              {#if hover === i}
                <span class="tip" role="tooltip">
                  <b>{fmtDate(s.at)} · {Math.round(s.minutes)} мин</b>
                  <span>{s.avgFps} FPS в среднем, минимум {s.minFps}</span>
                  <span>{s.laggy ? `Лаги ${lag(s)} с` : 'Без лагов'}</span>
                  {#if s.laggy && s.top}<span>Больше всего: {topText(s)}</span>{/if}
                  {#if s.applied}<span class="ap">После неё: {applied[s.applied]}</span>{/if}
                </span>
              {/if}
            </button>
          {/each}
        </div>
        <button class="lnk fx tight" aria-expanded={table} onclick={() => (table = !table)}><Icon name="list" size={14} />{table ? 'Скрыть таблицу' : 'Таблицей'}</button>
        {#if table}
          <table>
            <thead><tr><th>Когда</th><th>Минут</th><th>FPS</th><th>Лаги, с</th><th>Главный мод</th></tr></thead>
            <tbody>
              {#each [...sessions].reverse() as s, i (s.at + i)}
                <tr><td>{fmtDate(s.at)}</td><td class="mono">{Math.round(s.minutes)}</td><td class="mono">{s.avgFps}</td><td class="mono">{lag(s)}</td><td>{s.laggy ? topText(s) : '—'}</td></tr>
              {/each}
            </tbody>
          </table>
        {/if}
      </section>
    {/if}
    <p class="note"><Icon name="shield" size={14} />VORDA Nexus снимает профиль только во время лагов{status.report ? ` (заняло ${status.report.overheadPct.toFixed(2).replace('.', ',')} % времени игры)` : ''}. Отчёт лежит в папке сборки и никуда не отправляется.</p>
  {/if}
</div>

<style>
  .pp {
    display: grid;
    gap: 14px;
  }
  .panel {
    padding: 16px;
  }
  .empty {
    display: grid;
    justify-items: start;
    gap: 8px;
  }
  .eic {
    display: grid;
    place-items: center;
    width: 48px;
    height: 48px;
    border-radius: 14px;
    background: var(--ac-soft);
    color: var(--ac);
  }
  .empty p,
  .adv p {
    margin: 0;
    font-size: 14px;
    line-height: 1.5;
    color: var(--ink-2);
    max-width: 70ch;
  }
  .adv {
    display: grid;
    gap: 10px;
    border-color: rgba(255, 211, 107, 0.28);
  }
  .adv.ok {
    border-color: rgba(107, 224, 196, 0.22);
  }
  .ah {
    display: flex;
    gap: 12px;
    align-items: center;
  }
  .ic {
    display: grid;
    place-items: center;
    width: 34px;
    height: 34px;
    border-radius: var(--r1);
    flex: none;
  }
  .ic.warn {
    background: var(--warn-soft);
    color: var(--warn);
  }
  .ic.okc {
    background: rgba(107, 224, 196, 0.12);
    color: var(--ok);
  }
  h3 {
    font-size: 18px;
    font-weight: 700;
  }
  .sub {
    font-size: 13px;
    color: var(--ink-3);
  }
  .lnk {
    justify-self: start;
    display: inline-flex;
    gap: 6px;
    align-items: center;
    padding: 4px 6px;
    border-radius: 6px;
    font-size: 13px;
    font-weight: 700;
    color: var(--ac);
  }
  .chart {
    display: grid;
    gap: 12px;
  }
  .ch {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 12px;
    flex-wrap: wrap;
  }
  .legend {
    display: flex;
    gap: 14px;
    font-size: 12.5px;
    color: var(--ink-3);
  }
  .legend span {
    display: inline-flex;
    gap: 6px;
    align-items: center;
  }
  .sw {
    width: 10px;
    height: 10px;
    border-radius: 3px;
    background: var(--ac);
  }
  .sw.lag {
    background: var(--warn);
  }
  .sw.dash {
    height: 0;
    border-top: 2px dashed var(--ink-3);
    border-radius: 0;
  }
  .plot {
    position: relative;
    display: flex;
    align-items: stretch;
    gap: 2px;
    height: 180px;
    padding-bottom: 22px;
    border-bottom: 1px solid rgba(255, 255, 255, 0.08);
  }
  .area {
    position: absolute;
    inset: 0 0 22px 0;
    pointer-events: none;
  }
  .norm {
    position: absolute;
    left: 0;
    right: 0;
    border-top: 2px dashed rgba(244, 242, 238, 0.42);
    pointer-events: none;
  }
  .col {
    position: relative;
    flex: 1 1 0;
    display: flex;
    flex-direction: column;
    justify-content: flex-end;
    align-items: center;
    min-width: 0;
    padding: 0;
    border: 0;
    background: none;
    color: inherit;
    font: inherit;
    cursor: default;
    outline: none;
    border-radius: 6px;
  }
  .col:focus-visible {
    box-shadow: 0 0 0 2px var(--ac);
  }
  .bar {
    width: min(28px, 70%);
    border-radius: 4px 4px 0 0;
    background: var(--ac);
    opacity: 0.85;
    transition: opacity 120ms;
  }
  .bar.lag {
    background: var(--warn);
  }
  .bar.hot {
    opacity: 1;
  }
  .flag {
    color: var(--warn);
    margin-bottom: 4px;
  }
  .x {
    position: absolute;
    bottom: -20px;
    font-size: 11.5px;
    color: var(--ink-3);
    white-space: nowrap;
  }
  .tip {
    position: absolute;
    top: 0;
    z-index: 2;
    display: grid;
    gap: 2px;
    white-space: nowrap;
    text-align: left;
    padding: 10px 12px;
    border-radius: 10px;
    background: rgba(16, 17, 23, 0.98);
    border: 1px solid rgba(255, 255, 255, 0.1);
    box-shadow: 0 12px 30px rgba(0, 0, 0, 0.5);
    font-size: 12.5px;
    color: var(--ink-2);
    pointer-events: none;
  }
  .col:first-child .tip {
    left: 0;
  }
  .col:last-child .tip {
    right: 0;
  }
  .tip b {
    color: var(--ink);
    font-size: 13px;
  }
  .tip .ap {
    color: var(--ok);
  }
  table {
    width: 100%;
    border-collapse: collapse;
    font-size: 13px;
  }
  th {
    text-align: left;
    font-weight: 600;
    color: var(--ink-3);
    padding: 6px 8px;
    border-bottom: 1px solid rgba(255, 255, 255, 0.08);
  }
  td {
    padding: 6px 8px;
    color: var(--ink-2);
    border-bottom: 1px solid rgba(255, 255, 255, 0.04);
  }
  .note {
    display: flex;
    gap: 8px;
    align-items: center;
    margin: 0;
    font-size: 12.5px;
    color: var(--ink-3);
  }
</style>
