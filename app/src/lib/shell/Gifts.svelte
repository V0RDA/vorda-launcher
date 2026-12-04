<script lang="ts">
  // «Подарки другу» (владелец 27.11): вещь Мастерской или настоящие ворды — только друзьям. Правила и лимиты держит
  // сайт (site/lib/gifts.mjs): дружба от 3 дней, 5 подарков в сутки, ворды 10–500 за раз и до 1000 в месяц, бонусные
  // не дарятся. Здесь — понятный выбор: кому → что → подпись → «Подарить», и журнал «Подарил / Получил».
  import Sheet from '../components/Sheet.svelte';
  import Icon from '../icons/Icon.svelte';
  import VordMark from '../components/VordMark.svelte';
  import Avatar from '../components/Avatar.svelte';
  import ItemThumb from '../workshop/ItemThumb.svelte';
  import { RARITY, SLOT_NAME, type WItem } from '../workshop/catalog';
  import { itemIndex } from '../workshop/itemIndex';
  import { call } from '../bridge';
  import type { Friend, GiftJournal } from '../bridge';
  import { ui } from '../state/ui.svelte';
  import { gift } from '../state/gifts.svelte';
  import { wallet } from '../state/wallet.svelte';
  import { toasts } from '../state/toasts.svelte';
  import { sfx } from '../sound/audio';
  import { plural } from '../logic/text';
  import PayConfirm from '../pay/PayConfirm.svelte';

  let tab = $state<'give' | 'log'>('give');
  let friends = $state<Friend[] | null>(null);
  let journal = $state<GiftJournal | null>(null);
  let items = $state<WItem[]>([]);
  let to = $state<string | null>(gift.friendId);
  let what = $state<'item' | 'vords' | 'plus'>('item');
  let item = $state<string | null>(gift.item);
  let amount = $state(50);
  let note = $state('');
  let query = $state('');
  let busy = $state(false);

  void call('friends_list').then((f) => (friends = f)).catch(() => (friends = []));
  const loadJournal = () => call('gifts_get').then((j) => (journal = j)).catch(() => (journal = null));
  void loadJournal();
  void wallet.refresh();
  void itemIndex().then((m) => (items = [...m.values()]));

  const giftable = $derived(new Set(journal?.giftable ?? []));
  const shopItems = $derived(items.filter((i) => giftable.has(i.key)));
  const shown = $derived(shopItems.filter((i) => !query.trim() || i.name.toLowerCase().includes(query.trim().toLowerCase())).slice(0, 60));
  const chosen = $derived(item ? (items.find((i) => i.key === item) ?? null) : null);
  const friend = $derived(friends?.find((f) => f.id === to) ?? null);
  const lim = $derived(journal?.limits ?? null);
  const paid = $derived(wallet.data?.paid ?? 0);
  const word = (n: number) => plural(n, ['ворд', 'ворда', 'вордов']);
  const cost = $derived(what === 'vords' ? amount : what === 'plus' ? 0 : (chosen?.price ?? 0));
  const ready = $derived(!!to && (what === 'plus' ? lim?.plusGift === true : (what === 'vords' ? amount >= (lim?.vordsMin ?? 10) && amount <= Math.min(lim?.vordsMax ?? 500, lim?.vordsLeftMonth ?? 500) : !!chosen) && (lim?.giftsLeftToday ?? 1) > 0));

  // Подарок за ворды — через общее окно подтверждения (lib/pay): вещь — с выбором бонусных, ворды — только обычными
  // (бонусные не дарятся, сайт списывает с share 0). Дни VORDA+ бесплатны — сразу.
  let asking = $state(false);
  function ask() {
    if (!to || !ready) return;
    if (what === 'plus') void send();
    else asking = true;
  }
  async function send(bonus?: number) {
    if (!to || !ready) return;
    busy = true;
    const r = await call('gift_send', { to, requestId: crypto.randomUUID(), note: note.trim() || undefined, ...(what === 'item' ? { item: item!, ...(bonus !== undefined ? { bonus } : {}) } : what === 'plus' ? { plusDays: lim?.plusDays ?? 3 } : { vords: amount }) }).catch(() => ({ ok: false as const, code: 'error', message: 'Нет связи с сайтом. Ворды не списаны.' }));
    busy = false;
    asking = false;
    if (r.ok) {
      sfx('ready');
      toasts.ok(`Подарок для ${friend?.nick ?? 'друга'} отправлен`, 'Друг увидит его в чате и в журнале подарков.');
      note = '';
      item = null;
      void wallet.refresh();
      await loadJournal();
      tab = 'log';
    } else toasts.error('Подарок не отправлен', r.message);
  }
  const date = (iso: string) => new Date(iso).toLocaleDateString('ru-RU', { day: 'numeric', month: 'short' });
