<script lang="ts">
  // Отчёт о краше одной карточкой (разбор обращений):
  // причина одной строкой, объяснение в одно предложение и главное действие с подтверждением и откатом.
  // Остальные способы и журнал — под «Ещё», а не стеной текста.
  import Icon from '../icons/Icon.svelte';
  import { call, type AiAction, type CrashReport } from '../bridge';
  import { app } from '../state/app.svelte';
  import { ui } from '../state/ui.svelte';
  import { relTime } from '../logic/text';
  import { sfx } from '../sound/audio';

  let { crash, floating = false, onclose }: { crash: CrashReport; floating?: boolean; onclose?: () => void } = $props();

  type St = 'idle' | 'confirm' | 'busy' | 'done' | 'undone' | 'error';
  let st = $state<Record<string, { s: St; msg?: string; undo?: string | null }>>({});
  let more = $state(false);
  const main = $derived(crash.fixes[0] ?? null);
  const rest = $derived(crash.fixes.slice(1));

  async function run(a: AiAction) {
    if (a.kind === 'open_folder') {
      await call('instance_open_folder', { slug: crash.slug, folder: 'logs' });
      st[a.id] = { s: 'done', msg: 'Папка с логами открыта' };
      return;
    }
    st[a.id] = { s: 'busy' };
    try {
      const r = await call('ai_apply', { action: $state.snapshot(a) as AiAction });
      st[a.id] = { s: r.ok ? 'done' : 'error', msg: r.message, undo: r.undoToken };
      sfx(r.ok ? 'ready' : 'error');
      if (r.ok) void app.refreshLibrary();
    } catch (e) {
      st[a.id] = { s: 'error', msg: (e as Error).message };
    }
  }
  async function undo(a: AiAction) {
    const t = st[a.id]?.undo;
    if (!t) return;
    const r = await call('ai_undo', { token: t });
    st[a.id] = { s: 'undone', msg: r.message };
    sfx('back');
  }
  // «Отправить команде»: журнал и разбор уходят в поддержку — команда видит вылеты 2.0 и отвечает в «Поддержке».
  let sent = $state<'idle' | 'busy' | 'done' | 'error'>('idle');
  let sentMsg = $state('');
  async function send() {
    sent = 'busy';
    try {
      await call('crash_report_send', { slug: crash.slug });
      sent = 'done';
      sentMsg = 'Отправлено. Ответ придёт в «Поддержку».';
      sfx('ready');
    } catch (e) {
      sent = 'error';
      sentMsg = (e as Error).message || 'Не получилось отправить.';
    }
  }
  function retry() {
    onclose?.();
    void app.launch(crash.slug);
  }
</script>

