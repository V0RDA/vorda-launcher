<script lang="ts">
  // Стенд: слева лаунчер автора сборки, справа — лаунчер друга. Приглашение, вход, правки в обе стороны,
  // курсоры, журнал с отменой, конфликт — всё на настоящих сессиях; ядро — мок (те же правила, что в Rust).
  import type { FriendRef } from '$lib/bridge';
  import { mockApi } from '../api';
  import { duoSaved, emitChanged } from '../hook';
  import { localPair, type Link } from '../link';
  import { MockCore } from '../mockcore';
  import type { Me } from '../session.svelte';
  import { demoDocs, duo, scriptFriend } from '../store.svelte';
  import DuoInviteCard from '../DuoInviteCard.svelte';
  import type { Step } from '../guest';
  import LabPane from './LabPane.svelte';
  import Toasts from '$lib/components/Toast.svelte';

  const HOST = 'mill';
  const GUEST = 'mill-copy';
  const pack = { name: 'Мельница', minecraft: '1.20.1', loader: 'fabric' };
  const hostMe: Me = { nick: 'Sanya_Kub', avatar: 'traveler' };

  const hostCore = new MockCore(demoDocs());
  const guestCore = new MockCore({});
  duo.api = mockApi(hostCore);

  let pending = $state<{ friend: FriendRef; resolve: (l: Link | null) => void } | null>(null);
  let guestMe = $state<Me | null>(null);
  let step = $state<Step | null>(null);

  duo.connect = (_host, friend) =>
    new Promise((resolve) => {
      guestMe = { nick: friend.nick, avatar: friend.avatar, avatarUrl: friend.avatarUrl };
      pending = { friend, resolve };
    });

  async function accept() {
    if (!pending || !guestMe) return;
    step = { phase: 'copy', text: 'Сверяем твою копию сборки с версией друга', progress: 0.4 };
    await new Promise((r) => setTimeout(r, 700));
    step = { phase: 'connect', text: `Соединяемся с ${hostMe.nick}`, progress: null };
    const [h, g] = localPair(40);
    duo.join(GUEST, guestMe, pack, g, mockApi(guestCore));
    pending.resolve(h);
    pending = null;
    step = null;
  }

  function decline() {
    pending?.resolve(null);
    pending = null;
  }

  function friendActs() {
    const s = duo.sessions[GUEST];
    if (s) void scriptFriend(s, guestCore);
  }

  function clash() {
    hostCore.edit('quests', 'chapters[C1].quests[Q1].rewards[R1].count', 4);
    guestCore.edit('quests', 'chapters[C1].quests[Q1].rewards[R1].count', 10);
    emitChanged(HOST, 'quests');
    emitChanged(GUEST, 'quests');
    duoSaved(HOST, 'quests');
    duoSaved(GUEST, 'quests');
  }
</script>

<main>
  <div class="top">
    <h1>Студия вдвоём · стенд</h1>
    <span class="muted">Два лаунчера в одном окне. Канал — как по сети: JSON и та же проверка входящих.</span>
    <span class="sp"></span>
    <button class="btn sm" disabled={!duo.sessions[GUEST]} onclick={friendActs}>Друг правит сам</button>
    <button class="btn sm" disabled={!duo.sessions[GUEST]} onclick={clash}>Оба меняют одну награду</button>
  </div>
  <div class="two">
    <LabPane slug={HOST} core={hostCore} me={hostMe} {pack} title="Лаунчер автора · {hostMe.nick}" host />
    {#if guestMe}
      <LabPane slug={GUEST} core={guestCore} me={guestMe} {pack} title="Лаунчер друга · {guestMe.nick}">
        {#snippet empty()}
          {#if pending}
            <DuoInviteCard from={{ id: 'host', nick: hostMe.nick, avatar: hostMe.avatar }} packName={pack.name} {step} onaccept={accept} ondecline={decline} />
          {:else}
            <p class="muted">Входим в Студию…</p>
          {/if}
        {/snippet}
      </LabPane>
    {:else}
      <div class="wait">
        <b>Лаунчер друга</b>
        <p class="muted">Нажми слева «Позвать в Студию» и выбери друга — приглашение появится здесь.</p>
      </div>
    {/if}
  </div>
</main>
<Toasts />

<style>
  :global(html, body) {
    margin: 0;
    background: #050609;
    color: var(--ink);
    font: 14px var(--f-text);
  }
  main {
    padding: 18px;
    display: grid;
    gap: 14px;
  }
  .top {
    display: flex;
    gap: 12px;
    align-items: center;
    flex-wrap: wrap;
  }
  h1 {
    font: 600 16px var(--f-disp);
    margin: 0;
  }
  .sp {
    flex: 1;
  }
  .two {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 14px;
    align-items: start;
  }
  .wait {
    border: 1px dashed var(--line-2);
    border-radius: var(--r3);
    padding: 24px;
    display: grid;
    gap: 6px;
    align-content: start;
  }
</style>
