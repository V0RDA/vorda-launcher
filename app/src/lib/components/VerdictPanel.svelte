<script lang="ts">
  // Вердикт совместимости: «Готова к запуску» / «Может не запуститься» / «Не запустится»
  // и список проблем человеческим языком — какой мод, что ему нужно, что сделать.
  // Исправление — одна кнопка у проблемы, после неё сборка проверяется заново.
  import Icon from '../icons/Icon.svelte';
  import { call, type Issue, type Verdict } from '../bridge';
  import { QUIET_WARNING_HINT, VERDICT_HINT, VERDICT_LABEL, shownLevel } from '../logic/verdict';
  import { app } from '../state/app.svelte';
  import { toasts } from '../state/toasts.svelte';
  import { router } from '../state/router.svelte';
  import { ui } from '../state/ui.svelte';
  import { sfx } from '../sound/audio';

  let { slug, verdict, compact = false, onfixed }: { slug: string; verdict: Verdict | null | undefined; compact?: boolean; onfixed?: () => void } = $props();

  let busy = $state<string | null>(null);
  let open = $state(false);
  // L10: warning без вылета этой сборки — «Готова к запуску» с замечаниями, а не «Может не запуститься»
  const level = $derived(verdict ? (shownLevel(verdict.level, !!app.crashed[slug]) ?? 'ok') : 'ok');
  const quiet = $derived(verdict?.level === 'warning' && level === 'ok');
  const shown = $derived(verdict ? (compact && !open ? verdict.issues.slice(0, 2) : verdict.issues) : []);

  async function fix(i: Issue) {
    if (!i.fix) return;
    if (i.fix.kind === 'loader_settings') return router.replace({ name: 'instance', slug, tab: 'settings' });
    busy = i.id;
    try {
      const r = await call('instance_fix', { slug, fix: i.fix });
      if (r.ok) {
        sfx('ready');
        toasts.ok(r.message);
      } else toasts.error('Не получилось', r.message);
      await app.verify(slug);
      onfixed?.();
    } catch (e) {
      toasts.error('Не получилось', (e as Error).message);
    } finally {
      busy = null;
    }
  }
</script>

{#if verdict === undefined}
  <div class="vp checking" role="status"><span class="spin"></span>Проверяем моды и зависимости…</div>
{:else if verdict}
  <section class="vp lvl-{level}" aria-live="polite">
    <div class="hd">
      <span class="ic"><Icon name={level === 'ok' ? 'check' : 'alert'} size={18} /></span>
      <div class="ht">
        <b>{VERDICT_LABEL[level]}</b>
        <span>{quiet ? QUIET_WARNING_HINT : VERDICT_HINT[level]}</span>
      </div>
      {#if level !== 'ok'}
        <button class="btn sm {level === 'fatal' ? 'primary' : ''} fx tight aifix" onclick={() => (ui.fix = { slug })}><Icon name="wand" size={14} />Исправить с VORDA AI</button>
      {:else if verdict.issues.length}<span class="n mono">{verdict.issues.length}</span>{/if}
    </div>
    {#if shown.length}
      <ul class="list">
        {#each shown as i (i.id)}
          <li class="it sev-{i.severity}">
            <span class="dot {i.severity === 'fatal' ? 'bad' : i.severity === 'warning' ? 'warn' : ''}"></span>
            <div class="tx">
              <b>{i.title}</b>
              <span>{i.detail}</span>
            </div>
            {#if i.fix}
              <button class="btn sm {i.severity === 'fatal' ? 'primary' : ''} fx tight" disabled={busy !== null} onclick={() => fix(i)}>{busy === i.id ? 'Исправляем…' : i.fix.label}</button>
            {/if}
          </li>
        {/each}
      </ul>
      {#if compact && verdict.issues.length > 2}
        <button class="more fx tight" onclick={() => (open = !open)}>{open ? 'Свернуть' : `Ещё ${verdict.issues.length - 2}`}</button>
      {/if}
    {/if}
  </section>
{/if}

<style>
  .vp {
    display: grid;
    gap: 10px;
    padding: 14px 16px;
    border-radius: var(--r2);
    background: rgba(14, 15, 21, 0.86);
    border: 1px solid var(--line);
    animation: up var(--t-panel) var(--ease-in) both;
  }
  .checking {
    display: flex;
    align-items: center;
    gap: 10px;
    color: var(--ink-3);
    font-size: 13px;
  }
  .lvl-ok {
    border-color: rgba(107, 224, 196, 0.35);
  }
  .lvl-warning {
    border-color: rgba(255, 211, 107, 0.4);
  }
  .lvl-fatal {
    border-color: rgba(255, 107, 107, 0.55);
    box-shadow: inset 3px 0 0 var(--bad);
  }
  .hd {
    display: flex;
    align-items: center;
    gap: 12px;
  }
  .ic {
    display: grid;
    place-items: center;
    width: 34px;
    height: 34px;
    border-radius: var(--r1);
    flex: none;
  }
  .lvl-ok .ic {
    background: var(--ok-soft);
    color: var(--ok);
  }
  .lvl-warning .ic {
    background: var(--warn-soft);
    color: var(--warn);
  }
  .lvl-fatal .ic {
    background: var(--bad-soft);
    color: var(--bad);
  }
  .ht {
    flex: 1;
    display: grid;
    gap: 2px;
  }
  .ht span {
    font-size: 12.5px;
    color: var(--ink-3);
  }
  .n {
    min-width: 24px;
    height: 24px;
    padding: 0 7px;
    border-radius: 12px;
    background: var(--fill-2);
    display: grid;
    place-items: center;
    font-size: 12px;
  }
  .list {
    list-style: none;
    margin: 0;
    padding: 0;
    display: grid;
    gap: 6px;
  }
  .it {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 10px 12px;
    border-radius: var(--r1);
    background: rgba(255, 255, 255, 0.04);
  }
  .tx {
    flex: 1;
    display: grid;
    gap: 2px;
    min-width: 0;
  }
  .tx span {
    font-size: 12.5px;
    color: var(--ink-3);
  }
  .more {
    justify-self: start;
    padding: 4px 6px;
    border-radius: 6px;
    font-size: 13px;
    font-weight: 700;
    color: var(--ac);
  }
  .spin {
    width: 14px;
    height: 14px;
    border-radius: 50%;
    border: 2px solid currentColor;
    border-top-color: transparent;
    animation: spin 0.8s linear infinite;
  }
</style>