<div class="cc panel" class:floating role={floating ? 'alertdialog' : 'region'} aria-labelledby="crash-t" aria-describedby="crash-d">
  <div class="hd">
    <span class="ic"><Icon name="bug" size={20} /></span>
    <span class="who">{crash.packName} вылетела · {relTime(crash.at)}</span>
    {#if onclose}<button class="ibtn x" onclick={onclose} aria-label="Закрыть"><Icon name="x" size={16} /></button>{/if}
  </div>
  <h3 id="crash-t" class="disp">{crash.title}</h3>
  <p id="crash-d">{crash.cause}</p>

  {#if main}
    {@render action(main, true)}
  {:else}
    <!-- L11: не «готового исправления нет», а следующий шаг: VORDA AI прочитает журнал целиком и проверит план на сборке -->
    <div class="act primary">
      <div class="at"><b>Разобрать журнал с VORDA AI</b></div>
      <button class="btn sm primary fx tight" onclick={() => (onclose?.(), (ui.fix = { slug: crash.slug, fromCrash: true }))}><Icon name="wand" size={14} />Исправить</button>
    </div>
  {/if}

  <div class="foot">
    {#if st[main?.id ?? '']?.s === 'done'}
      <button class="btn primary fx tight" onclick={retry}><Icon name="play" size={16} />Запустить снова</button>
    {/if}
    {#if rest.length}<button class="lnk fx tight" aria-expanded={more} onclick={() => (more = !more)}>{more ? 'Скрыть' : `Ещё способы · ${rest.length}`}</button>{/if}
    {#if floating && main}<button class="lnk fx tight" onclick={() => (onclose?.(), (ui.fix = { slug: crash.slug, fromCrash: true }))}><Icon name="wand" size={14} />Исправить с VORDA AI</button>{/if}
    {#if sent === 'idle'}<button class="lnk fx tight" onclick={send} title="Журнал и разбор вылета уйдут команде VORDA"><Icon name="send" size={14} />Отправить команде</button>
    {:else if sent === 'busy'}<span class="muted">Отправляем…</span>
    {:else}<span class="res {sent === 'done' ? 'done' : 'error'}"><Icon name={sent === 'done' ? 'check' : 'alert'} size={14} />{sentMsg}</span>
      {#if sent === 'error'}<button class="lnk fx tight" onclick={send}>Ещё раз</button>{/if}
    {/if}
  </div>
  {#if more}
    <div class="rest">{#each rest as a (a.id)}{@render action(a, false)}{/each}</div>
  {/if}
</div>

{#snippet action(a: AiAction, primary: boolean)}
  {@const s = st[a.id]?.s ?? 'idle'}
  <div class="act" class:primary>
    <div class="at"><b>{a.title}</b><span>{a.detail}</span></div>
    {#if s === 'idle'}
      <button class="btn {primary ? 'primary' : ''} sm fx tight" onclick={() => (a.kind === 'open_folder' ? run(a) : (st[a.id] = { s: 'confirm' }))}>{a.kind === 'open_folder' ? 'Открыть' : 'Исправить'}</button>
    {:else if s === 'confirm'}
      <span class="cf">{a.undoable ? 'Можно будет отменить.' : 'Отменить нельзя.'}</span>
      <button class="btn sm primary fx tight" onclick={() => run(a)}>Да</button>
      <button class="btn sm fx tight" onclick={() => (st[a.id] = { s: 'idle' })}>Нет</button>
    {:else if s === 'busy'}
      <span class="muted">Делаю…</span>
    {:else}
      <span class="res {s}"><Icon name={s === 'error' ? 'alert' : s === 'undone' ? 'history' : 'check'} size={14} />{st[a.id]?.msg}</span>
      {#if s === 'done' && st[a.id]?.undo}<button class="btn sm ghost fx tight" onclick={() => undo(a)}>Отменить</button>{/if}
    {/if}
  </div>
{/snippet}

<style>
  .cc {
    display: grid;
    gap: 10px;
    padding: 16px;
    border-color: rgba(255, 107, 107, 0.35);
  }
  .floating {
    position: fixed;
    z-index: var(--z-toast);
    right: 20px;
    bottom: 64px;
    width: 420px;
    box-shadow: 0 30px 80px rgba(0, 0, 0, 0.6);
    animation: pop var(--t-panel) var(--ease-in) both;
  }
  .hd {
    display: flex;
    align-items: center;
    gap: 10px;
  }
  .ic {
    display: grid;
    place-items: center;
    width: 32px;
    height: 32px;
    border-radius: var(--r1);
    background: var(--bad-soft);
    color: var(--bad);
    flex: none;
  }
  .who {
    flex: 1;
    font-size: 12.5px;
    color: var(--ink-3);
  }
  .x {
    width: 30px;
    height: 30px;
  }
  h3 {
    font-size: 18px;
    font-weight: 700;
  }
  p {
    font-size: 13px;
    color: var(--ink-2);
  }
  .small {
    font-size: 12px;
  }
  .act {
    display: flex;
    align-items: center;
    gap: 8px;
    flex-wrap: wrap;
    padding: 10px 12px;
    border-radius: var(--r1);
    background: rgba(255, 255, 255, 0.04);
  }
  .act.primary {
    background: var(--ac-soft);
  }
  .at {
    flex: 1 1 200px;
    display: grid;
    min-width: 0;
  }
  .at span {
    font-size: 12px;
    color: var(--ink-3);
  }
  .cf {
    font-size: 12px;
    color: var(--warn);
  }
  .res {
    display: flex;
    gap: 6px;
    align-items: center;
    font-size: 12.5px;
    color: var(--ok);
  }
  .res.error {
    color: #ff9b9b;
  }
  .res.undone {
    color: var(--ink-3);
  }
  .foot {
    display: flex;
    gap: 10px;
    align-items: center;
    flex-wrap: wrap;
  }
  .lnk {
    display: inline-flex;
    gap: 6px;
    align-items: center;
    padding: 4px 6px;
    border-radius: 6px;
    font-size: 13px;
    font-weight: 700;
    color: var(--ac);
  }
  .rest {
    display: grid;
    gap: 6px;
  }
</style>
