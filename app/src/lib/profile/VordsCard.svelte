<script lang="ts">
  // «Ворды» в профиле: баланс крупно с монетой VORDA, свои и бонусные — двухцветной полосой, последние операции —
  // лентой с иконкой типа (пополнение, задание, VORDA+, Мастерская, списание…) и суммой цветом.
  import Icon from '../icons/Icon.svelte';
  import type { IconName } from '../icons/icons';
  import type { WalletEntry } from '../bridge';
  import { wallet } from '../state/wallet.svelte';
  import { ui } from '../state/ui.svelte';
  import { plural } from '../workshop/catalog';

  let { onopen }: { onopen: (tab: 'topup' | 'history') => void } = $props();

  const KIND: Record<WalletEntry['kind'], { icon: IconName; tone: string }> = {
    topup: { icon: 'plus', tone: 'in' },
    quest: { icon: 'quest', tone: 'gold' },
    plus: { icon: 'crown', tone: 'gold' },
    cosmetic: { icon: 'shirt', tone: 'out' },
    hosting: { icon: 'server', tone: 'out' },
    grant: { icon: 'gift', tone: 'in' },
    referral: { icon: 'friends', tone: 'in' },
    refund: { icon: 'undo', tone: 'out' },
    other: { icon: 'vord', tone: 'out' },
  };
  const paid = $derived(wallet.data?.paid ?? 0);
  const bonus = $derived(wallet.data?.bonus ?? 0);
  const total = $derived(Math.max(1, paid + bonus));
  const when = (t: number) => new Date(t).toLocaleDateString('ru-RU', { day: 'numeric', month: 'short' });
</script>

