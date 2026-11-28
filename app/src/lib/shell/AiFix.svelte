<script lang="ts">
  // «Исправить с VORDA AI» (волна 3): живые шаги анализ → план → применение → проверка.
  // Перед применением ядро делает снимок — «Откатить всё» возвращает сборку одной кнопкой.
  import { onMount } from 'svelte';
  import Icon from '../icons/Icon.svelte';
  import { layer } from '../actions/layer';
  import { app } from '../state/app.svelte';
  import { ui } from '../state/ui.svelte';
  import { toasts } from '../state/toasts.svelte';
  import { call, on, type FixPlan, type FixResult, type FixPhase } from '../bridge';
  import { sfx } from '../sound/audio';

  let { slug, fromCrash = false }: { slug: string; fromCrash?: boolean } = $props();
  const pack = $derived(app.library.find((i) => i.slug === slug));

  let phase = $state<FixPhase>('analyze');
  let plan = $state.raw<FixPlan | null>(null);
  let steps = $state<Record<string, 'wait' | 'running' | 'done' | 'failed' | 'skipped'>>({});
  let result = $state.raw<FixResult | null>(null);
  let error = $state<string | null>(null);
  let undone = $state(false);
  let busy = $state(false);

  const STAGES: { id: FixPhase; label: string }[] = [
    { id: 'analyze', label: 'Анализ' },
    { id: 'plan', label: 'План' },
    { id: 'apply', label: 'Применение' },
    { id: 'verify', label: 'Проверка' },
  ];
  const order = (p: FixPhase) => (p === 'done' || p === 'failed' ? 4 : STAGES.findIndex((s) => s.id === p));

  onMount(() => {
    void analyze();
    let off: (() => void) | undefined;
    void on('fix-progress', (p) => {
      if (plan && p.planId === plan.planId) steps[p.stepId] = p.state;
    }).then((u) => (off = u));
    return () => off?.();
  });

  async function analyze() {
    phase = 'analyze';
    error = null;
    try {
      plan = await call('ai_fix_plan', { slug, fromCrash });
      steps = Object.fromEntries(plan.steps.map((s) => [s.id, 'wait' as const]));
      phase = 'plan';
      sfx('ready');
    } catch (e) {
      error = (e as Error).message;
      phase = 'failed';
    }
  }

  async function apply() {
    if (!plan) return;
    phase = 'apply';
    try {
      const r = await call('ai_fix_apply', { slug, planId: plan.planId });
      phase = 'verify';
      // Проверку делает ядро после шагов; даём её увидеть, затем результат
      await new Promise((ok) => setTimeout(ok, 500));
      result = r;
      if (r.verdict) app.verdicts[slug] = r.verdict;
      phase = r.ok ? 'done' : 'failed';
      sfx(r.ok ? 'ready' : 'error');
      void app.refreshLibrary();
    } catch (e) {
      error = (e as Error).message;
      phase = 'failed';
      sfx('error');
    }
  }

  // Шаг не прошёл (например, новой версии мода под этот загрузчик нет) — у сайта есть запасной вариант: обычно выключить мод
  const fallbacks = $derived((result?.failed ?? []).filter((x) => x.fallback));
  async function applyFallback() {
    if (!plan || !fallbacks.length) return;
    busy = true;
    phase = 'apply';
    try {
      const r = await call('ai_fix_fallback', { slug, planId: plan.planId, stepIds: fallbacks.map((x) => x.stepId) });
      phase = 'verify';
      await new Promise((ok) => setTimeout(ok, 500));
      result = r;
      if (r.verdict) app.verdicts[slug] = r.verdict;
      phase = r.ok ? 'done' : 'failed';
      sfx(r.ok ? 'ready' : 'error');
      void app.refreshLibrary();
    } catch (e) {
      error = (e as Error).message;
      phase = 'failed';
    } finally {
      busy = false;
    }
  }

  async function undo() {
    if (!result?.undoId) return;
    busy = true;
    try {
      const r = await call('ai_fix_undo', { slug, undoId: result.undoId });
      undone = true;
      toasts.ok('Откатили', r.message);
      void app.verify(slug);
    } catch (e) {
      toasts.error('Не удалось откатить', (e as Error).message);
    } finally {
      busy = false;
    }
  }

  // Пока шаги применяются или идёт проверка — не закрываем: результат и «Откатить всё» должны дойти до игрока
  const canClose = () => phase !== 'apply' && phase !== 'verify' && !busy;
  function close() {
    ui.fix = null;
    sfx('close');
  }
  function play() {
    ui.fix = null;
    void app.launch(slug);
  }
  function chat() {
    ui.fix = null;
    ui.ai(`Не получилось исправить сборку «${pack?.name ?? slug}». ${error ?? result?.message ?? plan?.explain ?? ''} ${(plan?.skipped ?? []).map((s) => `${s.title}: ${s.why}`).join(' ')}`.trim());
  }
