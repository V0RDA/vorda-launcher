<script lang="ts">
  // Пульс сборки (docs/features/pulse.md): после игры с лагами — «Игру тормозил мод X (38 % времени кадра)»
  // и советы: выключить / заменить / бустер / память. Смонтирована всегда, сама слушает событие 'pulse'.
  import { onMount } from 'svelte';
  import Icon from '../icons/Icon.svelte';
  import PulseActions from '../components/PulseActions.svelte';
  import { call, on, type PulseStatus } from '../bridge';
  import { app } from '../state/app.svelte';
  import { ui } from '../state/ui.svelte';
  import { router } from '../state/router.svelte';
  import { sfx } from '../sound/audio';

  let slug = $state<string | null>(null);
  let status = $state.raw<PulseStatus | null>(null);

  const pack = $derived(app.library.find((i) => i.slug === slug)?.name ?? 'Сборка');
  const advice = $derived(status?.advice ?? null);
  const c = $derived(advice?.culprit ?? null);
  const title = $derived(
    c
      ? c.role === 'engine'
        ? `Тяжелее всего шёл рендер (${c.name})`
        : `Игру тормозил ${c.role === 'library' ? 'компонент' : 'мод'} ${c.name}`
      : 'Игра тормозила',
  );
  const sub = $derived(
    c
      ? `${c.percent} % времени ${c.where === 'frame' ? 'кадра' : 'тика мира'} · ${c.kindLabel}`
      : advice
        ? `лаги ${Math.round(advice.lagSeconds)} с за сессию`
        : '',
  );

  async function open(s: string) {
    try {
      const st = await call('pulse_status', { slug: s });
      if (!st.card || !st.advice?.laggy) return;
      slug = s;
      status = st;
      sfx('open');
    } catch {
      /* Пульс — подсказка, без него игра не страдает */
    }
  }
  function close(dismiss = true) {
    if (dismiss && slug) void call('pulse_dismiss', { slug }).catch(() => {});
    slug = null;
    status = null;
  }
  function details() {
    const s = slug;
    close(true);
    if (s) router.go({ name: 'instance', slug: s, tab: 'pulse' });
  }
  async function refresh() {
    if (slug) status = await call('pulse_status', { slug }).catch(() => status);
  }

  onMount(() => {
    let off: (() => void) | null = null;
    void on('pulse', (e) => void open(e.slug)).then((u) => (off = u));
    return () => off?.();
  });
</script>

{#if slug && advice}
  <div class="pc panel" role="alertdialog" aria-labelledby="pulse-t" aria-describedby="pulse-d">
    <div class="hd">
      <span class="ic"><Icon name="gauge" size={20} /></span>
      <span class="who">Пульс · {pack}</span>
      <button class="ibtn x" onclick={() => close(true)} aria-label="Скрыть"><Icon name="x" size={16} /></button>
    </div>
    <h3 id="pulse-t" class="disp">{title}</h3>
    {#if sub}<span class="sub mono">{sub}</span>{/if}
    <p id="pulse-d">{advice.explain}</p>
    {#if advice.actions.length}
      <PulseActions slug={slug} {advice} canUndo={status?.canUndo} compact onchange={refresh} />
    {/if}
    <div class="foot">
      <button class="lnk fx tight" onclick={() => (ui.ai(advice.aiPrompt), close(false))}><Icon name="ai" size={14} />Объяснить с VORDA AI</button>
      <button class="lnk fx tight" onclick={details}><Icon name="history" size={14} />Пульс сборки</button>
    </div>
  </div>
{/if}

<style>
  .pc {
    position: fixed;
    z-index: var(--z-toast);
    right: 20px;
    bottom: 64px;
    width: min(420px, calc(100vw - 32px));
    display: grid;
    gap: 8px;
    padding: 16px;
    border-color: rgba(255, 211, 107, 0.3);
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
    background: var(--warn-soft);
    color: var(--warn);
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
  .sub {
    font-size: 13px;
    color: var(--warn);
  }
  p {
    margin: 0;
    font-size: 13.5px;
    line-height: 1.5;
    color: var(--ink-2);
  }
  .foot {
    display: flex;
    gap: 10px;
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
</style>
