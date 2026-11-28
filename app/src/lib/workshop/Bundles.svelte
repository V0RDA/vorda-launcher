<script lang="ts">
  // Наборы «образ целиком» со скидкой (site/public/shared/bundles.mjs, site/lib/bundles.mjs). Без тиражей и таймеров:
  // набор продаётся, пока вещи на витрине. Если часть вещей уже есть — цена только за недостающие, с той же скидкой.
  import Icon from '../icons/Icon.svelte';
  import VordMark from '../components/VordMark.svelte';
  import ItemThumb from './ItemThumb.svelte';
  import type { WItem } from './catalog';
  import { itemIndex } from './itemIndex';
  import { call } from '../bridge';
  import type { Bundle } from '../bridge';
  import { toasts } from '../state/toasts.svelte';
  import { wallet } from '../state/wallet.svelte';
  import { sfx } from '../sound/audio';

  let { onbought, onshort }: { onbought?: () => void; onshort?: (need: number) => void } = $props();

  let list = $state<Bundle[]>([]);
  let shop = $state(false);
  let busy = $state<string | null>(null);
  let items = $state<Map<string, WItem>>(new Map());
  const load = () => call('bundles_get').then((b) => ((list = b.items), (shop = b.shop))).catch(() => {});
  void load();
  void itemIndex().then((m) => (items = m));

  // 28.11 (QA): набор — 128–150 вордов, а списывался с одного клика (у отдельной вещи есть окно подтверждения).
  // Первый клик просит подтвердить на самой кнопке, второй — покупает; через 4 с кнопка возвращается.
  let sure = $state<string | null>(null);
  let sureTimer: ReturnType<typeof setTimeout> | undefined;
  function ask(b: Bundle) {
    if (sure !== b.id) {
      sure = b.id;
      clearTimeout(sureTimer);
      sureTimer = setTimeout(() => (sure = null), 4000);
      sfx('move');
      return;
    }
    clearTimeout(sureTimer);
    sure = null;
    void buy(b);
  }
  $effect(() => () => clearTimeout(sureTimer));

  async function buy(b: Bundle) {
    busy = b.id;
    const r = await call('bundle_buy', { id: b.id }).catch(() => ({ ok: false as const, code: 'error' as const, message: 'Нет связи с сайтом. Ворды не списаны.' }));
    busy = null;
    if (r.ok) {
      sfx('ready');
      toasts.ok(`Набор «${b.name}» твой`, `${r.items.length} ${r.items.length === 1 ? 'вещь' : r.items.length < 5 ? 'вещи' : 'вещей'} — уже в «Моих вещах».`);
      void wallet.refresh();
      onbought?.();
      await load();
    } else if (r.code === 'short') {
      toasts.error('Не хватает вордов', r.message);
      onshort?.(Math.max(0, b.missingPrice - wallet.balance));
    } else toasts.error('Набор не куплен', r.message);
  }
</script>

