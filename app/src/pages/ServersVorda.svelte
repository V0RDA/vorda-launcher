<script lang="ts">
  // «Серверы VORDA» во вкладке «Миры». Свои серверы за прокси VORDA: крупная карточка
  // открытого сервера (онлайн с сайта, пинг, «Играть» — лаунчер сам ставит версию и входит с пропуском) и размытые
  // карточки «Скоро» с замком. Привилегии анархии — за ворды, выдаёт только сервер (site/lib/servers.mjs).
  import Icon from '$lib/icons/Icon.svelte';
  import { plural } from '$lib/logic/text';
  import Sheet from '$lib/components/Sheet.svelte';
  import ServerArt from '$lib/servers/ServerArt.svelte';
  import * as api from '$lib/servers/api';
  import { activeRank, onlineText, pendingKits, pingTone, untilText, requestKey, wipeText, type Ping, type PlayPhase, type Product, type Shop, type VordaServer } from '$lib/servers/logic';
  import { wallet } from '$lib/state/wallet.svelte';
  import { toasts } from '$lib/state/toasts.svelte';

  // Сверка с 1.x (29.11): «Скопировать адрес» был у миров VORDA в 1.x — для входа из другого лаунчера или с телефона
  async function copyAddress(s: VordaServer) {
    try {
      await navigator.clipboard.writeText(s.address!);
      toasts.ok('Адрес скопирован', s.address!);
    } catch {
      toasts.error('Не получилось скопировать', s.address!);
    }
  }

  let list = $state<VordaServer[] | null>(null);
  let error = $state('');
  let pings = $state<Record<string, Ping | null>>({});
  let phase = $state<Record<string, PlayPhase>>({});
  let playError = $state<Record<string, string>>({});
  let shopFor = $state<VordaServer | null>(null);
  let shop = $state<Shop | null>(null);
  let shopError = $state('');
  let confirm = $state<{ product: Product; key: string } | null>(null);
  let buying = $state(false);
  let bought = $state('');

  const open = $derived((list ?? []).filter((s) => s.state !== 'soon' || s.ready));
  const soon = $derived((list ?? []).filter((s) => s.state === 'soon' && !s.ready));

  async function load() {
    error = '';
    try {
      list = await api.servers();
      for (const s of list) if (s.address) void measure(s);
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
      list = list ?? [];
    }
  }
  async function measure(s: VordaServer) {
    try {
      pings[s.id] = await api.ping(s.address!);
    } catch {
      pings[s.id] = null;
    }
  }
  async function play(s: VordaServer) {
    playError[s.id] = '';
    phase[s.id] = 'preparing';
    try {
      await api.play(s.id);
    } catch (e) {
      phase[s.id] = 'failed';
      playError[s.id] = e instanceof Error ? e.message : String(e);
    }
  }
  async function openShop(s: VordaServer) {
    shopFor = s;
    shop = null;
    shopError = '';
    bought = '';
    confirm = null;
    try {
      shop = await api.shop(s.id);
    } catch (e) {
      shopError = e instanceof Error ? e.message : String(e);
    }
  }
  async function buy() {
    if (!shopFor || !confirm || buying) return;
    buying = true;
    shopError = '';
    try {
      // Ключ — на всё подтверждение: двойное нажатие или повтор после обрыва сети не спишет дважды.
      await api.buy(shopFor.id, confirm.product.id, confirm.key);
      bought = confirm.product.name;
      confirm = null;
      shop = await api.shop(shopFor.id);
      void wallet.refresh();
    } catch (e) {
      shopError = e instanceof Error ? e.message : String(e);
    } finally {
      buying = false;
    }
  }

  $effect(() => {
    void load();
    let stop: (() => void) | null = null;
    let dead = false;
    void api
      .onPlay((e) => {
        phase[e.id] = e.phase;
        playError[e.id] = e.error ?? '';
      })
      .then((u) => (dead ? u() : (stop = u)));
    return () => {
      dead = true;
      stop?.();
    };
  });

  const rank = $derived(activeRank(shop));
  const kits = $derived(pendingKits(shop));
  const ranks = $derived((shop?.products ?? []).filter((p) => p.kind === 'rank'));
  const packs = $derived((shop?.products ?? []).filter((p) => p.kind === 'kit'));
  const cases = $derived((shop?.products ?? []).filter((p) => p.kind === 'case'));
  const items = $derived((shop?.products ?? []).filter((p) => p.kind === 'item'));
</script>

