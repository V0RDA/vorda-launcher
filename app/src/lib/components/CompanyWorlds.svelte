<script lang="ts">
  // «Мир компании» (04.12, ядро link/world, журнал docs/handoff/shared-world.md): карточки общих миров на странице
  // «Миры», «Продолжить», «Сделать миром компании» и «Кому передать хост?» для хоста, который выходит из лаунчера.
  // Отдельной страницы нет (решение владельца 03.12): только карточка здесь, диалог в игре показывает мод VORDA Link.
  import Icon from '$lib/icons/Icon.svelte';
  import Sheet from '$lib/components/Sheet.svelte';
  import { call, worldLine, type CompanyList, type CompanyState, type CompanyWorld } from '$lib/bridge';
  import { app } from '$lib/state/app.svelte';
  import { toasts } from '$lib/state/toasts.svelte';

  let list = $state<CompanyList | null>(null);
  let live = $state<CompanyState | null>(null);
  let busy = $state<string | null>(null);
  let leaving = $state(false);
  let pick = $state<string | null>(null);

  const ui = $derived(live?.ui ?? null);
  const hosting = $derived(ui?.mode === 'host');
  const changing = $derived(ui && (ui.mode === 'changing' || ui.mode === 'taking') ? ui.changing : null);
  const playing = $derived(app.game.state === 'running');

  async function refresh() {
    list = await call('company_list').catch(() => list ?? { worlds: [], local: [], online: false });
  }
  async function poll() {
    live = await call('company_state').catch(() => live);
  }

  $effect(() => {
    void refresh();
    void poll();
    // Пока страница открыта: состояние — раз в 2 с (из памяти ядра), список с ретранслятора — раз в 30 с.
    const fast = setInterval(poll, 2000);
    const slow = setInterval(refresh, 30_000);
    return () => {
      clearInterval(fast);
      clearInterval(slow);
    };
  });

  async function cont(w: CompanyWorld) {
    busy = w.id;
    try {
      const r = await call('company_continue', { id: w.id });
      if (r.action === 'launch') await app.launch(r.slug, r.world, false, false);
      else if (r.action === 'join') {
        await call('company_join', { slug: r.slug, server: r.server, running: app.game.state === 'running' && app.game.slug === r.slug });
        toasts.ok(`Заходим к ${r.nick}`, 'Мир уже хостит друг — ты заходишь гостем.');
      } else if (r.action === 'opened') toasts.ok('Мир открывается', 'Ты хост: друзья подключатся сами.');
      else toasts.ok(`Мир забирает ${r.nick}`, 'Через несколько секунд он станет хостом — нажми «Продолжить» ещё раз, чтобы войти.');
    } catch (e) {
      toasts.error('Не получилось продолжить', (e as Error).message);
    } finally {
      busy = null;
      void refresh();
    }
  }

  async function makeCompany() {
    busy = 'create';
    try {
      const r = await call('company_create');
      toasts.ok(`«${r.name}» — мир компании`, 'Теперь он не остановится, когда ты выйдешь: хост перейдёт к другу.');
      void refresh();
    } catch (e) {
      toasts.error('Не получилось', (e as Error).message);
    } finally {
      busy = null;
    }
  }

  function openLeave() {
    pick = ui?.best ?? ui?.members[0]?.nick ?? null;
    leaving = true;
  }

  async function leave(to: string | null) {
    leaving = false;
    try {
      await call('company_leave', { to });
      toasts.ok('Выходим из мира', to ? `Хост перейдёт к ${to}.` : 'Хост перейдёт к игроку с лучшим ПК и интернетом.');
    } catch (e) {
      toasts.error('Не получилось выйти', (e as Error).message);
    }
  }
</script>

