<script lang="ts">
  // FPS-бустер у сборки (docs/handoff/boost-max.md): профиль под этот ПК, что бустер поменял (по-русски), откат в один клик,
  // «было → стало» и честный замер — два запуска в один мир, камера делает круг на одном месте.
  import Icon from '../icons/Icon.svelte';
  import { call, type BoostStatus } from '../bridge';
  import { benchLine, boostGain, boostLine, measureNote } from '../logic/boost';
  import { toasts } from '../state/toasts.svelte';
  import { router } from '../state/router.svelte';
  import { app } from '../state/app.svelte';

  let { slug }: { slug: string } = $props();
  let st = $state<BoostStatus | null>(null);
  let busy = $state(false);
  const load = (s: string) => call('boost_status', { slug: s }).then((x) => { if (s === slug) st = x; }).catch(() => {});
  $effect(() => {
    const s = slug;
    st = null;
    void load(s);
  });
  // Игра закрылась — замер, откат или честный замер могли поменять состояние
  $effect(() => {
    if (app.game.state === 'idle' && st) void load(slug);
  });
  const gain = $derived(st ? boostGain(st.report) : null);
  const note = $derived(st ? measureNote(st.report) : null);
  const bench = $derived(st ? benchLine(st) : null);
  const changes = $derived(st?.changes ?? []);

  async function setPack(v: 'inherit' | 'on' | 'off') {
    busy = true;
    try {
      const r = await call('boost_set', { slug, on: v === 'inherit' ? null : v === 'on' });
      if ('state' in r) st = r;
    } catch (e) {
      toasts.error('Не получилось', (e as Error).message);
    } finally {
      busy = false;
    }
  }

  async function undo() {
    busy = true;
    try {
      const r = await call('boost_undo', { slug });
      st = r.status;
      toasts.ok('Вернули как было', r.restored.join(' '));
    } catch (e) {
      toasts.error('Не получилось', (e as Error).message);
    } finally {
      busy = false;
    }
  }

  async function measure() {
    busy = true;
    try {
      await app.boostBench(slug, st?.latestWorld ?? null);
    } finally {
      busy = false;
      void load(slug);
    }
  }

  async function cancelBench() {
    busy = true;
    try {
      await call('boost_bench_cancel', { slug });
      await load(slug);
    } catch (e) {
      toasts.error('Не получилось', (e as Error).message);
    } finally {
      busy = false;
    }
  }
</script>

