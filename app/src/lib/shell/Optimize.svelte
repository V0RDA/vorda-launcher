<script lang="ts">
  // «Оптимизировать» (волна 3, BRIDGE 1.5 pack_optimize): уровень → что изменится → применить со снимком →
  // отчёт ядра → «Вернуть как было» одной кнопкой.
  import { onMount } from 'svelte';
  import Icon from '../icons/Icon.svelte';
  import { layer } from '../actions/layer';
  import Switch from '../components/Switch.svelte';
  import { app } from '../state/app.svelte';
  import { ui } from '../state/ui.svelte';
  import { toasts } from '../state/toasts.svelte';
  import { call, on, type OptimizeLevel, type OptimizeReport, type OptimizeState } from '../bridge';
  import { levels, reportLines } from '../logic/optimize';
  import { relTime } from '../logic/text';
  import { sfx } from '../sound/audio';

  let { slug }: { slug: string } = $props();
  const pack = $derived(app.library.find((i) => i.slug === slug));
  const list = $derived(levels(pack?.loader ?? 'Forge'));

  let level = $state<OptimizeLevel>(app.system && app.system.ramMb <= 8192 ? 'max' : 'balanced');
  let heavy = $state(true);
  let st = $state.raw<OptimizeState | null>(null);
  let phase = $state<'pick' | 'run' | 'done'>('pick');
  let step = $state<string | null>(null);
  let prog = $state(0);
  let report = $state.raw<OptimizeReport | null>(null);
  let busy = $state(false);

  const cur = $derived(list.find((l) => l.id === level)!);

  onMount(() => {
    void call('pack_optimize_state', { slug }).then((s) => (st = s));
    let off: (() => void) | undefined;
    void on('pack-job', (j) => {
      if (j.slug !== slug || j.kind !== 'optimize') return;
      step = j.step;
      prog = j.total ? j.done / j.total : 0;
    }).then((u) => (off = u));
    return () => off?.();
  });

  async function apply() {
    phase = 'run';
    step = 'Снимок сборки';
    prog = 0;
    try {
      report = await call('pack_optimize', { slug, level, disableHeavy: cur.heavy && heavy });
      if (report.verdict) app.verdicts[slug] = report.verdict;
      st = { applied: level, at: Date.now(), report };
      phase = 'done';
      sfx('ready');
    } catch (e) {
      phase = 'pick';
      toasts.error('Не удалось оптимизировать', (e as Error).message);
    }
  }

  async function undo() {
    busy = true;
    try {
      const r = await call('pack_optimize_undo', { slug });
      st = { applied: null, at: null, report: null };
      report = null;
      phase = 'pick';
      toasts.ok('Вернули как было', r.message);
      void app.verify(slug);
    } catch (e) {
      toasts.error('Не удалось вернуть', (e as Error).message);
    } finally {
      busy = false;
    }
  }

  function close() {
    if (phase === 'run') return;
    ui.optimize = null;
    sfx('close');
  }
  const ICON = { add: 'plus', off: 'minus', opt: 'sliders', skip: 'info', jvm: 'cpu' } as const;
</script>

