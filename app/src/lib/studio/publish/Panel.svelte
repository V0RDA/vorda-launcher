<script lang="ts">
  // Студия: publish — «Проверка и выпуск» (концепт docs/concepts-07-12/studio-publish.html, вариант A «Путь к выпуску»).
  // Слева шаги и открытый раздел, справа готовность и пробный запуск. Этап 2 (флаг VITE_VORDA_STUDIO_CATALOG):
  // вкладка «Кабинет автора», значок «Проверено VORDA», заявка в каталог.
  import { onMount } from 'svelte';
  import Icon from '$lib/icons/Icon.svelte';
  import { call, on, isTauri } from '$lib/bridge';
  import { toasts } from '$lib/state/toasts.svelte';
  import type { StudioPanelProps } from '../modules';
  import { api } from './api';
  import type { Diagnosis, Overview } from './types';
  import { badgeText, bytes, steps as buildSteps, trialFor, trialText, counts, type Step } from './logic';
  import FirstRunSection from './FirstRunSection.svelte';
  import CheckSection from './CheckSection.svelte';
  import VersionSection from './VersionSection.svelte';
  import ReleaseSection from './ReleaseSection.svelte';
  import { CATALOG_ON, loadCabinet } from './flag';
  import { duoRole, onDuoChanged } from '../duo/hook';
  import './ui.css';

  let { slug, pack }: StudioPanelProps = $props();

  let o = $state<Overview | null>(null);
  let diag = $state<Diagnosis | null>(null);
  let loadError = $state('');
  let diagBusy = $state(false);
  let open = $state<Step['id'] | 'cabinet'>('check');
  let trial = $state<'idle' | 'running' | 'saving'>('idle');
  let trialSince = 0;
  let sawGame = false;
  // Студия вдвоём: гость правит тексты и «Первое впечатление», выпускает только хозяин; rev — перечитать разделы после правки друга
  let guest = $state(false);
  let rev = $state(0);

  const list = $derived(o ? buildSteps(o, diag, CATALOG_ON) : []);
  const done = $derived(list.filter((s) => s.state === 'done').length);
  const badge = $derived(o && CATALOG_ON ? badgeText(o.badge, o) : null);
  const lastTrial = $derived(o ? trialFor(o.state.trials, o.fingerprint) : null);
  const c = $derived(counts(diag));

  async function load() {
    try {
      o = await api.overview(slug);
      guest = duoRole(slug) === 'guest';
      loadError = '';
    } catch (e) {
      loadError = (e as Error).message;
    }
  }

  async function diagnose() {
    diagBusy = true;
    try {
      diag = await api.diagnose(slug);
    } catch (e) {
      toasts.error('Проверка не удалась', (e as Error).message);
    } finally {
      diagBusy = false;
    }
  }

  async function refresh() {
    await load();
    await diagnose();
  }

  async function startTrial() {
    trialSince = Date.now();
    sawGame = false;
    trial = 'running';
    if (!isTauri) {
      // Превью: «игра» идёт 2 секунды
      setTimeout(finishTrial, 2000);
      return;
    }
    try {
      await call('launch', { slug, world: null });
    } catch (e) {
      trial = 'idle';
      toasts.error('Не удалось запустить игру', (e as Error).message);
    }
  }

  async function finishTrial() {
    if (trial !== 'running') return;
    trial = 'saving';
    try {
      const t = await api.trialFinish(slug, trialSince);
      if (t.crashed || !t.reachedMenu) toasts.error('Пробный запуск: проблема', trialText(t));
      else toasts.ok('Пробный запуск прошёл', trialText(t));
      await load();
    } catch (e) {
      toasts.error('Итог пробного запуска не записан', (e as Error).message);
    } finally {
      trial = 'idle';
    }
  }

  onMount(() => {
    let off: (() => void) | null = null;
    let alive = true;
    void refresh();
    const offDuo = onDuoChanged(slug, 'publish', () => void load().then(() => rev++));
    void on('game-state', (g) => {
      if (trial !== 'running') return;
      if ((g.state === 'preparing' || g.state === 'running') && g.slug === slug) sawGame = true;
      if (g.state === 'crashed' && g.slug === slug) void finishTrial();
      else if (g.state === 'idle' && sawGame) void finishTrial();
    }).then((u) => (alive ? (off = u) : u()));
    return () => {
      alive = false;
      off?.();
      offDuo();
    };
  });

  const icon = (s: Step['state']) => (s === 'done' ? 'check' : s === 'locked' ? 'lock' : null);
