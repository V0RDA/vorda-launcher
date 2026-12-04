<script lang="ts">
  // Общее окно подтверждения покупки за ворды (владелец 4.12): что покупаешь, цена, ползунок «Списать бонусных»
  // (BonusSplit) и итог; если обычных не хватает — сколько и «Пополнить». Одно на все покупки лаунчера: наборы,
  // VORDA+, подарок вещью, магазин серверов VORDA, Genesis (Мастерская встраивает BonusSplit в своё окно вещи).
  // onpay получает выбранную сумму бонусных (целые ворды); сайт всё равно сам проверяет границы.
  import type { Snippet } from 'svelte';
  import Dialog from '../workshop/Dialog.svelte';
  import Icon from '../icons/Icon.svelte';
  import type { IconName } from '../icons/icons';
  import VordMark from '../components/VordMark.svelte';
  import BonusSplit from './BonusSplit.svelte';
  import { splitPay } from './split';
  import { wallet } from '../state/wallet.svelte';
  import { plural } from '../logic/text';

  let {
    title = 'Подтверждение покупки',
    name,
    sub = '',
    icon = 'bag',
    cost,
    share,
    payLabel = 'Оплатить',
    onpay,
    onclose,
    children,
  }: {
    title?: string;
    name: string;
    sub?: string;
    icon?: IconName;
    /** цена в вордах */
    cost: number;
    /** доля бонусных, %; по умолчанию — из цен сайта (50). 0 — только обычные (подарок вордами) */
    share?: number;
    payLabel?: string;
    /** оплатить с этой суммой бонусных; окно ждёт ответа и не закрывается само — закрывает вызвавший */
    onpay: (bonus: number) => Promise<unknown> | unknown;
    onclose: () => void;
    /** своё превью вещи вместо значка */
    children?: Snippet;
  } = $props();

  const word = (n: number) => plural(n, ['ворд', 'ворда', 'вордов']);
  const pct = $derived(share ?? wallet.prices.bonusShare);
  let pick = $state<number | null>(null);
  let busy = $state(false);
  let topup = $state(false);
  if (!wallet.data) void wallet.refresh();
  const split = $derived(splitPay(cost, wallet.data?.paid ?? 0, wallet.data?.bonus ?? 0, pick, pct));
  const ready = $derived(!!wallet.data?.enabled);
  // пополнение: не меньше минимального платежа
  const need = $derived(split.short ? Math.max(wallet.prices.topupMin, split.short) : 0);
  // хватило бы, если взять больше бонусных
  const moreHelps = $derived(split.short > 0 && split.bonus < split.max && cost - split.max <= (wallet.data?.paid ?? 0));

  async function pay() {
    if (busy || split.short || !ready) return;
    busy = true;
    try {
      await onpay(split.bonus);
    } finally {
      busy = false;
    }
  }
</script>

<Dialog {title} onclose={() => !busy && onclose()} {busy} width={460}>
  <div class="pc">
    <div class="what">
      <span class="pv">
        {#if children}{@render children()}{:else}<Icon name={icon} size={26} />{/if}
      </span>
      <span class="tx">
        <b>{name}</b>
        {#if sub}<small class="muted">{sub}</small>{/if}
      </span>
      <span class="price mono"><VordMark size={18} />{cost}</span>
    </div>

    {#if !wallet.data}
      <div class="load muted"><span class="spin"><Icon name="loader" size={16} /></span>Загружаем баланс…</div>
    {:else}
      <BonusSplit {split} bind:value={pick} share={pct} disabled={busy} />

      {#if split.short}
        <div class="short" role="alert">
          <Icon name="alert" size={16} />
          <span>
            Не хватает <b>{split.short}</b> {split.short === 1 ? 'обычного ворда' : 'обычных вордов'}.
            {moreHelps ? 'Возьми больше бонусных или пополни баланс.' : 'Пополни баланс — и сразу оплатишь.'}
          </span>
        </div>
        <div class="acts">
          {#if moreHelps}
            <button class="btn glass fx" onclick={() => (pick = null)}><Icon name="vord" size={16} />Взять максимум бонусных</button>
          {/if}
          <button class="btn primary big fx" data-autofocus onclick={() => (topup = true)}><Icon name="plus" size={18} />Пополнить на {need} {word(need)}</button>
        </div>
      {:else}
        <button class="btn primary big fx pay" data-autofocus disabled={busy || !ready} onclick={pay}>
          {#if busy}<span class="spin"><Icon name="loader" size={18} /></span>Оплачиваем…{:else}<VordMark size={20} />{payLabel} {cost} {word(cost)}{/if}
        </button>
      {/if}
      {#if !ready}<p class="muted small">Оплата вордами ещё не открыта на сайте.</p>{/if}
    {/if}
    <button class="btn ghost sm fx cancel" onclick={onclose} disabled={busy}>Отмена</button>
  </div>
</Dialog>

{#if topup}
  {#await import('../shell/WalletModal.svelte') then m}
    <m.default view="topup" {need} onclose={() => ((topup = false), void wallet.refresh())} />
  {/await}
{/if}

<style>
  .pc {
    display: grid;
    gap: 14px;
  }
  .what {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 12px;
    border-radius: var(--r2);
    background: var(--fill);
    border: 1px solid var(--line);
  }
  .pv {
    display: grid;
    place-items: center;
    width: 48px;
    height: 48px;
    flex: none;
    border-radius: var(--r2);
    background: var(--fill-2);
    color: var(--ink-2);
    overflow: hidden;
  }
  .tx {
    flex: 1;
    min-width: 0;
    display: grid;
    gap: 2px;
  }
  .tx b {
    font-family: var(--f-disp);
    font-size: 16px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .price {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    font-size: 20px;
    font-weight: 700;
  }
  .load {
    display: flex;
    gap: 8px;
    align-items: center;
    justify-content: center;
    padding: 18px;
  }
  .short {
    display: flex;
    gap: 8px;
    align-items: flex-start;
    padding: 10px 12px;
    border-radius: var(--r2);
    background: var(--bad-soft);
    color: var(--ink);
  }
  .short :global(svg) {
    flex: none;
    margin-top: 2px;
    color: var(--bad);
  }
  .acts {
    display: grid;
    gap: 8px;
  }
  .pay {
    width: 100%;
  }
  .acts :global(.btn) {
    width: 100%;
  }
  .cancel {
    justify-self: center;
  }
  .spin {
    display: inline-flex;
    animation: spin 1s linear infinite;
  }
  @keyframes spin {
    to {
      transform: rotate(360deg);
    }
  }
  p {
    margin: 0;
  }
</style>
