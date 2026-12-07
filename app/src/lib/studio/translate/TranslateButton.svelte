<script lang="ts">
  // «Перевести сборку» — кнопка для обычного игрока в карточке сборки (рядом с «Оптимизировать»), отдельно от Студии.
  // Показывается, когда на английском больше 5 % строк (offerTranslate) или перевод уже стоит. Окно: цена, лимит, время →
  // готовое у VORDA + VORDA AI → ресурспак vorda_studio_ru со снимком → «Вернуть как было». Концепт: «Игрок · …» в
  // docs/concepts-07-12/studio-translate.html. Вставка в Instance.svelte — за оркестратором (см. docs/handoff/studio-translate.md).
  import { onDestroy, onMount } from 'svelte';
  import Icon from '$lib/icons/Icon.svelte';
  import { layer } from '$lib/actions/layer';
  import { toasts } from '$lib/state/toasts.svelte';
  import { api } from './api';
  import { lines, minutesText, num, offerTranslate, quotaPlan, runText } from './logic';
  import type { ApplyReport, Quota, RunStatus, Summary } from './types';

  let { slug, name = '', size = 'big' }: { slug: string; name?: string; size?: 'big' | 'sm' } = $props();

  let summary = $state.raw<Summary | null>(null);
  let quota = $state.raw<Quota | null>(null);
  let status = $state.raw<RunStatus | null>(null);
  let result = $state.raw<ApplyReport | null>(null);
  let open = $state(false);
  let phase = $state<'offer' | 'run' | 'apply' | 'done' | 'fail'>('offer');
  let error = $state('');
  let busy = $state(false);
  let poll: ReturnType<typeof setInterval> | null = null;

  const show = $derived(!!summary && (summary.applied || offerTranslate(summary)));
  const plan = $derived(summary ? quotaPlan(summary.english, quota) : null);

  /** Окно — в body: у карточки сборки бывают transform/filter, они ломают position: fixed. */
  function portal(node: HTMLElement) {
    document.body.appendChild(node);
    return { destroy: () => node.remove() };
  }

  async function refresh() {
    summary = await api.summary(slug).catch(() => summary);
  }

  async function openSheet() {
    open = true;
    error = '';
    result = null;
    phase = summary?.applied ? 'done' : 'offer';
    quota = await api.quota().catch(() => null);
    const s = await api.status(slug).catch(() => null);
    if (s?.running) {
      status = s;
      phase = 'run';
      watch();
    }
  }

  function close() {
    if (phase === 'run' || phase === 'apply' || busy) return;
    open = false;
  }

  function watch() {
    poll ??= setInterval(() => void tick(), 700);
  }

  async function tick() {
    const s = await api.status(slug).catch(() => null);
    if (!s) return;
    status = s;
    if (s.running) return;
    if (poll) clearInterval(poll);
    poll = null;
    if (s.error && !s.cache && !s.ai) {
      error = s.error;
      phase = 'fail';
      return;
    }
    await install();
  }

  async function start() {
    busy = true;
    error = '';
    try {
      await api.run(slug, { ai: true });
      status = await api.status(slug);
      phase = 'run';
      watch();
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
      phase = 'fail';
    } finally {
      busy = false;
    }
  }

  async function install() {
    phase = 'apply';
    try {
      result = await api.apply(slug);
      phase = 'done';
      await refresh();
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
      phase = 'fail';
    }
  }

  async function undo() {
    busy = true;
    try {
      await api.undo(slug);
      toasts.ok('Вернули как было', 'Сборка снова на английском — как до перевода.');
      open = false;
      await refresh();
    } catch (e) {
      toasts.error('Не удалось откатить', e instanceof Error ? e.message : String(e));
    } finally {
      busy = false;
    }
  }

  onMount(() => void refresh());
  onDestroy(() => poll && clearInterval(poll));
</script>