<section class="vs" aria-label="Серверы VORDA">
  <div class="head">
    <h2 class="disp">Серверы VORDA</h2>
    <span class="muted">С лицензией и без — вход через аккаунт VORDA, ник защищён</span>
  </div>

  {#if list === null}
    <div class="hero panel skeleton" aria-busy="true"></div>
  {:else if error && !list.length}
    <div class="panel err">
      <Icon name="alert" size={18} />
      <span>{error}</span>
      <button class="btn fx" onclick={load}><Icon name="refresh" size={16} />Ещё раз</button>
    </div>
  {/if}

  {#each open as s (s.id)}
    {@const p = pings[s.id] ?? null}
    {@const ph = phase[s.id] ?? 'idle'}
    {@const soonHero = s.state === 'soon'}
    <article class="hero panel hover-parallax" class:locked={soonHero} style="--a:{s.accent}">
      <ServerArt seed={s.id} accent={s.accent} still={soonHero} />
      <div class="body" class:blur={soonHero}>
        <div class="kicker">
          <span class="tag" style="--tc:{s.accent}">{s.mode}</span>
          {#if s.minecraft}<span class="ver">Minecraft {s.minecraft}</span>{/if}
        </div>
        <h3 class="disp name">{s.name}</h3>
        <p class="tagline">{s.tagline}</p>
        {#if s.features.length}
          <ul class="feats">
            {#each s.features as f (f)}<li>{f}</li>{/each}
          </ul>
        {/if}
        <div class="row">
          <span class="stat" title="Онлайн по данным прокси">
            <span class="dot {s.state === 'open' && (p || s.up) ? 'ok' : ''}"></span>{onlineText(s, p)}
          </span>
          {#if s.state === 'open'}
            <span class="stat {pingTone(p?.ms ?? null)}" title="Задержка до сервера">
              <Icon name="gauge" size={14} />{p ? `${p.ms} мс` : '—'}
            </span>
          {/if}
          {#if s.state !== 'soon' && wipeText(s.wipeAt)}
            <span class="stat" title="Вайп — новый сезон: мир и вещи начнутся заново, покупки за ворды остаются"><Icon name="clock" size={14} />{wipeText(s.wipeAt)}</span>
          {/if}
          <span class="grow"></span>
          {#if s.shop && s.state === 'open'}
            <button class="btn fx" onclick={() => openShop(s)}><Icon name="crown" size={16} />Привилегии</button>
          {/if}
          {#if s.state === 'open' && s.address}
            <button class="ibtn fx" onclick={() => copyAddress(s)} aria-label="Скопировать адрес {s.address}" title="Скопировать адрес"><Icon name="copy" size={16} /></button>
          {/if}
          {#if s.state === 'open'}
            <button class="btn primary play fx" disabled={ph === 'preparing'} onclick={() => play(s)}>
              {#if ph === 'preparing'}<span class="spin"></span>Готовим игру…{:else if ph === 'playing'}<Icon name="play" size={16} />В игре{:else}<Icon name="play" size={18} />Играть{/if}
            </button>
          {:else}
            <span class="tag">Закрыт — загляни позже</span>
          {/if}
        </div>
        {#if playError[s.id]}<p class="perr" role="alert"><Icon name="alert" size={14} />{playError[s.id]}</p>{/if}
        {#if ph === 'preparing'}<p class="hint">Лаунчер ставит Minecraft {s.minecraft}, Fabric и VORDA Nexus, потом сам зайдёт на сервер.</p>{/if}
      </div>
      {#if soonHero}
        <div class="lock"><Icon name="lock" size={22} /><b>Скоро</b><span>{s.name} готовится к открытию</span></div>
      {/if}
    </article>
  {/each}

  {#if soon.length}
    <div class="soon-grid">
      {#each soon as s (s.id)}
        <article class="soon panel" style="--a:{s.accent}" aria-label="Скоро: {s.mode.toLowerCase()} сервер">
          <ServerArt seed={s.id} accent={s.accent} embers={false} still />
          <div class="sb blur" aria-hidden="true">
            <b class="disp">{s.name}</b>
            <span>{s.genre}</span>
          </div>
          <div class="lock small"><Icon name="lock" size={18} /><b>Скоро</b><span>{s.mode} сервер</span></div>
        </article>
      {/each}
    </div>
  {/if}
</section>

{#if shopFor}
  <Sheet title="Привилегии · {shopFor.name}" width={480} onclose={() => (shopFor = null)}>
    <div class="shop">
      <p class="note">
        Только удобство и внешний вид: без полёта, бессмертия и брони лучше железа. Выдаёт сам сервер после оплаты вордами — заходи
        в игру, ранг появится сразу, наборы, ключи и предметы — командой <span class="kbd">/kit</span>. Всё из кейсов и предметы
        добываются и игрой: донат — быстрее, но не единственный путь. Шансы кейсов открыты в игре.
      </p>
      {#if rank}
        <div class="mine panel"><Icon name="crown" size={18} /><span>Твой ранг: <b>{rank.product.name}</b> {untilText(rank.until)}</span></div>
      {/if}
      {#if kits}
        <div class="mine panel"><Icon name="gift" size={18} /><span>Ждёт выдачи: <b>{kits}</b> — <span class="kbd">/kit</span> в игре</span></div>
      {/if}
      {#if bought}<p class="okmsg" role="status"><Icon name="check" size={16} />«{bought}» куплено. Заходи на сервер.</p>{/if}
      {#if shopError}<p class="perr" role="alert"><Icon name="alert" size={14} />{shopError}</p>{/if}
      {#if !shop && !shopError}<div class="skeleton panel" style="height:160px"></div>{/if}
      {#if shop}
        <h3 class="lbl">Ранги на 30 дней</h3>
        <div class="cards">
          {#each ranks as p (p.id)}
            <div class="pc panel" class:top={p.tier === 3}>
              <div class="ph"><b class="disp">{p.name}</b><span class="price">{p.price} <Icon name="vord" size={14} /></span></div>
              <ul>{#each p.perks as k (k)}<li>{k}</li>{/each}</ul>
              <button class="btn fx" onclick={() => (confirm = { product: p, key: requestKey() })}>Купить</button>
            </div>
          {/each}
        </div>
        {#each [{ title: 'Наборы (один раз)', list: packs }, { title: 'Кейсы · открываются у алтаря на спавне', list: cases }, { title: 'Предметы', list: items }] as sec (sec.title)}
          {#if sec.list.length}
            <h3 class="lbl">{sec.title}</h3>
            <div class="cards">
              {#each sec.list as p (p.id)}
                <div class="pc panel">
                  <div class="ph"><b class="disp">{p.name}</b><span class="price">{p.price} <Icon name="vord" size={14} /></span></div>
                  <ul>{#each p.perks as k (k)}<li>{k}</li>{/each}</ul>
                  <button class="btn fx" onclick={() => (confirm = { product: p, key: requestKey() })}>Купить</button>
                </div>
              {/each}
            </div>
          {/if}
        {/each}
      {/if}
      {#if confirm}
        <div class="confirm panel" role="dialog" aria-label="Подтверждение покупки">
          <span>Купить <b>«{confirm.product.name}»</b> за <b>{confirm.product.price} {plural(confirm.product.price, ['ворд', 'ворда', 'вордов'])}</b>{confirm.product.days ? ` на ${confirm.product.days} дней` : ''}?</span>
          <div class="cb">
            <button class="btn fx" onclick={() => (confirm = null)} disabled={buying}>Отмена</button>
            <button class="btn primary fx" onclick={buy} disabled={buying}>{buying ? 'Покупаем…' : 'Купить'}</button>
          </div>
        </div>
      {/if}
    </div>
  </Sheet>
{/if}

<style>
  .vs {
    display: grid;
    gap: 12px;
  }
  .head {
    display: flex;
    align-items: baseline;
    gap: 12px;
    flex-wrap: wrap;
  }
  .head h2 {
    font-size: 18px;
    font-weight: 700;
  }
  .head .muted {
    font-size: 12.5px;
  }
  .hero {
    position: relative;
    min-height: 268px;
    overflow: hidden;
    border-color: color-mix(in srgb, var(--a) 30%, var(--line));
  }
  .hero.skeleton {
    min-height: 268px;
  }
  .body {
    position: relative;
    display: grid;
    gap: 10px;
    padding: 24px 28px;
    max-width: 640px;
  }
  .kicker {
    display: flex;
    align-items: center;
    gap: 10px;
  }
  .kicker .tag {
    background: color-mix(in srgb, var(--tc) 22%, transparent);
    color: color-mix(in srgb, var(--tc) 70%, #fff);
    border-color: color-mix(in srgb, var(--tc) 40%, transparent);
  }
  .ver {
    font-size: 12px;
    color: var(--ink-3);
    font-family: var(--f-mono);
  }
  .name {
    font-size: 34px;
    font-weight: 800;
    letter-spacing: -0.01em;
    line-height: 1.05;
  }
  .tagline {
    font-size: 14px;
    color: var(--ink-2);
    max-width: 520px;
  }
  .feats {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    list-style: none;
    padding: 0;
    margin: 2px 0 4px;
  }
  .feats li {
    font-size: 12px;
    padding: 4px 9px;
    border-radius: 999px;
    background: var(--fill);
    border: 1px solid var(--line);
    color: var(--ink-2);
  }
  .row {
    display: flex;
    align-items: center;
    gap: 10px;
    flex-wrap: wrap;
  }
  .grow {
    flex: 1;
  }
  .stat {
    display: inline-flex;
    align-items: center;
    gap: 7px;
    font-size: 13px;
    color: var(--ink-2);
    padding: 6px 10px;
    border-radius: var(--r1);
    background: var(--fill);
  }
  .stat.ok {
    color: var(--ok);
  }
  .stat.warn {
    color: var(--warn);
  }
  .stat.bad {
    color: var(--bad);
  }
  .play {
    min-width: 150px;
    justify-content: center;
    font-size: 15px;
    padding-inline: 22px;
  }
  .spin {
    width: 14px;
    height: 14px;
    border: 2px solid currentColor;
    border-right-color: transparent;
    border-radius: 50%;
    animation: spin 0.8s linear infinite;
  }
  @keyframes spin {
    to {
      transform: rotate(360deg);
    }
  }
  .hint {
    font-size: 12.5px;
    color: var(--ink-3);
  }
  .perr {
    display: flex;
    align-items: center;
    gap: 6px;
    font-size: 13px;
    color: var(--bad);
  }
  .err {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 14px 16px;
    color: var(--ink-2);
  }
  .err span {
    flex: 1;
  }
  .blur {
    filter: blur(7px);
    opacity: 0.55;
    user-select: none;
    pointer-events: none;
  }
  .lock {
    position: absolute;
    inset: 0;
    display: grid;
    place-content: center;
    justify-items: center;
    gap: 6px;
    text-align: center;
    background: rgba(6, 7, 10, 0.28);
  }
  .lock :global(svg) {
    color: color-mix(in srgb, var(--a) 60%, #fff);
  }
  .lock b {
    font-family: var(--f-disp);
    font-size: 20px;
    letter-spacing: 0.02em;
  }
  .lock span {
    font-size: 12.5px;
    color: var(--ink-3);
  }
  .lock.small b {
    font-size: 15px;
  }
  .soon-grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(190px, 1fr));
    gap: 10px;
  }
  .soon {
    position: relative;
    height: 132px;
    overflow: hidden;
  }
  .sb {
    position: relative;
    display: grid;
    gap: 2px;
    padding: 14px;
  }
  .sb b {
    font-size: 15px;
  }
  .sb span {
    font-size: 12px;
  }
  .shop {
    display: grid;
    gap: 12px;
    padding-bottom: 24px;
  }
  .note {
    font-size: 12.5px;
    color: var(--ink-3);
    line-height: 1.5;
  }
  .mine {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 10px 12px;
    font-size: 13px;
  }
  .okmsg {
    display: flex;
    align-items: center;
    gap: 6px;
    color: var(--ok);
    font-size: 13px;
  }
  .cards {
    display: grid;
    gap: 8px;
  }
  .pc {
    display: grid;
    gap: 8px;
    padding: 12px 14px;
  }
  .pc.top {
    border-color: var(--ac-line);
  }
  .ph {
    display: flex;
    align-items: center;
    justify-content: space-between;
  }
  .ph b {
    font-size: 15px;
  }
  .price {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    font-weight: 700;
    color: var(--ac);
  }
  .pc ul {
    margin: 0;
    padding-left: 18px;
    font-size: 12.5px;
    color: var(--ink-2);
    display: grid;
    gap: 2px;
  }
  .pc .btn {
    justify-self: start;
  }
  .confirm {
    position: sticky;
    bottom: 12px;
    display: grid;
    gap: 10px;
    padding: 14px;
    background: var(--glass-solid);
    border-color: var(--ac-line);
    font-size: 13.5px;
  }
  .cb {
    display: flex;
    gap: 8px;
    justify-content: flex-end;
  }
  @media (prefers-reduced-motion: reduce) {
    .spin {
      animation-duration: 2.4s;
    }
  }
</style>