<div class="veil" onpointerdown={close} aria-hidden="true"></div>
<div class="opt panel" role="dialog" aria-modal="true" aria-labelledby="opt-t" use:layer={{ close, modal: true, canDismiss: () => phase !== 'run' && !busy }}>
  <div class="hd">
    <span class="ic"><Icon name="gauge" size={22} /></span>
    <div>
      <div class="lbl">Оптимизировать</div>
      <h2 id="opt-t" class="disp">{pack?.name ?? slug}</h2>
    </div>
    <button class="ibtn x" onclick={close} aria-label="Закрыть" disabled={phase === 'run'}><Icon name="x" size={18} /></button>
  </div>

  {#if phase === 'pick'}
    {#if st?.applied}
      <div class="was">
        <Icon name="check" size={16} />
        <span>Уже оптимизирована: «{list.find((l) => l.id === st!.applied)?.title}» · {relTime(st.at)}</span>
        <button class="btn sm fx" onclick={undo} disabled={busy}><Icon name="undo" size={14} />Вернуть как было</button>
      </div>
    {/if}
    <div class="levels" role="radiogroup" aria-label="Уровень оптимизации">
      {#each list as l (l.id)}
        <button class="lv fx" class:on={l.id === level} role="radio" aria-checked={l.id === level} onclick={() => ((level = l.id), sfx('select'))}>
          <b>{l.title}</b>
          <span>{l.short}</span>
        </button>
      {/each}
    </div>
    <div class="what">
      <div class="lbl">Что изменится</div>
      <ul>
        {#each cur.changes as c (c)}<li><Icon name="check" size={14} />{c}</li>{/each}
        <li><Icon name="check" size={14} />Java — настроим под эту сборку</li>
      </ul>
      {#if cur.heavy}
        <Switch bind:checked={heavy} label="Выключить тяжёлые моды" hint="Distant Horizons и похожие" />
      {/if}
      <p class="muted note"><Icon name="shield" size={14} />Перед изменениями сохраним копию сборки</p>
    </div>
    <div class="acts">
      <button class="btn big primary fx" onclick={apply} data-autofocus><Icon name="gauge" />Оптимизировать</button>
      <button class="btn big ghost fx" onclick={close}>Отмена</button>
    </div>
  {:else if phase === 'run'}
    <div class="run" aria-live="polite">
      <span class="spin"></span>
      <b>{step ?? 'Готовим'}…</b>
      <span class="bar"><i style:transform="scaleX({Math.max(0.04, prog)})"></i></span>
      <span class="muted">Не закрывай лаунчер — это минута.</span>
    </div>
  {:else if report}
    <div class="res">
      <span class="bigic"><Icon name="check" size={28} /></span>
      <h3>Готово — «{cur.title}»</h3>
      <p class="muted">{report.message}</p>
    </div>
    <ul class="rep">
      <!-- 28.11: класс строки — k-<вид>, а не сам вид: вид «opt» совпадал с классом окна .opt (position: fixed, центр экрана),
           и строки настроек улетали в середину окна поверх остальных -->
      {#each reportLines(report) as r, k (k)}<li class="k-{r.kind}" style:--i={Math.min(k, 14)}><Icon name={ICON[r.kind]} size={14} /><span>{r.text}</span></li>{/each}
    </ul>
    <div class="acts">
      <button class="btn big primary fx" onclick={() => ((ui.optimize = null), app.launch(slug))}><Icon name="play" />Играть</button>
      <button class="btn big fx" onclick={undo} disabled={busy}><Icon name="undo" />Вернуть как было</button>
      <button class="btn big ghost fx" onclick={close}>Готово</button>
    </div>
  {/if}
</div>

<style>
  .veil {
    position: fixed;
    inset: 0;
    z-index: var(--z-modal);
    background: rgba(3, 4, 6, 0.72);
    animation: fadeIn var(--t-el) both;
  }
  .opt {
    position: fixed;
    z-index: calc(var(--z-modal) + 1);
    top: 50%;
    left: 50%;
    width: min(720px, calc(100vw - 32px));
    max-height: calc(100vh - 64px);
    overflow: auto;
    transform: translate(-50%, -50%);
    display: grid;
    gap: 16px;
    padding: 22px;
    box-shadow: 0 40px 100px rgba(0, 0, 0, 0.7);
    animation: optIn var(--t-panel) var(--ease-in) both;
  }
  .hd {
    display: flex;
    gap: 14px;
    align-items: flex-start;
  }
  .hd > div {
    flex: 1;
    display: grid;
    gap: 4px;
  }
  .ic {
    display: grid;
    place-items: center;
    width: 44px;
    height: 44px;
    border-radius: var(--r2);
    background: var(--ok-soft);
    color: var(--ok);
    flex: none;
  }
  h2 {
    font-size: 20px;
    font-weight: 700;
  }
  h3 {
    font-size: 17px;
    font-weight: 800;
  }
  .was {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 10px 12px;
    border-radius: var(--r1);
    background: var(--ok-soft);
    color: var(--ok);
    font-size: 13px;
    font-weight: 700;
  }
  .was span {
    flex: 1;
  }
  .levels {
    display: grid;
    grid-template-columns: repeat(3, 1fr);
    gap: 10px;
  }
  .lv {
    display: grid;
    gap: 4px;
    align-content: start;
    padding: 14px;
    border-radius: var(--r2);
    background: var(--fill);
    border: 1px solid var(--line);
    text-align: left;
    transition:
      background-color var(--t-el),
      border-color var(--t-el);
  }
  .lv b {
    font-size: 15px;
  }
  .lv span {
    font-size: 12.5px;
    color: var(--ink-3);
  }
  .lv.on {
    background: var(--ac-soft);
    border-color: var(--ac);
  }
  .what {
    display: grid;
    gap: 10px;
  }
  .what ul,
  .rep {
    list-style: none;
    padding: 0;
    margin: 0;
    display: grid;
    gap: 6px;
  }
  .what li,
  .rep li {
    display: flex;
    gap: 10px;
    align-items: flex-start;
    font-size: 13.5px;
    color: var(--ink-2);
  }
  .what li :global(svg) {
    color: var(--ok);
    margin-top: 3px;
  }
  .rep li :global(svg) {
    flex: none;
    margin-top: 3px;
    color: var(--ac);
  }
  .rep li.k-add :global(svg) {
    color: var(--ok);
  }
  .rep li.k-off :global(svg),
  .rep li.k-skip :global(svg) {
    color: var(--warn);
  }
  .rep li.k-skip {
    color: var(--ink-3);
  }
  .rep li span {
    min-width: 0;
    overflow-wrap: anywhere;
    line-height: 1.4;
  }
  /* строки отчёта появляются по очереди, мягко: сдвиг на 4 px и прозрачность, шаг 40 мс */
  .rep li {
    animation: rowIn 0.32s var(--ease, ease) both;
    animation-delay: calc(var(--i, 0) * 40ms + 120ms);
  }
  @keyframes rowIn {
    from {
      opacity: 0;
      transform: translateY(4px);
    }
  }
  .note {
    display: flex;
    gap: 8px;
    align-items: flex-start;
    font-size: 12.5px;
  }
  .note :global(svg) {
    margin-top: 2px;
    flex: none;
  }
  .run {
    display: grid;
    justify-items: center;
    gap: 12px;
    padding: 30px 0;
    text-align: center;
  }
  .run .bar {
    width: min(360px, 80%);
  }
  .res {
    display: grid;
    justify-items: center;
    gap: 8px;
    text-align: center;
  }
  .bigic {
    display: grid;
    place-items: center;
    width: 56px;
    height: 56px;
    border-radius: 50%;
    background: var(--ok-soft);
    color: var(--ok);
    animation: pop var(--t-panel) var(--ease-in) both;
  }
  .acts {
    display: flex;
    gap: 10px;
    flex-wrap: wrap;
  }
  .spin {
    width: 28px;
    height: 28px;
    border-radius: 50%;
    border: 3px solid var(--fill-3);
    border-top-color: var(--ac);
    animation: spin 0.8s linear infinite;
  }
  @keyframes optIn {
    from {
      opacity: 0;
      transform: translate(-50%, calc(-50% + 16px)) scale(0.98);
    }
    to {
      opacity: 1;
      transform: translate(-50%, -50%);
    }
  }
  @media (max-width: 760px) {
    .levels {
      grid-template-columns: 1fr;
    }
  }
</style>
