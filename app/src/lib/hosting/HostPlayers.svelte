<script lang="ts">
  // L15. Игроки сервера 24/7: кто сейчас в игре (ответ сервера на `list`), операторы (ops.json) и баны (banned-players.json).
  // Действия — команды консоли через сайт: op/deop, kick, ban/pardon. Ник проверяется (NICK) — подставить команду нельзя.
  // Кто вообще может зайти — белый список из друзей VORDA, его ведёт вкладка «Друзья».
  import { untrack } from 'svelte';
  import Icon from '../icons/Icon.svelte';
  import SkinHead from '../auth/SkinHead.svelte';
  import { call, type HostJob, type HostServer } from '../bridge';
  import { toasts } from '../state/toasts.svelte';
  import { sfx } from '../sound/audio';
  import { NICK, namesOf, parseOnline, waitJob } from './logic';

  let { s, onwake, onfriends }: { s: HostServer; onwake: () => void; onfriends: () => void } = $props();
  const live = $derived(s.state === 'running');
  const awake = $derived((s.state === 'running' || s.state === 'starting') && s.agentOnline);

  let online = $state<string[] | null>(null);
  let ops = $state<string[] | null>(null);
  let bans = $state<string[] | null>(null);
  let busy = $state<string | null>(null);
  let nick = $state('');

  async function job(r: { ok: true; value: HostJob } | { ok: false; message: string }): Promise<HostJob | string> {
    if (!r.ok) return r.message;
    const done = await waitJob(() => call('hosting_job', { id: s.id, job: r.value.id }), { every: 500, timeout: 20_000 });
    if (!done) return 'Сервер не ответил — проверь, что он в сети.';
    return done.state === 'done' ? done : (done.error ?? 'Не получилось.');
  }
  const fail = (e: unknown) => ({ ok: false as const, message: String((e as Error)?.message ?? e) });

  async function readList(file: string): Promise<string[] | null> {
    const r = await job(await call('hosting_files', { id: s.id, op: 'read', path: file }).catch(fail));
    return typeof r === 'string' ? null : namesOf(r.result?.content);
  }
  /** Кто в игре: команда list → строка ответа в логе */
  async function who() {
    if (!live) return void (online = []);
    const r = await job(await call('hosting_command', { id: s.id, command: 'list' }).catch(fail));
    if (typeof r === 'string') return void (online = online ?? []);
    const page = await call('hosting_console', { id: s.id, after: 0 }).catch(() => null);
    online = parseOnline(page?.lines.map((l) => l.text) ?? [])?.names ?? [];
  }
  async function load() {
    busy = 'load';
    const [, o, b] = await Promise.all([who(), readList('ops.json'), readList('banned-players.json')]);
    ops = o;
    bans = b;
    busy = null;
  }
  $effect(() => {
    if (awake) untrack(() => void load());
  });

  async function run(command: string, done: string, okText: string) {
    busy = command;
    const r = await job(await call('hosting_command', { id: s.id, command }).catch(fail));
    busy = null;
    if (typeof r === 'string') return toasts.error('Команда не прошла', r);
    sfx('ready');
    toasts.ok(done, okText);
    void load();
  }
  const op = (n: string) => run(`op ${n}`, `${n} — оператор`, 'Теперь у него есть команды сервера.');
  const deop = (n: string) => run(`deop ${n}`, `${n} больше не оператор`, 'Команды сервера ему больше недоступны.');
  const kick = (n: string) => run(`kick ${n}`, `${n} выкинут с сервера`, 'Зайти снова он сможет, если он в списке друзей.');
  const ban = (n: string) => run(`ban ${n}`, `${n} забанен`, 'Он не зайдёт, пока ты его не разбанишь.');
  const pardon = (n: string) => run(`pardon ${n}`, `${n} разбанен`, 'Он снова может зайти.');

  const valid = $derived(NICK.test(nick.trim()));
  function byNick(e: Event, what: 'op' | 'ban') {
    e.preventDefault();
    const n = nick.trim();
    if (!NICK.test(n)) return;
    nick = '';
    void (what === 'op' ? op(n) : ban(n));
  }
</script>