<section class="card panel vc">
  <header class="ch">
    <h2 class="lbl">Ворды</h2>
    <button class="btn sm ghost fx" onclick={() => onopen('history')}>Вся история</button>
  </header>

  <div class="bal">
    <span class="coin" aria-hidden="true"><span class="face"><Icon name="vord" size={26} /></span></span>
    <div class="num">
      <b class="mono">{wallet.balance.toLocaleString('ru-RU')}</b>
      <span>{plural(wallet.balance, ['ворд', 'ворда', 'вордов'])}</span>
    </div>
    <button class="btn sm primary fx" onclick={() => onopen('topup')}><Icon name="plus" size={14} />Пополнить</button>
  </div>

  <div class="split" aria-label="Свои {paid}, бонусные {bonus}">
    <span class="bar"><i class="p" style:flex-grow={paid / total}></i><i class="b" style:flex-grow={bonus / total}></i></span>
    <span class="leg"><i class="dp"></i>Свои <b class="mono">{paid}</b></span>
    <span class="leg"><i class="db"></i>Бонусные <b class="mono">{bonus}</b></span>
  </div>

  {#if wallet.data?.history?.length}
    <ul class="feed">
      {#each wallet.data.history.slice(0, 5) as e (e.id)}
        {@const k = KIND[e.kind] ?? KIND.other}
        <li>
          <span class="fi t-{e.amount < 0 ? 'out' : k.tone}"><Icon name={k.icon} size={14} /></span>
          <span class="ft">{e.note}</span>
          <span class="fd">{when(e.at)}</span>
          <b class="mono fa" class:in={e.amount > 0} class:out={e.amount < 0}>{e.amount > 0 ? '+' : ''}{e.amount.toLocaleString('ru-RU')}</b>
        </li>
      {/each}
    </ul>
  {/if}

  <button class="promo fx" onclick={() => ((ui.giftTab = 'friends'), ui.open('referral'))}><Icon name="gift" size={16} /><span>Промокод и «Приведи друга»</span><Icon name="next" size={14} /></button>
</section>

<style>
  .vc {
    padding: 18px;
    display: grid;
    gap: 14px;
    background:
      radial-gradient(90% 70% at 0% 0%, rgba(255, 190, 80, 0.1), transparent 60%),
      var(--glass);
  }
  .ch {
    display: flex;
    justify-content: space-between;
    align-items: center;
  }
  .bal {
    display: flex;
    gap: 14px;
    align-items: center;
  }
  .bal .btn {
    margin-left: auto;
  }
  /* монета VORDA: золотой диск с ободком и бликом, медленно переливается */
  .coin {
    position: relative;
    display: grid;
    place-items: center;
    width: 54px;
    height: 54px;
    border-radius: 50%;
    flex: none;
    background: radial-gradient(circle at 34% 28%, #fff2c2, #ffcf5a 38%, #e0912f 72%, #a8601f);
    box-shadow:
      inset 0 0 0 3px rgba(255, 236, 180, 0.55),
      inset 0 -4px 0 rgba(120, 60, 10, 0.35),
      0 6px 22px rgba(255, 170, 60, 0.35);
    overflow: hidden;
  }
  .coin::after {
    content: '';
    position: absolute;
    inset: -20%;
    background: linear-gradient(115deg, transparent 40%, rgba(255, 255, 255, 0.55) 50%, transparent 60%);
    transform: translateX(-70%);
    animation: glint 5s ease-in-out infinite;
  }
  .face {
    color: #5a3208;
    filter: drop-shadow(0 1px 0 rgba(255, 240, 200, 0.6));
  }
  .num {
    display: grid;
    line-height: 1;
    gap: 4px;
  }
  .num b {
    font-size: 34px;
    color: #ffe1a3;
  }
  .num span {
    font-size: 12px;
    color: var(--ink-3);
  }
  .split {
    display: grid;
    grid-template-columns: 1fr auto auto;
    gap: 6px 14px;
    align-items: center;
    font-size: 12px;
    color: var(--ink-2);
  }
  .bar {
    grid-column: 1 / -1;
    display: flex;
    gap: 3px;
    height: 8px;
    border-radius: 4px;
    overflow: hidden;
    background: var(--fill-2);
  }
  .bar i {
    flex-basis: 0;
    min-width: 0;
  }
  .p {
    background: linear-gradient(90deg, #3fd48a, #6be0c4);
  }
  .b {
    background: linear-gradient(90deg, #ffcf5a, #ffb84d);
  }
  .leg {
    display: inline-flex;
    gap: 6px;
    align-items: center;
  }
  .leg:first-of-type {
    grid-column: 1;
    justify-self: start;
  }
  .leg i {
    width: 8px;
    height: 8px;
    border-radius: 50%;
  }
  .dp {
    background: #4fd99a;
  }
  .db {
    background: #ffcf5a;
  }
  .feed {
    list-style: none;
    display: grid;
    gap: 2px;
  }
  .feed li {
    display: flex;
    gap: 10px;
    align-items: center;
    padding: 6px 4px;
    border-radius: 10px;
    font-size: 13px;
  }
  .feed li:hover {
    background: rgba(255, 255, 255, 0.03);
  }
  .fi {
    display: grid;
    place-items: center;
    width: 28px;
    height: 28px;
    border-radius: 9px;
    flex: none;
  }
  .t-in {
    color: var(--ok);
    background: var(--ok-soft);
  }
  .t-gold {
    color: #ffcf5a;
    background: rgba(255, 207, 90, 0.12);
  }
  .t-out {
    color: #ff9b8a;
    background: rgba(255, 110, 90, 0.1);
  }
  .ft {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    color: var(--ink-2);
  }
  .fd {
    font-size: 11px;
    color: var(--ink-4);
  }
  .fa {
    min-width: 54px;
    text-align: right;
    color: var(--ink-3);
  }
  .fa.in {
    color: var(--ok);
  }
  .fa.out {
    color: #ff9b8a;
  }
  .promo {
    display: flex;
    gap: 10px;
    align-items: center;
    padding: 10px 12px;
    border-radius: var(--r2);
    background: linear-gradient(90deg, rgba(255, 143, 177, 0.1), rgba(255, 255, 255, 0.03));
    border: 1px solid rgba(255, 143, 177, 0.2);
    font-size: 13px;
    font-weight: 700;
    color: var(--ink-1);
  }
  .promo span {
    flex: 1;
    text-align: left;
  }
  .promo :global(svg:first-child) {
    color: #ff8fb1;
  }
  @keyframes glint {
    0%,
    70% {
      transform: translateX(-70%);
    }
    100% {
      transform: translateX(70%);
    }
  }
  @media (prefers-reduced-motion: reduce) {
    .coin::after {
      animation-duration: 10s;
    }
  }
  :global(:root[data-gfx='low']) .coin::after {
    animation: none;
    display: none;
  }
</style>
