<script lang="ts">
  // Свой «Сервер 24/7» (вкладка «Сервер 24/7», L15): состояние и «Разбудить / Усыпить», консоль, игроки, файлы,
  // бэкапы, мир с ПК, друзья, тариф и часы игры, удаление. Всё через сайт (site/lib/hosting.mjs, console.mjs);
  // часы игры оплачиваются вордами с общего баланса. Без тяжёлых эффектов: опрос состояния только пока окно видно.
  import Icon from '../icons/Icon.svelte';
  import Tabs from '../components/Tabs.svelte';
  import VordMark from '../components/VordMark.svelte';
  import Dialog from '../workshop/Dialog.svelte';
  import WalletSheet from '../workshop/WalletSheet.svelte';
  import HostArt from './HostArt.svelte';
  import HostConsole from './HostConsole.svelte';
  import HostFiles from './HostFiles.svelte';
  import HostWorld from './HostWorld.svelte';
  import HostFriends from './HostFriends.svelte';
  import HostPlayers from './HostPlayers.svelte';
  import HostBackups from './HostBackups.svelte';
  import Switch from '../components/Switch.svelte';
  import { call, type HostServer } from '../bridge';
  import { toasts } from '../state/toasts.svelte';
  import { wallet } from '../state/wallet.svelte';
  import { sfx } from '../sound/audio';
  import { STEPS, costOf, hoursText, sizeText, statusOf, stepIndex } from './logic';
  import { vords } from '../workshop/catalog';

  type Tab = 'overview' | 'console' | 'players' | 'files' | 'backups' | 'world' | 'friends';
  let { server: first, onback, onchange, ondeleted }: { server: HostServer; onback: () => void; onchange?: (s: HostServer) => void; ondeleted?: () => void } = $props();

  // svelte-ignore state_referenced_locally
  let s = $state<HostServer>(first);
  let tab = $state<Tab>('overview');
  let busy = $state<'start' | 'stop' | 'hours' | null>(null);
  let own = $state<number | null>(null);
  let walletOpen = $state(false);
  let need = $state(0);
  let del = $state<{ sure: boolean; busy: boolean } | null>(null);

  const st = $derived(statusOf(s));
  const when = (iso: string) => new Date(iso).toLocaleString('ru-RU', { day: 'numeric', month: 'short', hour: '2-digit', minute: '2-digit' });
  const on = $derived(s.state === 'running' || s.state === 'starting');
  const step = $derived(stepIndex(s));
  const TABS = $derived([
    { id: 'overview' as const, label: 'Обзор', icon: 'server' as const },
    { id: 'console' as const, label: 'Консоль', icon: 'terminal' as const },
    { id: 'players' as const, label: 'Игроки', icon: 'user' as const, badge: s.state === 'running' && s.players ? s.players : undefined },
    { id: 'files' as const, label: 'Файлы', icon: 'folder' as const },
    { id: 'backups' as const, label: 'Бэкапы', icon: 'history' as const },
    { id: 'world' as const, label: 'Мир с ПК', icon: 'upload' as const },
    { id: 'friends' as const, label: 'Друзья', icon: 'friends' as const },
  ]);

  function set(x: HostServer) {
    s = x;
    onchange?.(x);
  }
  async function refresh() {
    const x = await call('hosting_get', { id: s.id }).catch(() => null);
    if (x) set(x);
  }
  // Пока сервер просыпается или засыпает — раз в 3 с, иначе раз в 20 с; окно свёрнуто — не опрашиваем.
  $effect(() => {
    const fast = s.state === 'starting' || s.state === 'stopping' || s.state === 'creating';
    const t = setInterval(() => document.visibilityState === 'visible' && void refresh(), fast ? 3000 : 20_000);
    return () => clearInterval(t);
  });

  async function start() {
    busy = 'start';
    const r = await call('hosting_start', { id: s.id }).catch((e) => ({ ok: false as const, message: String(e?.message ?? e), code: 'error' as const }));
    busy = null;
    if (r.ok) {
      set(r.value);
      sfx('wake');
      toasts.ok('Сервер просыпается', 'Пара минут — и он в сети. Оплата начнётся, когда Minecraft запустится.');
    } else if (r.code === 'short') {
      need = costOf(s, 1);
      walletOpen = true;
      toasts.error('Не хватает вордов', r.message);
    } else toasts.error('Сервер не проснулся', r.message);
  }
  async function stop() {
    busy = 'stop';
    const r = await call('hosting_stop', { id: s.id }).catch((e) => ({ ok: false as const, message: String(e?.message ?? e) }));
    busy = null;
    if (r.ok) {
      set(r.value);
      sfx('sleep');
      toasts.ok('Сервер засыпает', 'Мир сохраняется. Пока сервер спит, ворды не списываются.');
    } else toasts.error('Сервер не уснул', r.message);
  }
  async function copy() {
    if (!s.address) return;
    await navigator.clipboard?.writeText(s.address).catch(() => {});
    sfx('copy');
    toasts.ok('Адрес скопирован', `${s.address} — в Minecraft: «Сетевая игра» → «По адресу».`);
  }
  // Пакеты часов (22.11; правило 26.11): часы — запас, списывается каждый начатый час игры; во сне — ничего
  async function addHours(hours: number | null) {
    const h = Math.floor(Number(hours));
    if (!(h >= 1 && h <= 500)) return toasts.error('Сколько часов?', 'От 1 до 500.');
    busy = 'hours';
    const r = await call('hosting_hours', { id: s.id, hours: h }).catch((e) => ({ ok: false as const, message: String(e?.message ?? e), code: 'error' as const }));
    busy = null;
    if (r.ok) {
      set(r.value);
      own = null;
      sfx('ready');
      toasts.ok(`+${h} ч в запасе`, 'Платишь только за часы игры. Спит — не платишь.');
    } else if (r.code === 'short') {
      need = Math.max(wallet.prices.topupMin, costOf(s, Math.min(h, 10)));
      walletOpen = true;
    } else toasts.error('Часы не добавились', r.message);
  }
  async function renew(on: boolean) {
    const r = await call('hosting_renew', { id: s.id, on, hours: s.renewHours || 3 }).catch((e) => ({ ok: false as const, message: String(e?.message ?? e) }));
    if (r.ok) set(r.value);
    else toasts.error('Не сохранилось', r.message);
  }
  async function remove() {
    if (!del?.sure) return;
    del = { ...del, busy: true };
    const r = await call('hosting_delete', { id: s.id }).catch((e) => ({ ok: false as const, message: String(e?.message ?? e) }));
    if (!r.ok) {
      del = { sure: true, busy: false };
      return toasts.error('Сервер не удалился', r.message);
    }
    del = null;
    sfx('back');
    toasts.ok('Сервер удалён', `«${s.name}» и его мир удалены. Ворды за него больше не списываются.`);
    ondeleted?.();
  }
