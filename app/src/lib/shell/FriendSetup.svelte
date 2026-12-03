<script lang="ts">
  // Сборка друга ставится по приглашению или «Присоединиться» (30.11, владелец: «нет даже экрана загрузки сборки —
  // не понятно, устанавливается или нет»): шаги, процент, текущий мод; можно свернуть — установка идёт дальше.
  import Icon from '../icons/Icon.svelte';
  import { app } from '../state/app.svelte';

  const s = $derived(app.friendSetup!);
  const steps = [
    { id: 'prepare', label: 'Состав сборки' },
    { id: 'install', label: 'Скачиваем и ставим' },
    { id: 'join', label: 'Заходим к другу' },
  ] as const;
  const at = $derived(s.phase === 'error' ? -1 : steps.findIndex((x) => x.id === s.phase));
  const pct = $derived(s.progress === null ? null : Math.round(Math.max(0, Math.min(1, s.progress)) * 100));
  const close = () => (app.friendSetup = null);
  const min = (v: boolean) => app.friendSetup && (app.friendSetup = { ...app.friendSetup, min: v });
</script>

{#if s.min}
  <button class="pill fx" onclick={() => min(false)} aria-label="Развернуть установку сборки друга">
    <Icon name={s.phase === 'error' ? 'alert' : 'download'} size={15} />
    <span>{s.phase === 'error' ? 'Сборка друга: ошибка' : s.phase === 'join' ? `Заходим к ${s.nick}` : `Сборка друга${pct !== null ? ` · ${pct}%` : '…'}`}</span>
  </button>
{:else}
  <div class="fs" role="dialog" aria-labelledby="fs-t" aria-live="polite">
    <div class="head">
      <span class="ic" class:err={s.phase === 'error'}><Icon name={s.phase === 'error' ? 'alert' : s.phase === 'join' ? 'play' : 'download'} size={22} /></span>
      <div class="tt">
        <span class="kick">Сборка {s.nick}</span>
        <h2 id="fs-t">{s.pack}</h2>
      </div>
      {#if s.phase !== 'error'}<button class="ib fx" onclick={() => min(true)} aria-label="Свернуть" title="Свернуть — установка продолжится"><Icon name="down" size={16} /></button>{/if}
      <button class="ib fx" onclick={close} aria-label="Скрыть" title={s.phase === 'error' ? 'Закрыть' : 'Скрыть окно — установка продолжится'}><Icon name="x" size={16} /></button>
    </div>
    <ol class="steps">
      {#each steps as st, i (st.id)}
        <li class:done={at > i} class:now={at === i}><span class="n">{#if at > i}<Icon name="check" size={12} />{:else}{i + 1}{/if}</span>{st.label}</li>
      {/each}
    </ol>
    {#if s.phase === 'error'}
      <p class="errt">{s.detail}</p>
      <div class="acts"><button class="btn glass fx" onclick={close}>Понятно</button></div>
    {:else}
      <div class="bar" class:indet={pct === null || s.phase !== 'install'}><i style:width={pct !== null && s.phase === 'install' ? `${pct}%` : undefined}></i></div>
      <p class="det"><span>{s.detail}</span>{#if pct !== null && s.phase === 'install'}<b class="mono">{pct}%</b>{/if}</p>
      <p class="muted small">Ставим такую же сборку, как у друга, — и сразу заходим к нему в мир. Окно можно свернуть.</p>
    {/if}
  </div>
{/if}

<style>
  .fs {
    position: fixed;
    z-index: 75;
    right: 20px;
    bottom: 20px;
    width: min(380px, calc(100vw - 40px));
    display: grid;
    gap: 12px;
    padding: 16px;
    border-radius: 20px;
    background: rgba(16, 17, 23, 0.98);
    border: 1px solid rgba(255, 255, 255, 0.1);
    box-shadow: 0 24px 60px rgba(0, 0, 0, 0.55);
    animation: fs-in 200ms var(--ease) both;
  }
  @keyframes fs-in {
    from {
      opacity: 0;
      transform: translateY(10px);
    }
  }
  .head {
    display: flex;
    gap: 12px;
    align-items: center;
  }
  .ic {
    display: grid;
    flex: none;
    place-items: center;
    width: 44px;
    height: 44px;
    border-radius: 14px;
    color: var(--ac);
    background: color-mix(in srgb, var(--ac) 16%, transparent);
  }
  .ic.err {
    color: var(--bad, #ff6b6b);
    background: rgba(255, 107, 107, 0.14);
  }
  .tt {
    flex: 1;
    display: grid;
    min-width: 0;
  }
  .kick {
    font-size: 11px;
    font-weight: 800;
    letter-spacing: 0.08em;
    text-transform: uppercase;
    color: var(--ink-2);
  }
  h2 {
    margin: 0;
    font-size: 16px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .ib {
    display: grid;
    place-items: center;
    width: 30px;
    height: 30px;
    border-radius: 9px;
    color: var(--ink-2);
  }
  .ib:hover {
    background: rgba(255, 255, 255, 0.07);
    color: var(--ink);
  }
  .steps {
    display: flex;
    gap: 6px;
    margin: 0;
    padding: 0;
    list-style: none;
    font-size: 11.5px;
    color: var(--ink-2);
  }
  .steps li {
    flex: 1;
    display: flex;
    gap: 6px;
    align-items: center;
    min-width: 0;
  }
  .steps .n {
    display: grid;
    flex: none;
    place-items: center;
    width: 18px;
    height: 18px;
    border-radius: 50%;
    font-size: 10.5px;
    background: rgba(255, 255, 255, 0.07);
  }
  .steps li.now {
    color: var(--ink);
  }
  .steps li.now .n {
    color: #fff;
    background: var(--ac);
  }
  .steps li.done .n {
    color: #0b0b0b;
    background: var(--ok);
  }
  .bar {
    position: relative;
    height: 6px;
    border-radius: 999px;
    overflow: hidden;
    background: rgba(255, 255, 255, 0.07);
  }
  .bar i {
    position: absolute;
    inset: 0 auto 0 0;
    border-radius: inherit;
    background: var(--ac);
    transition: width 300ms var(--ease);
  }
  .bar.indet i {
    width: 35%;
    animation: indet 1.2s var(--ease) infinite;
  }
  @keyframes indet {
    from {
      left: -35%;
    }
    to {
      left: 100%;
    }
  }
  .det {
    display: flex;
    gap: 10px;
    justify-content: space-between;
    margin: 0;
    font-size: 13px;
  }
  .det span {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .errt {
    margin: 0;
    font-size: 13px;
    line-height: 1.45;
  }
  .acts {
    display: flex;
    justify-content: flex-end;
  }
  .small {
    margin: 0;
    font-size: 12px;
  }
  .pill {
    position: fixed;
    z-index: 75;
    right: 20px;
    bottom: 20px;
    display: inline-flex;
    gap: 8px;
    align-items: center;
    padding: 9px 14px;
    border-radius: 999px;
    font-size: 13px;
    color: var(--ink);
    background: rgba(16, 17, 23, 0.96);
    border: 1px solid rgba(255, 255, 255, 0.1);
    box-shadow: 0 14px 34px rgba(0, 0, 0, 0.45);
  }
  @media (prefers-reduced-motion: reduce) {
    .fs,
    .bar.indet i {
      animation: none;
    }
  }
</style>