{#if show && summary}
  <button
    class={['btn fx', size]}
    onclick={openSheet}
    title={summary.applied ? 'Перевод стоит — можно обновить или вернуть как было' : `${num(summary.english)} строк на английском — VORDA переведёт на русский`}
  >
    <Icon name="translate" />{summary.applied ? 'Перевод' : 'Перевести сборку'}
  </button>
{/if}

{#if open && summary}
  <div use:portal>
    <div class="veil" onpointerdown={close} aria-hidden="true"></div>
    <div class="tsheet panel" role="dialog" aria-modal="true" aria-labelledby="ts-t" use:layer={{ close, modal: true, canDismiss: () => phase !== 'run' && phase !== 'apply' && !busy }}>
      <div class="hd">
        <span class="ic"><Icon name="translate" size={22} /></span>
        <div>
          <div class="lbl">Перевести сборку</div>
          <h2 id="ts-t" class="disp">{name || slug}</h2>
        </div>
        <button class="ibtn" onclick={close} aria-label="Закрыть" disabled={phase === 'run' || phase === 'apply'}><Icon name="x" size={18} /></button>
      </div>

      {#if phase === 'offer'}
        <p class="lead">
          На английском <b>{lines(summary.english)}</b> — {summary.percentEnglish}% сборки. Сначала берём готовый перевод у VORDA (его уже сделали для других игроков), остальное переводит VORDA AI.
        </p>
        <div class="facts">
          <div><span class="lbl">Цена</span><b class="okc">{quota?.price.text ?? 'Бесплатно'}</b></div>
          <div><span class="lbl">Лимит</span><b>{quota?.daily ? `${num(quota.daily)} строк в сутки` : 'по аккаунту'}</b>{#if quota?.daily}<small class="muted">осталось {num(quota.remaining)}</small>{/if}</div>
          <div><span class="lbl">Время</span><b>{minutesText(summary.minutes)}</b><small class="muted">можно играть в другую сборку</small></div>
        </div>
        {#if plan?.later}<p class="note warnc">{plan.text}{#if quota && !quota.plus && quota.plusDaily} С Plus — {num(quota.plusDaily)} в сутки.{/if}</p>{/if}
        {#if quota && !quota.signedIn}<p class="note warnc">Нужен вход в аккаунт VORDA — перевод идёт через сайт.</p>{/if}
        <ul class="how muted">
          <li>Файлы модов не меняются: перевод ставится отдельным ресурспаком и включается сам.</li>
          <li>Перед этим — снимок «Машины времени». Вернуть как было — одна кнопка.</li>
          <li>Коды цвета и подстановки (§, %s, {'{0}'}) проверяются — сломанную строку оставим на английском.</li>
        </ul>
        <div class="btns">
          <button class="btn big primary fx" disabled={busy || (quota !== null && !quota.signedIn)} onclick={start} data-autofocus><Icon name="translate" />Перевести</button>
          <button class="btn big ghost fx" onclick={close}>Не сейчас</button>
        </div>
      {:else if phase === 'run' || phase === 'apply'}
        <div class="prog">
          <div class="bar2"><i style="width:{phase === 'apply' ? 100 : status && status.total ? Math.max(3, (status.done / status.total) * 100) : 3}%"></i></div>
          <p>{phase === 'apply' ? 'Ставлю перевод в сборку…' : status ? runText(status) : 'Начинаю…'}</p>
          {#if phase === 'run'}<button class="btn sm ghost fx" onclick={() => api.cancel(slug)}><Icon name="stop" size={14} />Остановить — поставлю то, что успели</button>{/if}
        </div>
      {:else if phase === 'done'}
        <div class="was"><Icon name="check" size={18} /><span>{result ? `Готово: ${lines(result.lines)} на русском. Включится при следующем запуске.` : 'Перевод стоит в сборке.'}</span></div>
        {#if status?.stopped}<p class="note warnc">{status.stopped}</p>{:else if status?.failed}<p class="note muted">{num(status.failed)} строк не прошли проверку кодов — оставили на английском.</p>{/if}
        {#if summary.english && summary.english !== status?.failed}<p class="note muted">Ещё на английском: {lines(summary.english)}. Можно перевести позже — готовое не потеряется.</p>{/if}
        <div class="btns">
          <button class="btn big primary fx" onclick={() => (open = false)} data-autofocus>Готово</button>
          {#if summary.english}<button class="btn big fx" disabled={busy} onclick={start}><Icon name="refresh" />Перевести остальное</button>{/if}
          <button class="btn big ghost fx" disabled={busy} onclick={undo}><Icon name="undo" />Вернуть как было</button>
        </div>
      {:else}
        <div class="fail"><Icon name="alert" size={18} /><span>{error || 'Не получилось.'}</span></div>
        <div class="btns">
          <button class="btn big fx" onclick={start} disabled={busy}><Icon name="refresh" />Попробовать снова</button>
          <button class="btn big ghost fx" onclick={() => (open = false)}>Закрыть</button>
        </div>
      {/if}
    </div>
  </div>
{/if}

<style>
  .veil {
    position: fixed;
    inset: 0;
    z-index: var(--z-modal);
    background: rgba(3, 4, 6, 0.72);
    animation: fadeIn var(--t-el) both;
  }
  .tsheet {
    position: fixed;
    z-index: calc(var(--z-modal) + 1);
    top: 50%;
    left: 50%;
    width: min(600px, calc(100vw - 32px));
    max-height: calc(100vh - 64px);
    overflow: auto;
    transform: translate(-50%, -50%);
    display: grid;
    gap: 16px;
    padding: 22px;
    box-shadow: 0 40px 100px rgba(0, 0, 0, 0.7);
    animation: tsIn var(--t-panel) var(--ease-in) both;
  }
  @keyframes tsIn {
    from {
      opacity: 0;
      transform: translate(-50%, calc(-50% + 16px)) scale(0.98);
    }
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
  .lead {
    font-size: 14px;
    line-height: 1.5;
    color: var(--ink-2);
  }
  .facts {
    display: grid;
    grid-template-columns: repeat(3, 1fr);
    gap: 8px;
  }
  .facts > div {
    display: grid;
    gap: 4px;
    padding: 12px;
    border-radius: var(--r2);
    background: var(--fill);
  }
  .facts b {
    font-size: 15px;
  }
  .facts small {
    font-size: 11.5px;
  }
  .okc {
    color: var(--ok);
  }
  .warnc {
    color: var(--warn);
  }
  .note {
    font-size: 13px;
    line-height: 1.45;
  }
  .how {
    display: grid;
    gap: 6px;
    padding-left: 18px;
    font-size: 13px;
    line-height: 1.45;
  }
  .btns {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
  }
  .prog {
    display: grid;
    gap: 12px;
    padding: 6px 0;
  }
  .bar2 {
    height: 10px;
    border-radius: 99px;
    background: var(--fill-2);
    overflow: hidden;
  }
  .bar2 i {
    display: block;
    height: 100%;
    background: linear-gradient(90deg, var(--ac), #b79cff);
    transition: width 0.5s var(--ease);
  }
  .was,
  .fail {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 10px 12px;
    border-radius: var(--r1);
    font-size: 13px;
    font-weight: 700;
  }
  .was {
    background: var(--ok-soft);
    color: var(--ok);
  }
  .fail {
    background: var(--bad-soft);
    color: var(--bad);
  }
  @media (prefers-reduced-motion: reduce) {
    .bar2 i {
      transition: none;
    }
  }
  @media (max-width: 560px) {
    .facts {
      grid-template-columns: 1fr;
    }
  }
</style>