</script>

<section class="hp" aria-label="Сервер {s.name}">
  <header class="top">
    <button class="btn sm ghost fx" onclick={onback}><Icon name="back" size={16} />Все серверы</button>
    <div class="ttl">
      <h1 class="disp">{s.name}</h1>
      <span class="tag {st.tone === 'idle' ? '' : st.tone}"><span class="dot {st.tone === 'idle' ? '' : st.tone}"></span>{st.label}</span>
    </div>
  </header>

  <Tabs tabs={TABS} bind:value={tab} label="Разделы сервера" />

  {#if tab === 'overview'}
    <div class="ov">
      <div class="panel hero t-{st.tone}">
        <HostArt tone={st.tone} size={88} />
        <div class="hs">
          <span class="lbl">Сейчас</span>
          <b class="disp state">{st.label}</b>
          <span class="muted">«{s.plan.name}» · {s.minecraft ? `Minecraft ${s.minecraft}` : 'Minecraft'}{s.core ? ` · ${s.core === 'paper' ? 'Paper' : s.core === 'vanilla' ? 'ванилла' : s.core}` : ''}{s.packName ? ` · ${s.packName}` : ''}</span>
          {#if s.state === 'running'}
            <span class="pl"><span class="meter" aria-hidden="true"><i style:transform="scaleX({Math.min(1, s.players / Math.max(1, s.plan.players))})"></i></span>Игроков {s.players} из {s.plan.players}</span>
          {/if}
        </div>
        <div class="ha">
          {#if s.address}
            <button class="addr fx" onclick={copy} title="Скопировать адрес">
              <span class="muted">Адрес</span>
              <b class="mono">{s.address}</b>
              <Icon name="copy" size={16} />
            </button>
          {/if}
          {#if s.state === 'sleeping' || (s.state === 'error' && s.stage === 'failed')}
            <button class="btn primary fx" disabled={!!busy} onclick={start}><Icon name="play" size={18} />{busy === 'start' ? 'Будим…' : s.stage === 'failed' ? 'Построить заново' : 'Разбудить'}</button>
          {:else if on}
            <button class="btn fx" disabled={!!busy} onclick={stop}><Icon name="sleep" size={18} />{busy === 'stop' ? 'Усыпляем…' : 'Усыпить'}</button>
          {/if}
        </div>
      </div>

      {#if s.state === 'starting' || s.state === 'creating' || s.stage === 'failed'}
        <div class="panel card steps" aria-label="Ход запуска">
          <ol>
            {#each STEPS as x, i (x.id)}
              <li class:done={i < step} class:now={i === step} class:bad={s.stage === 'problem' && i === step}>
                <span class="n">{#if i < step}<Icon name="check" size={12} />{:else}{i + 1}{/if}</span>{x.label}
              </li>
            {/each}
          </ol>
          {#if s.error}<p class="err"><Icon name="alert" size={14} />{s.error}</p>{:else}<p class="muted">Пока сервер запускается, ворды не списываются. Обычно это 2–5 минут, первый запуск сборки — до 15.</p>{/if}
        </div>
      {/if}

      <div class="panel card">
        <h2 class="lbl">Часы игры</h2>
        {#if s.plan.id === 'trial'}
          <div class="big">{s.freeMinutes > 0 ? `${hoursText(s.freeMinutes)} бесплатно` : 'Пробные часы закончились'}</div>
          <p class="muted small">Пробный сервер — 2 часа бесплатно. Понравилось — создай сервер на «Старте» или мощнее.</p>
        {:else}
          <div class="big">{s.hoursLeft} ч в запасе{#if s.paidMinutes > 0}<span class="muted pm"> + {s.paidMinutes} мин оплачено</span>{/if}</div>
          <p class="muted small">
            {#if s.freeMinutes > 0}Бесплатных минут: {s.freeMinutes}. {/if}Платишь только за часы игры: час списывается, когда начался. Спит — не платишь, остаток начатого часа подождёт. На балансе <VordMark size={13} /> {vords(wallet.balance)} — хватит примерно на {hoursText(s.playMinutes)}.
          </p>
          <div class="hrs" role="group" aria-label="Купить часы">
            {#each [1, 3, 5, 10, 24] as h (h)}
              <button class="chip fx" disabled={!!busy} onclick={() => addHours(h)}>+{h} ч<span class="muted"> · {vords(costOf(s, h))}</span></button>
            {/each}
            <span class="own">
              <input class="input sm mono" type="number" min="1" max="500" placeholder="Своё" bind:value={own} aria-label="Своё число часов" />
              <button class="btn sm fx" disabled={!own || !!busy} onclick={() => addHours(own)}>Купить</button>
            </span>
          </div>
          <Switch checked={s.autoRenew} label="Автопродление" hint={s.autoRenew ? `Кончатся часы — добавим ${s.renewHours} ч и спишем следующий час, только если сервер играет` : 'Выключено: кончатся часы — сервер уснёт и сохранит мир'} onchange={renew} />
        {/if}
        {#if s.state === 'sleeping' && (s.archived || s.world)}
          <!-- 26.11: мир вне машины — честно, что с ним и что будет при пробуждении -->
          <p class="muted small keep"><Icon name="clock" size={13} />Сервер спит, мир сохранён{s.world ? ` ${when(s.world.savedAt)}` : ''}{s.world?.size ? ` (${sizeText(s.world.size)})` : ''}{s.storageUntil ? ` и хранится до ${when(s.storageUntil)}` : ''}.{#if s.archived} Машина освобождена — сон ничего не стоит. Проснётся на пару минут дольше обычного: новая машина поставит сборку и вернёт мир.{/if}</p>
        {:else if s.state === 'sleeping'}<p class="muted small keep"><Icon name="clock" size={13} />Спящий сервер хранится {s.sleepKeepHours} ч{s.storageUntil ? ` — до ${when(s.storageUntil)}` : ''}, потом удаляется вместе с миром.</p>{/if}
      </div>

      <div class="panel card">
        <h2 class="lbl">Тариф</h2>
        <div class="big">«{s.plan.name}»</div>
        <ul class="kv">
          <li><Icon name="memory" size={15} />{s.plan.ram} ГБ памяти</li>
          <li><Icon name="friends" size={15} />до {s.plan.players} игроков</li>
          <li><Icon name="vord" size={15} />{s.plan.id === 'trial' ? 'после бесплатных часов — ' : ''}{vords(s.perHour)} в час{#if wallet.plus}<span class="muted"> · с VORDA+</span>{:else if s.plan.perHourPlus && s.plan.perHourPlus < s.plan.perHour}<span class="muted"> · с VORDA+ {s.plan.perHourPlus}</span>{/if}</li>
        </ul>
        <p class="muted small">Платишь только за часы игры. Спит — не платишь. Запуск — бесплатно.</p>
      </div>

      <div class="panel card">
        <h2 class="lbl">Доступ и мир</h2>
        <ul class="kv">
          <li><Icon name="shield" size={15} />{s.access === 'everyone' ? 'Пускает всех по адресу' : 'Пускает тебя и друзей VORDA'}</li>
          {#if s.storageUntil}<li><Icon name="clock" size={15} />Мир хранится до {new Date(s.storageUntil).toLocaleString('ru-RU', { day: 'numeric', month: 'short', hour: '2-digit', minute: '2-digit' })}</li>{:else}<li><Icon name="clock" size={15} />Спящий сервер хранится {s.sleepKeepHours} ч</li>{/if}
          {#if s.lastStartedAt}<li><Icon name="history" size={15} />Запуск {new Date(s.lastStartedAt).toLocaleString('ru-RU', { day: 'numeric', month: 'long', hour: '2-digit', minute: '2-digit' })}</li>{/if}
        </ul>
        {#if s.suspended}<p class="err"><Icon name="alert" size={14} />Ворды закончились, сервер уснул. Мир сохранён — пополни баланс и разбуди.</p>{/if}
        {#if s.state === 'sleeping'}<p class="muted small">Друзья будят сервер сами: просто заходят по адресу. Платит хозяин.</p>{/if}
        <div class="links">
          <button class="chip fx" onclick={() => (tab = 'friends')}><Icon name="friends" size={14} />Позвать друзей</button>
          <button class="chip fx" onclick={() => (tab = 'world')}><Icon name="upload" size={14} />Свой мир с ПК</button>
        </div>
      </div>

      <div class="danger">
        <button class="link bad" onclick={() => (del = { sure: false, busy: false })}><Icon name="trash" size={14} />Удалить сервер</button>
      </div>
    </div>
  {:else if tab === 'console'}
    <HostConsole {s} />
  {:else if tab === 'players'}
    <HostPlayers {s} onwake={start} onfriends={() => (tab = 'friends')} />
  {:else if tab === 'files'}
    <HostFiles {s} onwake={start} />
  {:else if tab === 'backups'}
    <HostBackups {s} onwake={start} onworld={() => (tab = 'world')} />
  {:else if tab === 'world'}
    <HostWorld {s} />
  {:else}
    <HostFriends {s} onchange={set} />
  {/if}
</section>

{#if walletOpen}
  <WalletSheet {need} onclose={() => ((walletOpen = false), void refresh())} />
{/if}
{#if del}
  <Dialog title="Удалить «{s.name}»?" width={440} busy={del.busy} onclose={() => (del = null)}>
    <div class="dd">
      <p>Сервер и его мир удалятся навсегда, вместе с бэкапами. Вернуть их не получится.</p>
      <p class="muted small">Ворды за прошлую игру не возвращаются, новые не списываются.</p>
      <label class="sure"><input type="checkbox" bind:checked={del.sure} />Да, мир мне больше не нужен</label>
      <div class="da">
        <button class="btn ghost fx" disabled={del.busy} onclick={() => (del = null)}>Оставить</button>
        <button class="btn danger fx" disabled={!del.sure || del.busy} onclick={remove}><Icon name="trash" size={16} />{del.busy ? 'Удаляем…' : 'Удалить навсегда'}</button>
      </div>
    </div>
  </Dialog>
{/if}

<style>
  .hp {
    display: grid;
    gap: 16px;
    align-content: start;
  }
  .top {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 12px 16px;
  }
  .ttl {
    flex: 1;
    min-width: 0;
    display: flex;
    align-items: center;
    gap: 12px;
  }
  h1 {
    font-size: 26px;
    font-weight: 800;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .ov {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: 14px;
  }
  .hero {
    grid-column: 1 / -1;
    display: flex;
    align-items: center;
    gap: 20px;
    padding: 18px 20px;
    border-radius: 18px;
    background:
      radial-gradient(ellipse 50% 120% at 0% 50%, color-mix(in srgb, var(--tc) 14%, transparent), transparent 70%),
      rgba(14, 16, 22, 0.9);
    animation: pop var(--t-el) var(--ease) both;
  }
  .hero {
    --tc: var(--ok);
  }
  .hero.t-warn {
    --tc: var(--warn);
  }
  .hero.t-bad {
    --tc: var(--bad);
  }
  .hero.t-idle {
    --tc: var(--ink-4);
  }
  .hs {
    flex: 1;
    display: grid;
    gap: 4px;
    min-width: 0;
  }
  .state {
    font-size: 24px;
    font-weight: 800;
    color: var(--tc);
  }
  .t-idle .state {
    color: var(--ink);
  }
  .pl {
    display: flex;
    align-items: center;
    gap: 10px;
    margin-top: 4px;
    font-size: 13px;
    color: var(--ink-2);
  }
  .meter {
    position: relative;
    width: 120px;
    height: 6px;
    border-radius: 99px;
    overflow: hidden;
    background: var(--fill-2);
  }
  .meter i {
    position: absolute;
    inset: 0;
    transform-origin: left;
    border-radius: inherit;
    background: var(--ok);
    transition: transform var(--t-el) var(--ease);
  }
  .ha {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: flex-end;
    gap: 10px;
  }
  .addr {
    display: grid;
    grid-template-columns: auto auto;
    grid-template-rows: auto auto;
    align-items: center;
    column-gap: 10px;
    padding: 8px 12px;
    border-radius: 12px;
    background: var(--fill);
    border: 1px solid var(--line);
    text-align: left;
  }
  .addr .muted {
    font-size: 11px;
    grid-column: 1;
  }
  .addr b {
    grid-column: 1;
    font-size: 15px;
  }
  .addr :global(svg) {
    grid-column: 2;
    grid-row: 1 / 3;
    color: var(--ink-3);
  }
  .addr:hover {
    border-color: var(--line-2);
  }
  .card {
    display: grid;
    gap: 10px;
    align-content: start;
    padding: 16px;
  }
  .steps {
    grid-column: 1 / -1;
  }
  ol {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    list-style: none;
  }
  ol li {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 6px 12px 6px 6px;
    border-radius: 99px;
    background: var(--fill);
    color: var(--ink-3);
    font-size: 13px;
  }
  .n {
    display: grid;
    place-items: center;
    width: 22px;
    height: 22px;
    border-radius: 50%;
    background: var(--fill-2);
    font-size: 12px;
    font-weight: 700;
  }
  li.done {
    color: var(--ink-2);
  }
  li.done .n {
    background: var(--ok-soft);
    color: var(--ok);
  }
  li.now {
    color: var(--ink);
    box-shadow: inset 0 0 0 1px var(--ac-line);
  }
  li.now .n {
    background: var(--ac);
    color: var(--ac-ink);
    animation: pulse 1.6s ease-in-out infinite;
  }
  li.bad .n {
    background: var(--bad);
    animation: none;
  }
  .big {
    font-size: 20px;
    font-weight: 750;
  }
  ol,
  .kv {
    padding: 0;
    margin: 0;
  }
  .kv {
    list-style: none;
    display: grid;
    gap: 6px;
    font-size: 13.5px;
    color: var(--ink-2);
  }
  .kv li {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .small {
    font-size: 12.5px;
  }
  .hrs,
  .links {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
  .own {
    display: inline-flex;
    gap: 6px;
    align-items: center;
  }
  /* 23.11: «своё» не влезало — поле шире, без стрелок числа (часы вводят с клавиатуры). */
  .own input {
    width: 104px;
    appearance: textfield;
    -moz-appearance: textfield;
  }
  .own input::-webkit-inner-spin-button,
  .own input::-webkit-outer-spin-button {
    -webkit-appearance: none;
    margin: 0;
  }
  .pm {
    font-size: 13px;
    font-weight: 600;
  }
  .keep {
    display: flex;
    gap: 6px;
    align-items: center;
  }
  .card > .btn {
    justify-self: start;
  }
  .err {
    display: flex;
    gap: 6px;
    align-items: flex-start;
    color: #ffb3b3;
    font-size: 13px;
  }
  .danger {
    grid-column: 1 / -1;
    display: flex;
    justify-content: flex-end;
  }
  .link {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    font-size: 13px;
    color: var(--ink-3);
  }
  .link.bad:hover {
    color: var(--bad);
  }
  .dd {
    display: grid;
    gap: 12px;
    margin-top: 8px;
  }
  .dd p {
    margin: 0;
  }
  .sure {
    display: flex;
    align-items: center;
    gap: 10px;
    font-weight: 700;
  }
  .sure input {
    width: 18px;
    height: 18px;
    accent-color: var(--bad);
  }
  .da {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
  }
  :global(:root[data-gfx='low']) li.now .n {
    animation: none;
  }
  @media (max-width: 980px) {
    .ov {
      grid-template-columns: 1fr;
    }
  }
  @media (max-width: 720px) {
    .hero {
      flex-wrap: wrap;
    }
    .ha {
      justify-content: flex-start;
    }
  }
</style>