<section class="panel box bc" class:on={st?.enabled}>
  <div class="hd">
    <span class="ic"><Icon name="bolt" size={18} /></span>
    <div class="ht">
      <h2 class="lbl">FPS-бустер</h2>
      {#if st}<p>{boostLine(st)}</p>{:else}<p class="muted">Узнаём, что с бустером…</p>{/if}
      {#if st?.pc}<p class="pc">{st.pc.summary}</p>{/if}
    </div>
  </div>

  {#if st}
    {#if !st.enabled && st.state !== 'disabled'}
      {#if st.preview?.length}
        <div class="plan">
          <span class="sub">Что сделаем на этом ПК</span>
          <ul>{#each st.preview as p (p)}<li>{p}</li>{/each}</ul>
        </div>
      {/if}
      <button class="btn primary fx go" disabled={busy} onclick={() => setPack('on')}><Icon name="bolt" size={16} />Ускорить мою игру</button>
      <p class="muted small">Сама сборка не меняется. Стало хуже или вылетела — бустер выключится сам; вернуть как было — одна кнопка.</p>
    {/if}

    <div class="seg" role="radiogroup" aria-label="FPS-бустер для сборки">
      {#each [['inherit', `Как везде · ${st.global ? 'вкл' : 'выкл'}`], ['on', 'Включён'], ['off', 'Выключен']] as [k, l] (k)}
        <button class="chip fx tight" role="radio" aria-checked={st.pack === k} class:on={st.pack === k} disabled={busy} onclick={() => setPack(k as 'inherit' | 'on' | 'off')}>{l}</button>
      {/each}
    </div>

    {#if st.state === 'disabled'}
      <div class="warn" role="status">
        <Icon name="info" size={16} />
        <span>{st.reason === 'crash' ? 'С бустером игра вылетела.' : st.reason === 'stuck' ? 'С бустером игра зависла на загрузке.' : 'С бустером стало медленнее.'} Мы его выключили — сборка как у автора.</span>
        <button class="btn sm fx tight" disabled={busy} onclick={() => setPack('on')}>Попробовать снова</button>
      </div>
    {/if}

    {#if bench}
      <div class="bench" role="status">
        <Icon name="info" size={16} />
        <span>{bench}</span>
        {#if app.game.state === 'idle' || app.game.state === 'crashed'}
          <button class="btn sm fx tight" disabled={busy} onclick={cancelBench}>Отменить</button>
        {/if}
      </div>
    {/if}

    {#if gain}
      <div class="gain" class:bad={gain.pct < 0 && !gain.capped}>
        <div class="nums">
          <span class="was"><small>было</small><b class="mono">{gain.before}</b></span>
          <Icon name="next" size={18} />
          <span class="now"><small>стало</small><b class="mono">{gain.after}</b></span>
          <span class="fps">FPS</span>
        </div>
        <span class="pct mono">{gain.pct > 0 ? '+' : ''}{gain.pct} %</span>
        <span class="low">В тяжёлые моменты: {gain.low1[0]} → {gain.low1[1]} FPS</span>
        {#if note}<span class="low">{note}</span>{/if}
      </div>
    {:else if note}
      <p class="muted small">{note}</p>
    {/if}

    {#if st.enabled && !st.bench}
      {#if st.benchAvailable}
        <button class="btn fx tight" disabled={busy || (app.game.state !== 'idle' && app.game.state !== 'crashed')} onclick={measure}>
          <Icon name="bolt" size={15} />{st.report.kind === 'bench' ? 'Замерить честно ещё раз' : 'Замерить честно'}
        </button>
        <p class="muted small">Два запуска в {st.latestWorld ? `мир «${st.latestWorld}»` : 'последний мир'}: без бустера и с ним. Около минуты, игра закроется сама.</p>
      {:else if st.latestWorld === null}
        <p class="muted small">Для честного замера нужен мир: зайди в сборку и создай его.</p>
      {/if}
    {/if}

    {#if changes.length}
      <div class="plan">
        <span class="sub">Что бустер поменял</span>
        <ul class="ch">{#each changes as c (c.title)}<li><b>{c.title}</b>{c.text ? ` — ${c.text}` : ''}</li>{/each}</ul>
        <button class="btn sm fx tight undo" disabled={busy || app.game.state === 'running'} onclick={undo}>Вернуть как было</button>
      </div>
    {/if}
    {#if st.skipped.length}
      <p class="muted small">Не поставили (уже есть в сборке или не подходят): {st.skipped.join(', ')}.</p>
    {/if}

    {#if st.advice?.length}
      <details class="adv">
        <summary>Советы для этого ПК · {st.advice.length}</summary>
        <ul>{#each st.advice as a (a.id)}<li>{a.text}</li>{/each}</ul>
        <p class="muted small">Это только подсказки: настройки Windows и драйверов лаунчер не меняет.</p>
      </details>
    {/if}

    {#if !st.global && st.pack === 'inherit'}
      <button class="lnk" onclick={() => router.go({ name: 'settings', group: 'game' })}>Включить во всех сборках — в настройках</button>
    {/if}
  {/if}
</section>

<style>
  .bc {
    display: grid;
    gap: 12px;
    /* 29.11 (скриншот владельца: кнопки «уехали» к краю): отступ .box страницы сборки — стиль Instance.svelte,
       на компонент он не действует, поэтому свой */
    padding: 16px;
    /* в сетке настроек карточка растягивается по высоте соседей: строки держим сверху, а не размазываем */
    align-content: start;
  }
  .bc.on {
    border-color: rgba(255, 196, 77, 0.28);
  }
  .hd {
    display: flex;
    gap: 12px;
    align-items: flex-start;
  }
  .ic {
    display: grid;
    place-items: center;
    flex: none;
    width: 36px;
    height: 36px;
    border-radius: 11px;
    background: rgba(255, 196, 77, 0.12);
    color: #ffc44d;
  }
  .ht {
    display: grid;
    gap: 3px;
  }
  .ht p {
    font-size: 13px;
    color: var(--ink-2);
    line-height: 1.45;
  }
  .seg {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
  .warn {
    display: flex;
    gap: 10px;
    align-items: center;
    padding: 10px 12px;
    border-radius: 12px;
    background: var(--warn-soft);
    color: var(--warn);
    font-size: 13px;
  }
  .warn span {
    flex: 1;
  }
  .gain {
    display: grid;
    grid-template-columns: 1fr auto;
    gap: 4px 12px;
    align-items: center;
    padding: 12px 14px;
    border-radius: 14px;
    background: rgba(46, 211, 167, 0.07);
    border: 1px solid rgba(46, 211, 167, 0.25);
  }
  .gain.bad {
    background: var(--warn-soft);
    border-color: transparent;
  }
  .nums {
    display: flex;
    align-items: flex-end;
    gap: 10px;
    color: var(--ink-3);
  }
  .nums > :global(svg) {
    margin-bottom: 6px;
  }
  .was,
  .now {
    display: grid;
    line-height: 1;
  }
  .nums small {
    font-size: 11px;
    margin-bottom: 4px;
  }
  .was b {
    font-size: 22px;
    color: var(--ink-2);
  }
  .now b {
    font-size: 30px;
    color: #fff;
  }
  .fps {
    margin-bottom: 4px;
    font-size: 12px;
    font-weight: 800;
  }
  .pct {
    font-size: 20px;
    font-weight: 800;
    color: #2ed3a7;
  }
  .bad .pct {
    color: var(--warn);
  }
  .low {
    grid-column: 1 / -1;
    font-size: 12px;
    color: var(--ink-3);
  }
  .pc {
    font-size: 12px;
    color: var(--ink-3);
  }
  .plan {
    display: grid;
    gap: 6px;
  }
  .sub {
    font-size: 11.5px;
    font-weight: 800;
    letter-spacing: 0.04em;
    text-transform: uppercase;
    color: var(--ink-3);
  }
  .plan ul,
  .adv ul {
    display: grid;
    gap: 4px;
    margin: 0;
    padding-left: 18px;
    font-size: 13px;
    color: var(--ink-2);
    line-height: 1.4;
  }
  .ch b {
    color: #fff;
    font-weight: 700;
  }
  .go {
    justify-self: start;
    gap: 8px;
  }
  .undo {
    justify-self: start;
  }
  .bench {
    display: flex;
    gap: 10px;
    align-items: center;
    padding: 10px 12px;
    border-radius: 12px;
    background: rgba(255, 196, 77, 0.1);
    color: #ffc44d;
    font-size: 13px;
  }
  .bench span {
    flex: 1;
  }
  .adv summary {
    cursor: pointer;
    font-size: 12.5px;
    font-weight: 700;
    color: var(--ink-2);
  }
  .adv[open] summary {
    margin-bottom: 8px;
  }
  .lnk {
    justify-self: start;
    font-size: 12.5px;
    font-weight: 700;
    color: var(--ac);
  }
</style>