{#if list?.worlds.length || hosting || changing || ui?.note || (playing && ui?.mode !== 'member')}
  <h2 class="lbl">Миры компании</h2>
{/if}

{#if changing}
  <div class="note panel ok">
    <Icon name="swap" size={20} />
    <span>{ui?.mode === 'taking' ? 'Мир переходит к тебе — открываем его, друзья подключатся сами.' : `Хост меняется → ${changing}. Подключим тебя сами.`}</span>
  </div>
{/if}

{#if hosting && ui}
  <div class="host panel">
    <div class="ht">
      <span class="lbl ac">Ты хост мира компании</span>
      <b>{ui.name}</b>
      <span class="muted">
        {ui.members.length ? `В мире: ${ui.members.map((m) => m.nick).join(', ')}` : 'Друзей пока нет'}
        {#if ui.syncedAt}· копия обновлена {new Date(ui.syncedAt).toLocaleTimeString('ru', { hour: '2-digit', minute: '2-digit', second: '2-digit' })}{/if}
      </span>
    </div>
    <button class="btn glass fx" onclick={openLeave}><Icon name="logout" size={16} />Выйти и передать хост</button>
  </div>
{/if}

{#if ui?.note && !changing}
  <div class="note panel"><Icon name="info" size={18} /><span>{ui.note}</span></div>
{/if}

{#if list?.worlds.length}
  <div class="grid">
    {#each list.worlds as w (w.id)}
      <div class="cw panel">
        <div class="ct">
          <b>{w.name}</b>
          <span class="muted">{w.mc ? `Minecraft ${w.mc} · ` : ''}{worldLine(w)}</span>
          <span class="who">{w.members.join(' · ')}</span>
        </div>
        <button class="btn primary fx" disabled={busy !== null || (hosting && ui?.world === w.id)} onclick={() => cont(w)}>
          {#if busy === w.id}<span class="spin"></span>Забираем мир…{:else}<Icon name="play" size={16} />{w.host ? 'Зайти' : 'Продолжить'}{/if}
        </button>
      </div>
    {/each}
  </div>
{/if}

{#if playing && !hosting && !changing && ui?.mode !== 'member'}
  <div class="oc panel">
    <span class="ic"><Icon name="cloud" size={22} /></span>
    <div class="ot">
      <b>Мир компании</b>
      <span>Мир, открытый друзьям, может жить без тебя: выйдешь — хост перейдёт к другу с лучшим ПК, все вышли — мир ждёт у VORDA 48 часов.</span>
    </div>
    <button class="btn fx" disabled={busy !== null} onclick={makeCompany}><Icon name="friends" size={16} />Сделать миром компании</button>
  </div>
{/if}

{#if leaving && ui}
  <Sheet title="Кому передать хост?" onclose={() => (leaving = false)} width={420}>
    <div class="leave">
      <p class="muted">Мир продолжит жить у выбранного игрока. Лучший по ПК и интернету уже отмечен.</p>
      {#each ui.members as m (m.nick)}
        <label class="pick" class:on={pick === m.nick}>
          <input type="radio" name="host-to" value={m.nick} bind:group={pick} />
          <span>{m.nick}</span>
          {#if m.best}<span class="tag ok">лучший</span>{/if}
          {#if !m.inWorld}<span class="muted">не в мире</span>{/if}
        </label>
      {/each}
      <div class="row">
        <button class="btn primary fx" disabled={!pick} onclick={() => leave(pick)}>Передать {pick ?? ''}</button>
        <button class="btn ghost fx" onclick={() => leave(null)}>Выйти — хост лучшему</button>
      </div>
    </div>
  </Sheet>
{/if}

<style>
  .grid {
    display: grid;
    gap: 10px;
  }
  .cw,
  .host,
  .oc,
  .note {
    display: flex;
    align-items: center;
    gap: 14px;
    padding: 14px 16px;
  }
  .ct,
  .ht,
  .ot {
    flex: 1;
    display: grid;
    gap: 3px;
    min-width: 0;
  }
  .muted,
  .ot span {
    font-size: 12.5px;
    color: var(--ink-3);
  }
  .who {
    font-size: 12px;
    color: var(--ink-3);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .ac {
    color: var(--ac);
  }
  .note {
    font-size: 13px;
    color: var(--ink-2);
  }
  .note.ok {
    color: var(--ok);
  }
  .ic {
    display: grid;
    place-items: center;
    width: 44px;
    height: 44px;
    border-radius: var(--r1);
    background: var(--ac-soft);
    color: var(--ac);
    flex: none;
  }
  .leave {
    display: grid;
    gap: 10px;
  }
  .pick {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 10px 12px;
    border-radius: var(--r1);
    background: var(--fill);
    cursor: pointer;
    transition: background 0.2s ease;
  }
  .pick.on {
    background: var(--ac-soft);
  }
  .row {
    display: flex;
    gap: 8px;
    flex-wrap: wrap;
    margin-top: 6px;
  }
  .spin {
    width: 14px;
    height: 14px;
    border-radius: 50%;
    border: 2px solid currentColor;
    border-right-color: transparent;
    animation: spin 0.9s linear infinite;
  }
  @keyframes spin {
    to {
      transform: rotate(360deg);
    }
  }
  @media (prefers-reduced-motion: reduce) {
    .spin {
      animation-duration: 2.4s;
    }
    .pick {
      transition: none;
    }
  }
</style>