{#if list.length}
  <section class="bn" aria-label="Наборы «образ целиком»">
    <header><Icon name="bag" size={15} /><b>Образ целиком</b><span class="muted">наборы дешевле на {list[0].discount}%, без тиражей и таймеров</span></header>
    <div class="row">
      {#each list as b (b.id)}
        {@const part = !b.complete && b.missingFull < b.full}
        <article class="card tone-{b.tone}" class:done={b.complete}>
          <div class="thumbs">
            {#each b.items as it (it.key)}
              {@const w = items.get(it.key)}
              <span class="th" class:own={it.owned} title={it.name + (it.owned ? ' — уже твоя' : '')}>
                {#if w}<ItemThumb item={w} size={40} />{:else}<Icon name="cube" size={18} />{/if}
                {#if it.owned}<i><Icon name="check" size={10} /></i>{/if}
              </span>
            {/each}
          </div>
          <b class="nm">{b.name}</b>
          <small class="ab">{b.about}</small>
          <div class="ft">
            {#if b.complete}
              <span class="ok"><Icon name="check" size={14} />Все вещи твои</span>
            {:else}
              <!-- 28.11: цена — столбиком (старая цена со скидкой над новой), кнопка — своей колонкой справа:
                   на узкой карточке и при крупном интерфейсе ничто не наезжает друг на друга -->
              <span class="pr">
                <span class="was"><s class="mono">{part ? b.missingFull : b.full}</s><em>−{b.discount}%</em></span>
                <b class="mono"><VordMark size={15} />{part ? b.missingPrice : b.price}</b>
              </span>
              <button class="btn primary fx tight buy" disabled={!shop || busy !== null} class:sure={sure === b.id} onclick={() => ask(b)}>{busy === b.id ? 'Покупаем…' : sure === b.id ? 'Да, купить' : part ? 'Докупить' : 'Купить'}</button>
            {/if}
          </div>
          {#if part}<small class="muted">Часть вещей уже есть — платишь только за остальные.</small>{/if}
        </article>
      {/each}
    </div>
    {#if !shop}<small class="muted">Наборы откроются вместе с балансом вордов.</small>{/if}
  </section>
{/if}

<style>
  .bn {
    display: grid;
    gap: 10px;
    margin-bottom: 14px;
  }
  header {
    display: flex;
    align-items: center;
    gap: 8px;
    flex-wrap: wrap;
  }
  header .muted {
    font-size: 12px;
  }
  .row {
    display: grid;
    grid-auto-flow: column;
    grid-auto-columns: minmax(296px, 1fr);
    gap: 10px;
    overflow-x: auto;
    padding-bottom: 6px;
    scrollbar-width: thin;
  }
  .card {
    --t1: rgba(167, 139, 255, 0.22);
    --t2: rgba(94, 226, 255, 0.12);
    display: flex;
    flex-direction: column;
    gap: 6px;
    min-width: 0;
    padding: 12px;
    border-radius: var(--r3);
    background: radial-gradient(120% 120% at 0% 0%, var(--t1), transparent 60%), radial-gradient(100% 100% at 100% 100%, var(--t2), transparent 60%), var(--fill);
    border: 1px solid var(--line);
    transition: transform var(--t-fast) var(--ease);
  }
  .card:hover {
    transform: translateY(-2px);
  }
  .tone-void {
    --t1: rgba(155, 92, 255, 0.28);
    --t2: rgba(20, 10, 40, 0.6);
  }
  .tone-rainbow {
    --t1: rgba(255, 93, 93, 0.2);
    --t2: rgba(93, 184, 255, 0.2);
  }
  .tone-steel {
    --t1: rgba(160, 170, 190, 0.22);
    --t2: rgba(255, 120, 80, 0.12);
  }
  .tone-rosy {
    --t1: rgba(255, 154, 184, 0.26);
    --t2: rgba(182, 133, 255, 0.14);
  }
  .tone-grass {
    --t1: rgba(93, 255, 122, 0.18);
    --t2: rgba(140, 100, 60, 0.2);
  }
  .card.done {
    opacity: 0.7;
  }
  .thumbs {
    display: flex;
    flex-wrap: wrap;
    gap: 4px;
  }
  .th {
    position: relative;
    display: grid;
    place-items: center;
    flex: none;
    width: 42px;
    height: 42px;
    border-radius: 10px;
    background: rgba(0, 0, 0, 0.25);
  }
  .th.own {
    opacity: 0.55;
  }
  .th i {
    position: absolute;
    right: -3px;
    bottom: -3px;
    display: grid;
    place-items: center;
    width: 16px;
    height: 16px;
    border-radius: 50%;
    background: var(--ok);
    color: #04140a;
  }
  .nm {
    font-size: 15px;
  }
  .nm,
  .ab {
    overflow-wrap: anywhere;
  }
  .ab {
    color: var(--ink-3);
    line-height: 1.35;
  }
  /* подвал прижат к низу: у карточек одного ряда цены и кнопки на одной линии */
  .ft {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto;
    align-items: end;
    gap: 10px;
    margin-top: auto;
    padding-top: 8px;
  }
  .pr {
    display: grid;
    gap: 2px;
    min-width: 0;
  }
  .was {
    display: inline-flex;
    align-items: center;
    gap: 6px;
  }
  .pr s {
    color: var(--ink-4);
    font-size: 12px;
  }
  .buy {
    white-space: nowrap;
  }
  /* «Да, купить» — второй клик: кнопка заметно меняется, чтобы было видно, что следующий клик спишет ворды */
  .buy.sure {
    box-shadow: 0 0 0 2px var(--ink) inset;
  }
  .pr b {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    font-size: 18px;
    line-height: 1.1;
  }
  .pr em {
    font-style: normal;
    font-size: 11px;
    font-weight: 700;
    padding: 1px 6px;
    border-radius: 99px;
    color: #2a1c02;
    background: #ffd66b;
  }
  .ok {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    color: var(--ok);
    font-size: 13px;
  }
</style>
