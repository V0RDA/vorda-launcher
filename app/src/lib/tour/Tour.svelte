<script lang="ts">
  // Обучение новичка: вопрос «Показать, где что?», затем шаги по разделам — элемент обведён рамкой, остальное
  // притушено, рядом карточка с пояснением. Клавиши: → / Enter — дальше, ← — назад, Esc — закончить.
  import { onMount } from 'svelte';
  import Icon from '../icons/Icon.svelte';
  import { layer } from '../actions/layer';
  import { go, router } from '../state/router.svelte';
  import { perf } from '../state/perf.svelte';
  import { app } from '../state/app.svelte';
  import { sfx } from '../sound/audio';
  import { tour } from './state.svelte';
  import { TOUR_STEPS, placeCard, visibleEnough, type Box, type TourStep, type TourTarget } from './steps';

  const PAD = 6;
  const step = $derived(tour.step === null ? null : TOUR_STEPS[tour.step]);
  let box = $state<Box | null>(null);
  let searching = $state(false);
  let cw = $state(380);
  let ch = $state(180);
  let vw = $state(typeof window === 'undefined' ? 1280 : window.innerWidth);
  let vh = $state(typeof window === 'undefined' ? 800 : window.innerHeight);
  let target: HTMLElement | null = null;
  // рамка с отступом, но не за краем окна (широкие элементы — во всю строку)
  const hole = $derived.by(() => {
    if (!box) return null;
    const x = Math.max(2, box.x - PAD);
    const y = Math.max(2, box.y - PAD);
    return { x, y, w: Math.min(vw - 2, box.x + box.w + PAD) - x, h: Math.min(vh - 2, box.y + box.h + PAD) - y };
  });
  const pos = $derived(placeCard(hole, { w: cw, h: ch }, { w: vw, h: vh }));

  function find(t: TourTarget): HTMLElement | null {
    const pool = [...document.querySelectorAll<HTMLElement>(t.css ?? 'button, a, [role="button"], [role="tab"]')];
    const low = (s: string) => s.trim().toLowerCase();
    return (
      pool.find((el) => {
        if (el.closest('.tour')) return false;
        if (t.text && !low(el.innerText || '').startsWith(low(t.text))) return false;
        if (t.aria && !(el.getAttribute('aria-label') || '').startsWith(t.aria)) return false;
        const r = el.getBoundingClientRect();
        return r.width > 0 && r.height > 0;
      }) ?? null
    );
  }
  const locate = (s: TourStep) => s.targets.map(find).find((el) => el !== null) ?? null;

  function measure() {
    vw = window.innerWidth;
    vh = window.innerHeight;
    if (!target || !target.isConnected) return (box = null);
    const r = target.getBoundingClientRect();
    const b = { x: r.left, y: r.top, w: r.width, h: r.height };
    box = visibleEnough(b, { w: vw, h: vh }) ? b : null;
  }

  // Новый шаг: открыть раздел, дождаться элемента (страницы грузятся лениво), прокрутить к нему, обвести.
  $effect(() => {
    const s = step;
    if (!s) return;
    let alive = true;
    target = null;
    box = null;
    searching = true;
    if (router.route.name !== s.route.name) go(s.route);
    const t0 = performance.now();
    const poll = () => {
      if (!alive) return;
      const el = locate(s);
      if (el || performance.now() - t0 > 2500) {
        target = el;
        el?.scrollIntoView({ block: 'nearest', inline: 'nearest', behavior: perf.motion ? 'smooth' : 'auto' });
        measure();
        // после плавной прокрутки — ещё раз
        if (perf.motion) setTimeout(() => alive && measure(), 380);
        searching = false;
        return;
      }
      setTimeout(poll, 100);
    };
    setTimeout(poll, 60);
    return () => {
      alive = false;
    };
  });

  onMount(() => {
    const on = () => measure();
    window.addEventListener('resize', on);
    window.addEventListener('scroll', on, true);
    return () => {
      window.removeEventListener('resize', on);
      window.removeEventListener('scroll', on, true);
    };
  });

  function next() {
    sfx(tour.step !== null && tour.step + 1 >= TOUR_STEPS.length ? 'ready' : 'move');
    tour.next();
  }
  function back() {
    sfx('back');
    tour.back();
  }
  function skip() {
    sfx('close');
    tour.finish(tour.step === null ? 'skipped' : 'done');
  }
  function start() {
    sfx('open');
    tour.start(app.account?.id);
  }
  function key(e: KeyboardEvent) {
    if (tour.step === null) return;
    if (e.key === 'ArrowRight' || e.key === 'Enter') {
      e.preventDefault();
      next();
    } else if (e.key === 'ArrowLeft') {
      e.preventDefault();
      back();
    }
  }
</script>

<svelte:window onkeydown={key} />