</script>

<div class="veil" onpointerdown={() => canClose() && close()} aria-hidden="true"></div>
<div class="fix panel" role="dialog" aria-modal="true" aria-labelledby="fix-t" use:layer={{ close, modal: true, canDismiss: canClose }}>
  <div class="hd">
    <span class="ic"><Icon name="wand" size={22} /></span>
    <div>
      <div class="lbl">Исправить с VORDA AI</div>
      <h2 id="fix-t" class="disp">{pack?.name ?? slug}</h2>
    </div>
    <button class="ibtn x" onclick={close} aria-label="Закрыть" disabled={phase === 'apply'}><Icon name="x" size={18} /></button>
  </div>

  <ol class="stages" aria-label="Ход исправления">
    {#each STAGES as s, k (s.id)}
      {@const st = order(phase) > k ? 'done' : order(phase) === k ? 'now' : 'wait'}
      <li class={st} aria-current={st === 'now' ? 'step' : undefined}>
        <span class="dotc">{#if st === 'done'}<Icon name="check" size={13} />{:else if st === 'now'}<i class="spin"></i>{:else}{k + 1}{/if}</span>
        {s.label}
      </li>
    {/each}
  </ol>

  <div class="body" aria-live="polite">
    {#if phase === 'analyze'}
      <div class="scan">
        <span class="beam"></span>
        <p><b>Смотрю моды, загрузчик и журнал{fromCrash ? ' последнего вылета' : ''}…</b><br /><span class="muted">Ничего не меняю, пока ты не согласишься с планом.</span></p>
      </div>
    {:else if plan && (phase === 'plan' || phase === 'apply' || phase === 'verify')}
      <h3>{plan.title}</h3>
      <p class="muted">{plan.explain}</p>
      {#if plan.steps.length}
        <ul class="steps">
          {#each plan.steps as s (s.id)}
            {@const st = steps[s.id] ?? 'wait'}
            <li class={st}>
              <span class="sd">
                {#if st === 'done'}<Icon name="check" size={14} />{:else if st === 'running'}<i class="spin"></i>{:else if st === 'failed'}<Icon name="x" size={14} />{:else}<i class="o"></i>{/if}
              </span>
              <span class="st"><b>{s.title}</b><span>{s.why}</span></span>
            </li>
          {/each}
        </ul>
      {/if}
      {#if plan.manual.length}
        <div class="manual"><b>Сделай сам:</b>{#each plan.manual as m (m)}<span>· {m}</span>{/each}</div>
      {/if}
      {@render skippedList()}
      {#if phase === 'verify'}<p class="muted"><i class="spin inline"></i>Проверяю сборку после исправлений…</p>{/if}
    {:else if phase === 'done' && result}
      <div class="res ok">
        <span class="bigic"><Icon name="check" size={30} /></span>
        <h3>{undone ? 'Вернул как было' : 'Всё исправлено — можно играть'}</h3>
        <p class="muted">{undone ? 'Сборка такая же, как до исправления.' : 'Перед изменениями сделан снимок: если что-то не понравится — «Откатить всё».'}</p>
      </div>
    {:else}
      <div class="res bad">
        <span class="bigic"><Icon name="alert" size={28} /></span>
        <h3>{plan?.outcome === 'nothing' ? 'Чинить нечего' : result ? 'Часть проблем осталась' : 'Не получилось'}</h3>
        <p class="muted">{error ?? result?.message ?? 'Ядро не нашло причину. Опиши, что происходит, — разберёмся в чате.'}</p>
      </div>
      {#if result?.failed?.length && plan}
        <ul class="steps">
          {#each result.failed as fl (fl.stepId)}
            {@const st = plan.steps.find((x) => x.id === fl.stepId)}
            <li class="failed">
              <span class="sd"><Icon name="x" size={14} /></span>
              <span class="st">
                <b>{st?.title ?? 'Шаг плана'}</b>
                <span>{fl.message}</span>
                {#if fl.fallback}<span class="fb"><Icon name="wand" size={12} />Запасной вариант: <b>{fl.fallback.title}</b> — {fl.fallback.why}</span>{/if}
              </span>
            </li>
          {/each}
        </ul>
      {/if}
      {#if plan?.manual.length}
        <div class="manual"><b>Сделай сам:</b>{#each plan.manual as m (m)}<span>· {m}</span>{/each}</div>
      {/if}
      {@render skippedList()}
    {/if}
  </div>

  <div class="acts">
    {#if phase === 'plan' && plan}
      {#if plan.steps.length}
        <button class="btn big primary fx" onclick={apply} data-autofocus><Icon name="wand" />Исправить ({plan.steps.length})</button>
      {/if}
      {#if !plan.steps.length && plan.outcome !== 'nothing'}<button class="btn big fx" onclick={chat}><Icon name="ai" />Разобрать в чате</button>{/if}
      <button class="btn big ghost fx" onclick={close}>{plan.steps.length ? 'Не сейчас' : 'Закрыть'}</button>
    {:else if phase === 'done'}
      {#if !undone}<button class="btn big primary fx" onclick={play}><Icon name="play" />Играть</button>{/if}
      {#if result?.undoId && !undone}<button class="btn big fx" onclick={undo} disabled={busy}><Icon name="undo" />Откатить всё</button>{/if}
      <button class="btn big ghost fx" onclick={close}>Готово</button>
    {:else if phase === 'failed'}
      {#if fallbacks.length && !undone}<button class="btn big primary fx" onclick={applyFallback} disabled={busy}><Icon name="wand" />Применить запасной вариант{fallbacks.length > 1 ? ` (${fallbacks.length})` : ''}</button>{/if}
      {#if result?.undoId && !undone}<button class="btn big fx" onclick={undo} disabled={busy}><Icon name="undo" />Откатить всё</button>{/if}
      <button class="btn big fx" onclick={chat}><Icon name="ai" />Разобрать в чате</button>
      {#if !result}<button class="btn big ghost fx" onclick={analyze}><Icon name="refresh" />Ещё раз</button>{/if}
      <button class="btn big ghost fx" onclick={close}>Закрыть</button>
    {/if}
  </div>
</div>

<!-- L11: что VORDA AI предложил, но ядро сделать не сможет (сухой прогон), — с причиной и следующим шагом -->
{#snippet skippedList()}
  {#if plan?.skipped?.length}
    <div class="skipped">
      <b>Не буду делать</b>
      <ul>
        {#each plan.skipped as s, k (k)}
          <li>
            <span class="st"><b>{s.title}</b><span>{s.why}</span>{#if s.next}<span class="next"><Icon name="arrow" size={12} />{s.next}</span>{/if}</span>
          </li>
        {/each}
      </ul>
    </div>
  {/if}
{/snippet}

<style>
  .skipped {
    display: grid;
    gap: 6px;
    padding: 10px 12px;
    border-radius: var(--r1);
    background: var(--fill);
    font-size: 13px;
  }
  .skipped ul {
    display: grid;
    gap: 8px;
    margin: 0;
    padding: 0;
    list-style: none;
  }
  .next {
    display: flex;
    align-items: center;
    gap: 6px;
    color: var(--ink-2) !important;
  }
  .veil {
    position: fixed;
    inset: 0;
    z-index: var(--z-modal);
    background: rgba(3, 4, 6, 0.72);
    animation: fadeIn var(--t-el) both;
  }
  .fix {
    position: fixed;
    z-index: calc(var(--z-modal) + 1);
    top: 50%;
    left: 50%;
    width: min(640px, calc(100vw - 32px));
    max-height: calc(100vh - 64px);
    overflow: auto;
    transform: translate(-50%, -50%);
    display: grid;
    gap: 16px;
    padding: 22px;
    border-color: var(--ac-line);
    box-shadow: 0 40px 100px rgba(0, 0, 0, 0.7);
    animation: fixIn var(--t-panel) var(--ease-in) both;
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
    background: var(--ac-soft);
    color: var(--ac);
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
  .stages {
    display: grid;
    grid-template-columns: repeat(4, 1fr);
    gap: 6px;
    list-style: none;
    padding: 0;
    margin: 0;
  }
  .stages li {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 8px 10px;
    border-radius: var(--r1);
    background: var(--fill);
    font-size: 13px;
    font-weight: 700;
    color: var(--ink-3);
    transition:
      background-color var(--t-el),
      color var(--t-el);
  }
  .stages li.now {
    background: var(--ac-soft);
    color: #fff;
  }
  .stages li.done {
    color: var(--ok);
  }
  .dotc {
    display: grid;
    place-items: center;
    width: 20px;
    height: 20px;
    border-radius: 50%;
    background: var(--fill-2);
    font-size: 11px;
    flex: none;
  }
  .done .dotc {
    background: var(--ok-soft);
  }
  .body {
    display: grid;
    gap: 10px;
    min-height: 150px;
    align-content: start;
  }
  .scan {
    position: relative;
    display: grid;
    place-items: center;
    min-height: 150px;
    border-radius: var(--r2);
    background: rgba(255, 255, 255, 0.03);
    border: 1px solid var(--line);
    overflow: hidden;
    text-align: center;
  }
  .scan p {
    position: relative;
  }
  .beam {
    position: absolute;
    top: 0;
    bottom: 0;
    left: 0;
    width: 30%;
    background: linear-gradient(90deg, transparent, color-mix(in srgb, var(--ac) 22%, transparent), transparent);
    animation: beam 1.6s linear infinite;
  }
  .steps {
    list-style: none;
    padding: 0;
    margin: 0;
    display: grid;
    gap: 6px;
  }
  .steps li {
    display: flex;
    gap: 12px;
    align-items: flex-start;
    padding: 10px 12px;
    border-radius: var(--r1);
    background: var(--fill);
    transition: background-color var(--t-el);
  }
  .steps li.running {
    background: var(--ac-soft);
  }
  .steps li.done .sd {
    color: var(--ok);
  }
  .steps li.failed .sd {
    color: var(--bad);
  }
  .sd {
    display: grid;
    place-items: center;
    width: 20px;
    height: 20px;
    flex: none;
    margin-top: 1px;
  }
  .o {
    width: 10px;
    height: 10px;
    border-radius: 50%;
    border: 2px solid var(--ink-4);
  }
  .st {
    display: grid;
    gap: 2px;
  }
  .st span {
    font-size: 12.5px;
    color: var(--ink-3);
  }
  .fb {
    display: flex;
    align-items: center;
    gap: 6px;
    flex-wrap: wrap;
    margin-top: 4px;
    color: var(--ac) !important;
  }
  .manual {
    display: grid;
    gap: 2px;
    font-size: 13px;
    color: var(--ink-2);
  }
  .res {
    display: grid;
    justify-items: center;
    gap: 8px;
    padding: 14px 0;
    text-align: center;
  }
  .bigic {
    display: grid;
    place-items: center;
    width: 60px;
    height: 60px;
    border-radius: 50%;
  }
  .ok .bigic {
    background: var(--ok-soft);
    color: var(--ok);
    animation: pop var(--t-panel) var(--ease-in) both;
  }
  .bad .bigic {
    background: var(--bad-soft);
    color: var(--bad);
  }
  .acts {
    display: flex;
    gap: 10px;
    flex-wrap: wrap;
  }
  .spin {
    display: inline-block;
    width: 14px;
    height: 14px;
    border-radius: 50%;
    border: 2px solid var(--fill-3);
    border-top-color: var(--ac);
    animation: spin 0.8s linear infinite;
  }
  .spin.inline {
    vertical-align: -2px;
    margin-right: 8px;
  }
  @keyframes beam {
    from {
      transform: translateX(-100%);
    }
    to {
      transform: translateX(340%);
    }
  }
  @keyframes fixIn {
    from {
      opacity: 0;
      transform: translate(-50%, calc(-50% + 16px)) scale(0.98);
    }
    to {
      opacity: 1;
      transform: translate(-50%, -50%);
    }
  }
</style>