</script>

<Sheet title="Подарки другу" width={620} onclose={() => ui.close()}>
  <div class="g">
    <div class="tabs" role="tablist">
      <button role="tab" class="tb fx tight" class:on={tab === 'give'} aria-selected={tab === 'give'} onclick={() => (tab = 'give')}><Icon name="gift" size={15} />Подарить</button>
      <button role="tab" class="tb fx tight" class:on={tab === 'log'} aria-selected={tab === 'log'} onclick={() => (tab = 'log')}><Icon name="history" size={15} />Журнал{#if journal?.received.length}<em>{journal.received.length}</em>{/if}</button>
    </div>

    {#if tab === 'give'}
      <section class="step">
        <span class="sn">1</span><b>Кому</b>
        <div class="fr">
          {#if friends === null}
            <span class="muted">Загружаем друзей…</span>
          {:else if !friends.length}
            <span class="muted">Друзей пока нет — подарки можно дарить только друзьям.</span>
          {:else}
            {#each friends as f (f.id)}
              <button class="fb fx tight" class:on={to === f.id} aria-pressed={to === f.id} onclick={() => (to = f.id)}>
                <Avatar id={f.avatar} src={f.avatarUrl ?? null} size={28} /><span>{f.nick}</span>
              </button>
            {/each}
          {/if}
        </div>
        <small class="muted">Только друзьям, с которыми вы дружите хотя бы {lim?.friendDays ?? 3} дня.</small>
      </section>

      <section class="step">
        <span class="sn">2</span><b>Что</b>
        <div class="seg" role="radiogroup">
          <button role="radio" aria-checked={what === 'item'} class:on={what === 'item'} class="fx tight" onclick={() => (what = 'item')}><Icon name="shirt" size={15} />Вещь из Мастерской</button>
          <button role="radio" aria-checked={what === 'vords'} class:on={what === 'vords'} class="fx tight" onclick={() => (what = 'vords')}><VordMark size={16} />Ворды</button>
          {#if lim && lim.plusGift !== null}
            <button role="radio" aria-checked={what === 'plus'} class:on={what === 'plus'} class="fx tight" onclick={() => (what = 'plus')}><Icon name="crown" size={15} />{lim.plusDays} дня VORDA+</button>
          {/if}
        </div>
        {#if what === 'item'}
          <input class="q" placeholder="Найти вещь: крылья, танец, граффити…" bind:value={query} />
          <div class="grid">
            {#each shown as i (i.key)}
              <button class="it fx tight" class:on={item === i.key} aria-pressed={item === i.key} onclick={() => (item = i.key)} title="{SLOT_NAME[i.slot]} «{i.name}»" style:--rc={RARITY[i.rarity].color}>
                <ItemThumb item={i} size={56} />
                <span class="in">{i.name}</span>
                <span class="ip mono"><VordMark size={12} />{i.price}</span>
              </button>
            {:else}
              <span class="muted">{items.length ? 'Ничего не нашлось.' : 'Загружаем витрину…'}</span>
            {/each}
          </div>
          <small class="muted">Если у друга эта вещь уже есть — подарок не уйдёт, ворды не спишутся.</small>
        {:else if what === 'plus'}
          <small class="muted">
            {#if lim?.plusGift}
              Плюшка твоей VORDA+: раз в месяц подари другу {lim.plusDays} дня подписки — бесплатно. Только другу с аккаунтом старше {lim.plusAccountDays} дней и не с твоего компьютера; один подарок дней в месяц на друга.
            {:else}
              В этом месяце ты уже дарил дни VORDA+ — следующий подарок в начале месяца.
            {/if}
          </small>
        {:else}
          <div class="vs">
            {#each [10, 50, 100, 300, 500] as n (n)}
              <button class="vb fx tight mono" class:on={amount === n} onclick={() => (amount = n)}>{n}</button>
            {/each}
            <input class="vn mono" type="number" min={lim?.vordsMin ?? 10} max={lim?.vordsMax ?? 500} bind:value={amount} aria-label="Сколько вордов" />
          </div>
          <small class="muted">
            Дарятся только <b>настоящие</b> ворды — у тебя их {paid}. Бонусные подарить нельзя.
            {#if lim}В этом месяце можно подарить ещё {lim.vordsLeftMonth} {word(lim.vordsLeftMonth)}.{/if}
          </small>
        {/if}
      </section>

      <section class="step">
        <span class="sn">3</span><b>Подпись <small class="muted">— по желанию</small></b>
        <input class="q" maxlength={lim?.noteMax ?? 120} placeholder="С зимой! Увидимся в игре" bind:value={note} />
      </section>

      <div class="cta">
        <span class="sum">
          {#if friend && (what !== 'item' || chosen)}
            {friend.nick} получит {what === 'vords' ? `${amount} ${word(amount)}` : what === 'plus' ? `${lim?.plusDays ?? 3} дня VORDA+` : `«${chosen?.name}»`}{#if what !== 'plus'} · спишется <b class="mono">{cost}</b>{:else} · бесплатно{/if}
          {:else}
            Выбери друга и подарок
          {/if}
        </span>
        <button class="btn big gold fx" disabled={!ready || busy} onclick={ask}><Icon name="gift" size={18} tone="mono" />{busy ? 'Дарим…' : 'Подарить'}</button>
      </div>
      {#if lim}<small class="muted">Сегодня можно подарить ещё {lim.giftsLeftToday} из {lim.perDay}.</small>{/if}
    {:else}
      {#if !journal}
        <span class="muted">Журнал не загрузился — проверь интернет.</span>
      {:else}
        <h4>Получил</h4>
        {#each journal.received as g (g.id)}
          <div class="row"><Icon name="gift" size={16} /><span class="rt"><b>{g.title}</b> от {g.from}{#if g.note}<small>«{g.note}»</small>{/if}</span><span class="muted">{date(g.createdAt)}</span></div>
        {:else}
          <span class="muted">Пока подарков не было.</span>
        {/each}
        <h4>Подарил</h4>
        {#each journal.sent as g (g.id)}
          <div class="row" class:back={g.status === 'refunded'}><Icon name="send" size={16} /><span class="rt"><b>{g.title}</b> для {g.to}{#if g.status === 'refunded'}<small>не доставлен — ворды вернулись</small>{:else if g.note}<small>«{g.note}»</small>{/if}</span><span class="muted">{date(g.createdAt)}</span></div>
        {:else}
          <span class="muted">Ты ещё ничего не дарил.</span>
        {/each}
      {/if}
    {/if}
  </div>
</Sheet>

{#if asking && what !== 'plus'}
  <PayConfirm
    title="Подарок для {friend?.nick ?? 'друга'}"
    name={what === 'item' ? (chosen?.name ?? 'Вещь') : `${amount} ${word(amount)}`}
    sub={what === 'item' ? 'Вещь сразу появится у друга' : 'Дарятся только обычные ворды'}
    icon="gift"
    {cost}
    share={what === 'vords' ? 0 : undefined}
    payLabel="Подарить за"
    onpay={(bonus) => send(what === 'item' ? bonus : undefined)}
    onclose={() => (asking = false)}
  >
    {#if what === 'item' && chosen}<ItemThumb item={chosen} size={48} />{/if}
  </PayConfirm>
{/if}

<style>
  .btn.gold {
    color: #1a1305;
    background: linear-gradient(135deg, #fff0b3, #ffd66b 45%, #f2a93b);
    box-shadow: 0 6px 22px rgba(242, 169, 59, 0.35);
  }
  .btn.gold:disabled {
    filter: grayscale(0.6);
    box-shadow: none;
  }
  .g {
    display: grid;
    gap: 14px;
  }
  .tabs {
    display: flex;
    gap: 6px;
  }
  .tb {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    padding: 7px 14px;
    border-radius: 99px;
    color: var(--ink-2);
    background: var(--fill);
  }
  .tb.on {
    color: var(--ink);
    background: var(--ac-soft);
    box-shadow: inset 0 0 0 1px var(--ac-line);
  }
  .tb em {
    font-style: normal;
    font-size: 11px;
    padding: 0 6px;
    border-radius: 99px;
    background: var(--ac);
    color: #fff;
  }
  .step {
    display: grid;
    grid-template-columns: 26px 1fr;
    gap: 8px 10px;
    align-items: center;
  }
  .step > :not(.sn):not(b) {
    grid-column: 2;
  }
  .sn {
    display: grid;
    place-items: center;
    width: 24px;
    height: 24px;
    border-radius: 50%;
    font-size: 12px;
    font-weight: 700;
    background: var(--ac-soft);
    color: var(--ac);
  }
  .fr {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
  .fb {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    padding: 4px 12px 4px 4px;
    border-radius: 99px;
    background: var(--fill);
    border: 1px solid var(--line);
    color: var(--ink);
  }
  .fb.on,
  .it.on,
  .vb.on,
  .seg .on {
    border-color: var(--ac);
    box-shadow: 0 0 0 1px var(--ac);
    background: var(--ac-soft);
  }
  .seg {
    display: flex;
    gap: 6px;
  }
  .seg button {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    padding: 8px 14px;
    border-radius: var(--r2);
    background: var(--fill);
    border: 1px solid var(--line);
    color: var(--ink);
  }
  .q,
  .vn {
    padding: 9px 12px;
    border-radius: var(--r2);
    background: var(--fill);
    border: 1px solid var(--line);
    color: var(--ink);
  }
  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(96px, 1fr));
    gap: 8px;
    max-height: 300px;
    overflow-y: auto;
    padding: 2px;
  }
  .it {
    display: grid;
    justify-items: center;
    gap: 3px;
    padding: 8px 4px;
    border-radius: 12px;
    background: var(--fill);
    border: 1px solid var(--line);
    color: var(--ink);
    box-shadow: inset 0 -2px 0 var(--rc);
  }
  .in {
    font-size: 11px;
    line-height: 1.2;
    text-align: center;
  }
  .ip {
    display: inline-flex;
    align-items: center;
    gap: 3px;
    font-size: 12px;
    color: var(--ink-2);
  }
  .vs {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
  .vb {
    padding: 8px 14px;
    border-radius: var(--r2);
    background: var(--fill);
    border: 1px solid var(--line);
    color: var(--ink);
  }
  .vn {
    width: 96px;
  }
  .cta {
    display: flex;
    align-items: center;
    gap: 12px;
    padding-top: 6px;
    border-top: 1px solid var(--line);
  }
  .sum {
    flex: 1;
    color: var(--ink-2);
  }
  h4 {
    margin: 6px 0 0;
    font-size: 13px;
    color: var(--ink-3);
  }
  .row {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 8px 10px;
    border-radius: var(--r2);
    background: var(--fill);
  }
  .row.back {
    opacity: 0.6;
  }
  .rt {
    display: grid;
    flex: 1;
  }
  .rt small {
    color: var(--ink-3);
  }
</style>