{#if tour.ask}
  <div class="ask glass tour" role="dialog" aria-labelledby="tour-ask-t" use:layer={{ close: skip, modal: false }}>
    <span class="ic"><Icon name="flag" size={20} /></span>
    <div class="at">
      <b id="tour-ask-t" class="disp">Первый раз в VORDA?</b>
      <p>Покажем за минуту, где сборки, библиотека, друзья и пати, свой мир и настройки.</p>
      <div class="acts">
        <button class="btn primary fx" onclick={start}><Icon name="play" size={16} />Да, покажи</button>
        <button class="btn ghost fx" onclick={skip}>Сам разберусь</button>
      </div>
      <span class="muted small">Обучение можно пройти и потом: Настройки → Интерфейс.</span>
    </div>
  </div>
{:else if step && tour.step !== null}
  <!-- перехватывает клики: пока идёт обучение, страница под ним не нажимается -->
  <div class="veil tour" class:dim={!hole} aria-hidden="true"></div>
  {#if hole}
    <div class="hole tour" class:anim={perf.motion} style="left:{hole.x}px;top:{hole.y}px;width:{hole.w}px;height:{hole.h}px" aria-hidden="true"></div>
  {/if}
  <div
    class="card glass tour"
    class:anim={perf.motion}
    class:wait={searching}
    style="left:{pos.x}px;top:{pos.y}px"
    bind:clientWidth={cw}
    bind:clientHeight={ch}
    role="dialog"
    aria-modal="true"
    aria-labelledby="tour-t"
    aria-describedby="tour-d"
    use:layer={{ close: skip, modal: true }}
  >
    <div class="top">
      <span class="n mono">{tour.step + 1} из {TOUR_STEPS.length}</span>
      <span class="dots" aria-hidden="true">
        {#each TOUR_STEPS as s, i (s.id)}<i class:on={i === tour.step} class:past={i < tour.step}></i>{/each}
      </span>
      <button class="ibtn x fx tight" onclick={skip} aria-label="Закончить обучение"><Icon name="x" size={16} /></button>
    </div>
    <h2 id="tour-t" class="disp">{step.title}</h2>
    <p id="tour-d">{step.text}</p>
    <div class="acts">
      {#if tour.step > 0}<button class="btn ghost fx" onclick={back}><Icon name="back" size={16} />Назад</button>{/if}
      <span class="grow"></span>
      <button class="btn primary fx" onclick={next}>{tour.step + 1 >= TOUR_STEPS.length ? 'Готово' : 'Дальше'}</button>
    </div>
  </div>
{/if}

<style>
  .ask {
    position: fixed;
    z-index: calc(var(--z-modal) + 2);
    right: 24px;
    bottom: 24px;
    display: flex;
    gap: 14px;
    width: min(400px, calc(100vw - 48px));
    padding: 18px;
    border-radius: 16px;
    box-shadow: 0 24px 70px rgba(0, 0, 0, 0.55);
    animation: fadeIn 0.3s both;
  }
  .ask .ic {
    flex: none;
    display: grid;
    place-items: center;
    width: 40px;
    height: 40px;
    border-radius: 12px;
    color: var(--ac);
    background: rgba(255, 255, 255, 0.06);
  }
  .at {
    display: grid;
    gap: 8px;
  }
  .at b {
    font-size: 17px;
  }
  .at p,
  .card p {
    margin: 0;
    font-size: 14px;
    line-height: 1.45;
    color: var(--ink-2);
  }
  .acts {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .grow {
    flex: 1;
  }
  .veil {
    position: fixed;
    inset: 0;
    z-index: calc(var(--z-modal) + 1);
  }
  .veil.dim {
    background: rgba(5, 7, 12, 0.62);
  }
  /* рамка: всё вокруг притушено огромной тенью, сам элемент виден как есть */
  .hole {
    position: fixed;
    z-index: calc(var(--z-modal) + 1);
    border-radius: 12px;
    border: 2px solid var(--ac);
    box-shadow:
      0 0 0 4px color-mix(in srgb, var(--ac) 25%, transparent),
      0 0 0 200vmax rgba(5, 7, 12, 0.62);
    pointer-events: none;
  }
  .hole.anim {
    transition:
      left 0.3s var(--ease),
      top 0.3s var(--ease),
      width 0.3s var(--ease),
      height 0.3s var(--ease);
  }
  .card {
    position: fixed;
    z-index: calc(var(--z-modal) + 2);
    display: grid;
    gap: 10px;
    width: min(380px, calc(100vw - 24px));
    padding: 16px 18px 16px;
    border-radius: 16px;
    box-shadow: 0 24px 70px rgba(0, 0, 0, 0.55);
  }
  .card.anim {
    transition:
      left 0.3s var(--ease),
      top 0.3s var(--ease),
      opacity 0.2s;
  }
  .card.wait {
    opacity: 0.6;
  }
  .card h2 {
    margin: 0;
    font-size: 18px;
  }
  .top {
    display: flex;
    align-items: center;
    gap: 10px;
  }
  .n {
    font-size: 12px;
    color: var(--ink-3);
  }
  .dots {
    display: flex;
    gap: 4px;
    flex: 1;
  }
  .dots i {
    width: 6px;
    height: 6px;
    border-radius: 50%;
    background: rgba(255, 255, 255, 0.16);
  }
  .dots i.past {
    background: color-mix(in srgb, var(--ac) 50%, transparent);
  }
  .dots i.on {
    width: 16px;
    border-radius: 3px;
    background: var(--ac);
  }
  .x {
    margin: -6px -8px -6px 0;
  }
</style>
