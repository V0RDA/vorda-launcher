<script lang="ts">
  // FPS-бустер у сборки: как в общих / включён / выключен, что с ним сейчас, «было → стало» и почему выключился сам.
  import Icon from '../icons/Icon.svelte';
  import { call, type BoostStatus } from '../bridge';
  import { boostGain, boostLine } from '../logic/boost';
  import { toasts } from '../state/toasts.svelte';
  import { router } from '../state/router.svelte';

  let { slug }: { slug: string } = $props();
  let st = $state<BoostStatus | null>(null);
  let busy = $state(false);
  $effect(() => {
    const s = slug;
    st = null;
    void call('boost_status', { slug: s }).then((x) => (st = x)).catch(() => {});
  });
  const gain = $derived(st ? boostGain(st.report) : null);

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
</script>

<section class="panel box bc" class:on={st?.enabled}>
  <div class="hd">
    <span class="ic"><Icon name="bolt" size={18} /></span>
    <div class="ht">
      <h2 class="lbl">FPS-бустер</h2>
      {#if st}<p>{boostLine(st)}</p>{:else}<p class="muted">Узнаём, что с бустером…</p>{/if}
    </div>
  </div>

  {#if st}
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

    {#if gain}
      <div class="gain" class:bad={gain.pct < 0}>
        <div class="nums">
          <span class="was"><small>было</small><b class="mono">{gain.before}</b></span>
          <Icon name="next" size={18} />
          <span class="now"><small>стало</small><b class="mono">{gain.after}</b></span>
          <span class="fps">FPS</span>
        </div>
        <span class="pct mono">{gain.pct > 0 ? '+' : ''}{gain.pct} %</span>
        <span class="low">В тяжёлые моменты: {gain.low1[0]} → {gain.low1[1]} FPS · замер первых 2 минут в мире</span>
      </div>
    {/if}

    {#if st.mods.length}
      <div class="mods" aria-label="Моды бустера">{#each st.mods as m (m)}<span class="tag">{m}</span>{/each}</div>
    {/if}
    {#if st.skipped.length}
      <p class="muted small">Не поставили (уже есть в сборке или не подходят): {st.skipped.join(', ')}.</p>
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
  .mods {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
  .lnk {
    justify-self: start;
    font-size: 12.5px;
    font-weight: 700;
    color: var(--ac);
  }
</style>
