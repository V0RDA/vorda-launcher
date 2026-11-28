<script module lang="ts">
  import type { PayMethod } from '../bridge';
  // Два способа, как договорились с сайтом (docs/reports/payments.md):
  // «Карта или СБП» → method card → форма Getplatinum, где игрок сам выбирает карту или СБП;
  // «Крипта» → method crypto → Platega, только если сайт её включил.
  export const PAY_WAYS: Record<'card' | 'crypto', { label: string; sub: string; provider: string; how: string }> = {
    card: { label: 'Карта или СБП', sub: 'карты РФ и QR из банка', provider: 'Getplatinum', how: 'картой или через СБП' },
    crypto: { label: 'Крипта', sub: 'через Platega', provider: 'Platega', how: 'криптовалютой' },
  };
  export const wayInfo = (w: PayMethod) => PAY_WAYS[w === 'crypto' ? 'crypto' : 'card'];
</script>

<script lang="ts">
  // Плитки способа оплаты для окна вордов (шапка) и кошелька Мастерской. Иконки свои, inline-SVG 24×24:
  // карта с QR-углом и монета-шестигранник. Выбор — заливка плитки и «щелчок» иконки (только CSS).
  import { wallet } from '../state/wallet.svelte';
  import { sfx } from '../sound/audio';

  let { compact = false }: { compact?: boolean } = $props();
  const list = $derived((['card', 'crypto'] as const).filter((id) => id !== 'crypto' || wallet.cryptoOn));
  function choose(id: 'card' | 'crypto') {
    if (wallet.way === id) return;
    wallet.method = id;
    sfx('select');
  }
</script>

<div class="ways" class:compact class:two={list.length === 2} role="radiogroup" aria-label="Способ оплаты">
  {#each list as id (id)}
    {@const on = wallet.way === id}
    <button class="way" class:on role="radio" aria-checked={on} onclick={() => choose(id)}>
      <span class="ic" aria-hidden="true">
        {#if id === 'card'}
          <svg viewBox="0 0 24 24" width="24" height="24">
            <rect class="b" x="2" y="5" width="17" height="12" rx="2.5" />
            <rect class="f" x="2" y="8" width="17" height="2.5" />
            <rect class="f" x="5" y="13" width="4" height="1.6" rx=".8" />
            <g class="qr">
              <rect class="q" x="13" y="11" width="9" height="9" rx="2" />
              <rect class="f" x="15" y="13" width="2" height="2" />
              <rect class="f" x="18" y="13" width="2" height="2" />
              <rect class="f" x="15" y="16" width="2" height="2" />
              <rect class="a" x="18" y="16" width="2" height="2" />
            </g>
          </svg>
        {:else}
          <svg viewBox="0 0 24 24" width="24" height="24">
            <path class="b" d="M12 2.5 20.2 7.2v9.6L12 21.5l-8.2-4.7V7.2Z" />
            <path class="q" d="M12 6.2 16.9 9v6L12 17.8 7.1 15V9Z" />
            <path class="a" d="M12 6.2 16.9 9 12 11.8 7.1 9Z" />
            <path class="f" d="M12 11.8V17.8" />
          </svg>
        {/if}
      </span>
      <span class="tx">
        <b>{PAY_WAYS[id].label}</b>
        {#if !compact}<small>{PAY_WAYS[id].sub}</small>{/if}
      </span>
      <span class="ck" aria-hidden="true"></span>
    </button>
  {/each}
</div>

<style>
  .ways {
    display: grid;
    grid-template-columns: 1fr;
    gap: 8px;
  }
  .ways.two {
    grid-template-columns: 1fr 1fr;
  }
  .way {
    position: relative;
    display: flex;
    align-items: center;
    gap: 10px;
    min-width: 0;
    padding: 10px 34px 10px 10px;
    border-radius: 14px;
    background: var(--bg-3);
    border: 1px solid var(--line);
    color: var(--ink-2);
    font: inherit;
    text-align: left;
    cursor: pointer;
    transition:
      border-color var(--t-micro),
      background-color var(--t-micro),
      transform var(--t-micro);
  }
  .way:hover {
    border-color: rgba(255, 255, 255, 0.16);
    background: rgba(255, 255, 255, 0.05);
  }
  .way:active {
    transform: translateY(1px);
  }
  .way.on {
    border-color: var(--ac);
    background: var(--ac-soft);
    color: var(--ink);
  }
  .ic {
    flex: none;
    display: grid;
    place-items: center;
    width: 38px;
    height: 38px;
    border-radius: 10px;
    background: rgba(255, 255, 255, 0.05);
    color: var(--ink-3);
  }
  .way.on .ic {
    background: rgba(0, 0, 0, 0.22);
    color: var(--ac);
    animation: tick 0.36s var(--ease);
  }
  svg {
    display: block;
    overflow: visible;
  }
  svg .b {
    fill: none;
    stroke: currentColor;
    stroke-width: 1.8;
    stroke-linejoin: round;
  }
  svg .f {
    fill: currentColor;
    stroke: currentColor;
    stroke-width: 0;
  }
  svg path.f {
    fill: none;
    stroke-width: 1.4;
  }
  svg .q {
    fill: var(--bg-2);
    stroke: currentColor;
    stroke-width: 1.6;
    stroke-linejoin: round;
  }
  svg .a {
    fill: currentColor;
    opacity: 0.45;
  }
  .way.on svg .a {
    opacity: 1;
  }
  .way.on .qr {
    animation: qr 0.5s 0.05s var(--ease) both;
  }
  .tx {
    display: grid;
    min-width: 0;
    line-height: 1.2;
  }
  .tx b {
    font-size: 14px;
    font-weight: 700;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .tx small {
    font-size: 12px;
    color: var(--ink-3);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .ck {
    position: absolute;
    right: 12px;
    top: 50%;
    width: 14px;
    height: 14px;
    margin-top: -7px;
    border-radius: 50%;
    border: 1.5px solid var(--line-2);
    transition: border-color var(--t-micro);
  }
  .way.on .ck {
    border: 4px solid var(--ac);
    background: var(--bg);
  }
  .compact .way {
    padding: 8px 30px 8px 8px;
  }
  .compact .ic {
    width: 30px;
    height: 30px;
  }
  @keyframes tick {
    40% {
      transform: scale(1.12) rotate(-4deg);
    }
  }
  @keyframes qr {
    from {
      transform: translate(-3px, -3px);
      opacity: 0.4;
    }
  }
  :global(:root[data-gfx='low']) .way.on .ic,
  :global(:root[data-gfx='low']) .way.on .qr {
    animation: none;
  }
</style>