<div class="hpl">
  {#if !awake}
    <div class="panel note">
      <Icon name="sleep" size={20} />
      <div>
        <b>Игроками управляем, пока сервер включён</b>
        <p class="muted">Списки лежат на сервере. {s.state === 'sleeping' ? 'Разбуди его — это пара минут.' : 'Подожди, пока сервер запустится.'}</p>
      </div>
      {#if s.state === 'sleeping'}<button class="btn sm primary fx" onclick={onwake}><Icon name="play" size={16} />Разбудить</button>{/if}
    </div>
  {:else}
    <section class="panel card now">
      <header>
        <h2 class="lbl">Сейчас в игре · {online?.length ?? s.players} из {s.plan.players}</h2>
        <button class="ibtn fx" title="Обновить" aria-label="Обновить" disabled={!!busy} onclick={load}><Icon name="refresh" size={16} /></button>
      </header>
      <span class="meter" aria-hidden="true"><i style:transform="scaleX({Math.min(1, (online?.length ?? s.players) / Math.max(1, s.plan.players))})"></i></span>
      {#if online === null}
        <p class="muted small">Спрашиваем сервер…</p>
      {:else if !online.length}
        <p class="muted small">{live ? 'Никого. Позови друзей — адрес во вкладке «Друзья».' : 'Сервер ещё запускается.'}</p>
      {:else}
        <ul>
          {#each online as n (n)}
            <li>
              <SkinHead name={n} size={30} />
              <span class="nm">{n}{#if ops?.includes(n)}<span class="badge">оператор</span>{/if}</span>
              <span class="row">
                {#if ops?.includes(n)}
                  <button class="btn sm ghost fx" disabled={!!busy} onclick={() => deop(n)}>Снять оператора</button>
                {:else}
                  <button class="btn sm ghost fx" disabled={!!busy} onclick={() => op(n)}><Icon name="crown" size={14} />Оператор</button>
                {/if}
                <button class="btn sm ghost fx" disabled={!!busy} onclick={() => kick(n)}>Выкинуть</button>
                <button class="btn sm ghost fx bad" disabled={!!busy} onclick={() => ban(n)}>Бан</button>
              </span>
            </li>
          {/each}
        </ul>
      {/if}
    </section>

    <section class="panel card">
      <h2 class="lbl">Операторы</h2>
      <p class="muted small">Операторам доступны команды сервера: погода, время, режим игры.</p>
      {#if ops === null}
        <p class="muted small">Загружаем…</p>
      {:else if !ops.length}
        <p class="muted small">Пока никого.</p>
      {:else}
        <div class="chips">
          {#each ops as n (n)}
            <span class="pchip"><SkinHead name={n} size={20} />{n}<button class="x" aria-label="Снять оператора {n}" title="Снять оператора" disabled={!!busy} onclick={() => deop(n)}><Icon name="x" size={13} /></button></span>
          {/each}
        </div>
      {/if}
      <h2 class="lbl sp">Забанены</h2>
      {#if bans === null}
        <p class="muted small">Загружаем…</p>
      {:else if !bans.length}
        <p class="muted small">Банов нет.</p>
      {:else}
        <div class="chips">
          {#each bans as n (n)}
            <span class="pchip ban"><SkinHead name={n} size={20} />{n}<button class="x" aria-label="Разбанить {n}" title="Разбанить" disabled={!!busy} onclick={() => pardon(n)}><Icon name="undo" size={13} /></button></span>
          {/each}
        </div>
      {/if}
      <form class="add" onsubmit={(e) => byNick(e, 'op')}>
        <input class="input" bind:value={nick} maxlength="16" placeholder="Ник в Minecraft" aria-label="Ник игрока" />
        <button class="btn sm fx" disabled={!valid || !!busy || !live}>Оператор</button>
        <button type="button" class="btn sm ghost fx bad" disabled={!valid || !!busy || !live} onclick={(e) => byNick(e, 'ban')}>Бан</button>
      </form>
      {#if nick.trim() && !valid}<p class="err small">Ник — латиница, цифры и «_», от 3 до 16 знаков.</p>{/if}
    </section>

    <p class="muted small foot">
      Кто может зайти, решает {s.access === 'everyone' ? 'адрес: сервер открыт всем' : 'список друзей VORDA'} —
      <button class="link" onclick={onfriends}>вкладка «Друзья»</button>.
    </p>
  {/if}
</div>

<style>
  .hpl {
    display: grid;
    grid-template-columns: minmax(0, 1.4fr) minmax(0, 1fr);
    gap: 14px;
    align-items: start;
  }
  .note {
    grid-column: 1 / -1;
    display: flex;
    align-items: center;
    gap: 14px;
    padding: 16px;
  }
  .note > div {
    flex: 1;
  }
  .card {
    display: grid;
    gap: 10px;
    padding: 16px;
  }
  .card header {
    display: flex;
    align-items: center;
    justify-content: space-between;
  }
  .lbl.sp {
    margin-top: 6px;
  }
  .small {
    font-size: 12.5px;
  }
  .meter {
    position: relative;
    height: 6px;
    border-radius: 99px;
    overflow: hidden;
    background: var(--fill);
  }
  .meter i {
    position: absolute;
    inset: 0;
    transform-origin: left;
    background: var(--ok);
    border-radius: inherit;
    transition: transform var(--t-el) var(--ease);
  }
  ul {
    display: grid;
    gap: 4px;
    margin: 0;
    padding: 0;
    list-style: none;
  }
  li {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 10px;
    padding: 6px;
    border-radius: 10px;
    animation: pop var(--t-el) var(--ease) both;
  }
  li:hover {
    background: var(--fill);
  }
  .nm {
    flex: 1;
    display: flex;
    align-items: center;
    gap: 8px;
    min-width: 0;
    font-weight: 700;
  }
  .badge {
    padding: 1px 7px;
    border-radius: 99px;
    background: var(--warn-soft);
    color: var(--warn);
    font-size: 11px;
    font-weight: 800;
  }
  .row {
    display: flex;
    flex-wrap: wrap;
    justify-content: flex-end;
    gap: 4px;
  }
  @media (max-width: 980px) {
    .hpl {
      grid-template-columns: 1fr;
    }
  }
  .bad {
    color: var(--bad);
  }
  .chips {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
  .pchip {
    display: inline-flex;
    align-items: center;
    gap: 7px;
    padding: 4px 4px 4px 5px;
    border-radius: 10px;
    background: var(--fill);
    font-size: 13px;
    font-weight: 700;
  }
  .pchip.ban {
    background: var(--bad-soft);
  }
  .pchip .x {
    display: grid;
    place-items: center;
    width: 22px;
    height: 22px;
    border-radius: 7px;
    color: var(--ink-3);
  }
  .pchip .x:hover {
    background: var(--fill-2);
    color: var(--ink);
  }
  .add {
    display: flex;
    gap: 6px;
    margin-top: 4px;
  }
  .add .input {
    flex: 1;
    height: 36px;
    min-width: 0;
  }
  .err {
    color: var(--bad);
  }
  .foot {
    grid-column: 1 / -1;
  }
  .link {
    color: var(--ac);
    text-decoration: underline;
  }
</style>