</script>

<div class="pub">
  {#if loadError}
    <div class="card pad"><p class="err">{loadError}</p><button class="btn sm" onclick={load}>Повторить</button></div>
  {:else if !o}
    <p class="muted small" style="padding:24px">Собираю опись сборки…</p>
  {:else}
    <div class="grid">
      <div class="stack">
        {#if loadCabinet && !guest}
          <div class="tabs seg" role="group" aria-label="Раздел">
            <button aria-pressed={open !== 'cabinet'} onclick={() => (open = 'check')}>Путь к выпуску</button>
            <button aria-pressed={open === 'cabinet'} onclick={() => (open = 'cabinet')}>Кабинет автора</button>
          </div>
        {/if}

        {#if open === 'cabinet' && loadCabinet && !guest}
          {#await loadCabinet() then m}<m.default {slug} />{/await}
        {:else}
          <div class="card">
            <div class="hd">
              <h3>Путь к выпуску</h3>
              <span class="grow"></span>
              <span class="tag gold">версия {o.state.versionDraft || o.lastRelease?.version || 'не выпускалась'}{o.lastRelease && o.lastRelease.fingerprint !== o.fingerprint ? ' · есть изменения' : ''}</span>
            </div>
            {#each list as s, i (s.id)}
              <div class="step {s.state}" class:open={open === s.id}>
                <button class="sh" onclick={() => (open = s.id)} aria-expanded={open === s.id}>
                  <span class="n">{#if icon(s.state)}<Icon name={icon(s.state)!} size={15} />{:else}{i + 1}{/if}</span>
                  <span class="tx"><b>{s.title}</b><small>{s.text}</small></span>
                  <Icon name={open === s.id ? 'up' : 'down'} size={16} />
                </button>
                {#if open === s.id}
                  <div class="sb">
                    {#key rev}
                    {#if s.id === 'first'}
                      <FirstRunSection {slug} {o} onchange={load} />
                    {:else if s.id === 'check'}
                      <CheckSection {diag} busy={diagBusy} onrun={diagnose} onexport={() => (open = 'release')} />
                    {:else if s.id === 'version'}
                      <VersionSection {slug} {o} {guest} onchange={refresh} />
                    {:else}
                      <ReleaseSection {slug} {o} {guest} locked={s.state === 'locked'} cfOnly={diag?.findings.find((f) => f.kind === 'curseforge-only')?.mods ?? []} />
                    {/if}
                    {/key}
                  </div>
                {/if}
              </div>
            {/each}
          </div>
        {/if}
      </div>

      <aside class="stack">
        <div class="card pad side-card">
          <span class="lbl">Готовность</span>
          <div class="row" style="justify-content:space-between"><span class="big-n">{done} / {list.length}</span><span class="muted small">шага готово</span></div>
          <div class="bar"><i style="width:{(done / Math.max(1, list.length)) * 100}%"></i></div>
          {#if badge}
            <div class="badge" class:dim={o.badge !== 'verified'}>
              <span class="seal">V</span>
              <span><b>{badge.title}</b><small>{badge.text}</small></span>
            </div>
          {/if}
        </div>

        <div class="card pad side-card">
          <span class="lbl">Пробный запуск</span>
          <p class="small muted">Лаунчер запустит сборку как у игрока. Дойди до главного меню и закрой игру — Студия прочитает журнал и запишет, дошла ли игра до меню и не было ли вылета.</p>
          <button class="btn primary big" disabled={trial !== 'idle' || c.fatal > 0} onclick={startTrial}>
            <Icon name="play" size={16} />{trial === 'running' ? 'Игра идёт…' : trial === 'saving' ? 'Записываю итог…' : 'Пробный запуск'}
          </button>
          {#if c.fatal > 0}<p class="small muted">Сначала исправь ошибки проверки — с ними игра не запустится.</p>{/if}
          <dl class="kv small">
            <dt>Эта версия</dt><dd>{trialText(lastTrial)}</dd>
            {#if lastTrial?.renderer}<dt>Видеокарта</dt><dd>{lastTrial.renderer}</dd>{/if}
            <dt>Лаунчер</dt><dd>{o.launcher}</dd>
          </dl>
          <p class="small muted">Это проверка на твоём ПК{CATALOG_ON ? '. «Проверено VORDA» ставит команда после прогона на своём стенде.' : ': у игроков с другой видеокартой и памятью итог может отличаться.'}</p>
        </div>

        <div class="card pad side-card">
          <span class="lbl">Сборка</span>
          <dl class="kv small">
            <dt>Игра</dt><dd>{pack.loader} {o.loaderVersion} · Minecraft {o.minecraft}</dd>
            <dt>Моды</dt><dd>{o.mods} · {bytes(o.modsBytes)}</dd>
            <dt>Конфиги и прочее</dt><dd>{o.files} файлов · {bytes(o.filesBytes)}</dd>
            <dt>Отпечаток</dt><dd class="mono">{o.fingerprint}</dd>
          </dl>
          <button class="btn sm ghost" onclick={refresh} disabled={diagBusy}><Icon name="refresh" size={14} />Пересчитать</button>
        </div>
      </aside>
    </div>
  {/if}
</div>

<style>
  .grid {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 320px;
    gap: 14px;
    align-items: start;
  }
  .tabs {
    justify-self: start;
  }
  .step {
    border-top: 1px solid var(--line);
  }
  .sh {
    width: 100%;
    display: grid;
    grid-template-columns: 34px minmax(0, 1fr) auto;
    gap: 12px;
    align-items: center;
    padding: 13px 16px;
    text-align: left;
    color: var(--ink);
  }
  .sh:hover {
    background: rgba(255, 255, 255, 0.025);
  }
  .n {
    width: 34px;
    height: 34px;
    border-radius: 11px;
    display: grid;
    place-items: center;
    font-weight: 800;
    font-size: 14px;
    background: var(--fill);
  }
  .step.done .n {
    background: var(--ok-soft);
    color: var(--ok);
  }
  .step.current .n {
    background: var(--gold);
    color: #140f02;
  }
  .step.locked .n {
    color: var(--ink-4);
  }
  .tx {
    display: grid;
    gap: 3px;
    min-width: 0;
  }
  .tx b {
    font-size: 14.5px;
  }
  .tx small {
    color: var(--ink-3);
    font-size: 12.5px;
    line-height: 1.4;
  }
  .sb {
    padding: 0 16px 16px 62px;
  }
  .side-card {
    display: grid;
    gap: 10px;
    padding-top: 14px;
  }
  .bar {
    height: 6px;
    border-radius: 99px;
    background: var(--fill-2);
    overflow: hidden;
  }
  .bar i {
    display: block;
    height: 100%;
    border-radius: inherit;
    background: linear-gradient(90deg, var(--gold), var(--ac));
    transition: width 0.4s cubic-bezier(0.2, 0.8, 0.2, 1);
  }
  .badge {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 8px 12px 8px 8px;
    border-radius: 14px;
    background: linear-gradient(135deg, rgba(255, 196, 77, 0.16), rgba(242, 163, 108, 0.08));
    box-shadow: inset 0 0 0 1px var(--gold-line);
  }
  .badge .seal {
    flex: none;
    width: 34px;
    height: 34px;
    border-radius: 10px;
    background: var(--gold);
    color: #140f02;
    display: grid;
    place-items: center;
    font-weight: 900;
  }
  .badge b {
    display: block;
    font-size: 13px;
  }
  .badge small {
    display: block;
    font-size: 11.5px;
    color: var(--ink-2);
    line-height: 1.35;
  }
  .badge.dim {
    background: var(--fill);
    box-shadow: inset 0 0 0 1px var(--line-2);
  }
  .badge.dim .seal {
    background: var(--fill-3);
    color: var(--ink-3);
  }
  .mono {
    font-family: var(--f-mono, ui-monospace, monospace);
  }
  /* у шага убираем отступ под номер, когда Студия уже ~1366 окна: тексту и спискам нужна ширина */
  @container pub (max-width: 1080px) {
    .sb {
      padding-left: 16px;
    }
  }
  @container pub (max-width: 860px) {
    .grid {
      grid-template-columns: minmax(0, 1fr);
    }
  }
</style>
