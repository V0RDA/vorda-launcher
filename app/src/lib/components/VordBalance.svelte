<script lang="ts">
  // Плашка вордов в шапке: фирменная V (значок владельца), число — главное, «+» — пополнить.
  // При изменении баланса число докручивается, значок подпрыгивает, плашка вспыхивает.
  import { untrack } from 'svelte';
  import Icon from '../icons/Icon.svelte';
  import VordMark from './VordMark.svelte';
  import { perf } from '../state/perf.svelte';
  import { plural } from '../logic/text';

  let { balance, onopen, ontopup }: { balance: number; onopen: () => void; ontopup: () => void } = $props();

  let shown = $state(untrack(() => balance));
  let bump = $state<'' | 'up' | 'down'>('');
  let prev = untrack(() => balance);
  $effect(() => {
    const to = balance;
    if (to === prev) return;
    // Аудит 27.11: баланс сменился посреди анимации — прежний таймер снимается, счёт идёт от показанного числа
    const from = untrack(() => shown);
    bump = to > prev ? 'up' : 'down';
    prev = to;
    let iv: ReturnType<typeof setInterval> | undefined;
    if (!perf.motion) shown = to;
    else {
      const t0 = performance.now();
      iv = setInterval(() => {
        const k = Math.min(1, (performance.now() - t0) / 650);
        shown = Math.round(from + (to - from) * (1 - Math.pow(1 - k, 3)));
        if (k >= 1) clearInterval(iv);
      }, 30);
    }
    const t = setTimeout(() => (bump = ''), 900);
    return () => {
      clearTimeout(t);
      clearInterval(iv);
    };
  });
  const word = $derived(plural(balance, ['ворд', 'ворда', 'вордов']));
</script>

<div class="vb {bump}" role="group" aria-label="Ворды: {balance.toLocaleString('ru-RU')} {word}">
  <button class="main fx tight" onclick={onopen} title="Ворды · 1 ворд = 1 ₽">
    <span class="cn"><VordMark size={28} shine={perf.motion} /></span>
    <b class="mono">{shown.toLocaleString('ru-RU')}</b>
  </button>
  <button class="plus fx tight" onclick={ontopup} title="Пополнить ворды" aria-label="Пополнить ворды"><Icon name="plus" size={15} /></button>
</div>

<style>
  .vb {
    display: inline-flex;
    align-items: center;
    height: 42px;
    padding: 0 5px 0 0;
    border-radius: 14px;
    background: rgba(12, 16, 22, 0.9);
    border: 1px solid rgba(46, 211, 167, 0.32);
    transition: box-shadow var(--t-el);
  }
  .vb:hover {
    box-shadow: 0 6px 24px rgba(46, 211, 167, 0.2);
  }
  .main {
    display: inline-flex;
    align-items: center;
    gap: 9px;
    height: 100%;
    padding: 0 8px 0 6px;
    border-radius: 13px;
  }
  .cn {
    display: grid;
    transition: transform 0.25s var(--ease);
  }
  .main:hover .cn {
    transform: rotate(-8deg) scale(1.06);
  }
  b {
    font-size: 18px;
    font-weight: 800;
    letter-spacing: 0.01em;
    color: #f2fff9;
  }
  .plus {
    display: grid;
    place-items: center;
    width: 28px;
    height: 28px;
    border-radius: 9px;
    background: #2ed3a7;
    color: #06120e;
    box-shadow: 0 3px 10px rgba(46, 211, 167, 0.3);
    transition: transform var(--t-micro) var(--ease);
  }
  .plus:hover {
    transform: scale(1.1);
  }
  .up .cn,
  .down .cn {
    animation: vbBump 0.7s var(--ease);
  }
  .up {
    box-shadow:
      0 0 0 2px rgba(91, 227, 181, 0.45),
      0 0 28px rgba(46, 211, 167, 0.45);
  }
  .down {
    box-shadow: 0 0 0 2px rgba(255, 140, 90, 0.35);
  }
  @keyframes vbBump {
    35% {
      transform: translateY(-5px) rotate(-12deg) scale(1.15);
    }
    70% {
      transform: translateY(1px) rotate(4deg);
    }
  }
  @media (prefers-reduced-motion: reduce) {
    .up .cn,
    .down .cn {
      animation: none;
    }
  }
</style>
