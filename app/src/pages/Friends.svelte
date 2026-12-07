<script lang="ts">
  // Друзья v2 (04.12, концепт docs/concepts-04-12/launcher-v2.html «А · Список» + сетка голов «Б»; выбор владельца:
  // слева большая часть — друзья, справа — лента друзей). Вкладки: «Друзья» (по умолчанию), «Чаты», «Поиск пати».
  // Слева — поиск, группы, «Входящие» (приглашения, просьбы позвать, заявки), виртуальный список, пати снизу.
  // Справа — лента: клипы, вещи, рекорды, открытые миры, с реакциями (site/lib/friends-feed.mjs).
  // Правило владельца: «Зайти» — только в открытые миры (Наши миры / серверы VORDA). К другу в мир — только по
  // приглашению: «Попросить приглашение» (запрос другу) и «Позвать» (своё приглашение). Прямого входа здесь нет.
  import { untrack } from 'svelte';
  import Icon from '$lib/icons/Icon.svelte';
  import { coverSrcset } from '$lib/logic/covers';
  import Tabs from '$lib/components/Tabs.svelte';
  import Avatar from '$lib/components/Avatar.svelte';
  import Empty from '$lib/components/Empty.svelte';
  import Sheet from '$lib/components/Sheet.svelte';
  import PartyWizard from '$lib/components/PartyWizard.svelte';
  import PartyLobby from '$lib/components/PartyLobby.svelte';
  import LobbyRoom from '$lib/components/LobbyRoom.svelte';
  import { party } from '$lib/state/party.svelte';
  import { gift } from '$lib/state/gifts.svelte'; // подарок другу (монетизация 27.11)
  import { router, go } from '$lib/state/router.svelte';
  import { app } from '$lib/state/app.svelte';
  import { toasts } from '$lib/state/toasts.svelte';
  import { call, type Friend, type FriendCardInfo, type FriendHit, type FriendRef, type FriendRequest, type Lobby } from '$lib/bridge';
  import type { FriendsTab } from '$lib/logic/routes';
  import { plural } from '$lib/logic/text';
  import { sfx } from '$lib/sound/audio';
  import { packCovers } from '$lib/state/packCovers.svelte';
  import { builder } from '$lib/builder/builderState.svelte';
  import GenCover from '$lib/components/GenCover.svelte';
  // «Смотреть друга» — только со внутренним флагом (lib/watch/flag.ts): без него модуля нет в бандле
  import { loadWatch } from '$lib/watch/flag';
  // Голосовой (lib/voice, docs/features/voice.md) — за внутренним флагом, без него модуля нет в бандле
  import { loadVoice } from '$lib/voice/flag';
  import type * as VoiceMod from '$lib/voice/voice.svelte';
  import type * as WatchMod from '$lib/watch/watch.svelte';
  import InviteLinkSheet from '$lib/invite/InviteLinkSheet.svelte';
  import ChatSheet from '$lib/components/ChatSheet.svelte';
  import ChatPane from '$lib/components/ChatPane.svelte';
  import { chat } from '$lib/state/chat.svelte';
  import FriendsList from '$lib/friends/FriendsList.svelte';
  import FriendProfile from '$lib/friends/FriendProfile.svelte';
  import { FEW_FRIENDS } from '$lib/friends/list';
  import Inbox from '$lib/friends/Inbox.svelte';
  import PartyBar from '$lib/friends/PartyBar.svelte';
  import FeedColumn from '$lib/friends/FeedColumn.svelte';
  import FriendMenu, { type MenuAct } from '$lib/friends/FriendMenu.svelte';
  import GroupSheet from '$lib/friends/GroupSheet.svelte';
  import { friendsHub } from '$lib/friends/hub.svelte';
  import { publishMySkin } from '$lib/friends/mySkin';

  type View = 'friends' | 'chats' | 'party';
  // «Заявки» теперь во «Входящих» над списком — старая ссылка на вкладку открывает список
  const viewOf = (t: FriendsTab | undefined): View => (t === 'chats' || t === 'party' ? t : 'friends');
  let tab = $state<View>(router.route.name === 'friends' ? viewOf(router.route.tab) : 'friends');
  let friends = $state<Friend[] | null>(null);
  let reqs = $state<FriendRequest[] | null>(null);
  let lobbies = $state<Lobby[] | null>(null);
  friendsHub.load();
  // свой скин мог поменяться в Мастерской — друзья увидят новую голову (отправка только при изменении)
  void publishMySkin(app.account?.id);
  // 06.12: карточки — уровень Тропы, надетое, значки, любимая сборка (одним запросом, обновляются раз в 2 минуты)
  let cards = $state.raw<ReadonlyMap<string, FriendCardInfo>>(new Map());
  const loadCards = () => void call('friends_cards').then((l) => (cards = new Map(l.map((c) => [c.id, c])))).catch(() => {});
  loadCards();
  $effect(() => {
    const t = setInterval(() => !document.hidden && loadCards(), 120_000);
    return () => clearInterval(t);
  });
  // профиль друга (или свой) вместо сетки; null — сетка
  let profileId = $state<string | null>(null);
  const openProfile = (f: { id: string }) => ((profileId = f.id), sfx('open'));
  void call('friends_list').then((f) => (friends = f));
  void call('friend_requests').then((r) => (reqs = r));
  void party.load();
  let wizard = $state(false);
  let linkOpen = $state(false);
  let W = $state.raw<typeof WatchMod | null>(null);
  void loadWatch?.().then((m) => (W = m));
  let V = $state.raw<typeof VoiceMod | null>(null);
  void loadVoice?.().then((m) => (V = m));
  let morePeople = $state(false);
  // 06.12 (пати, «не могу зайти»): пропустивший приглашение («Не придёт») и не смогший зайти — не «уже в пати»: их можно
  // позвать ещё раз, ядро шлёт приглашение сразу (party.rs invite)
  const inParty = $derived(new Set(party.current?.members.filter((m) => m.state !== 'declined' && m.state !== 'stuck').map((m) => m.id) ?? []));
  // ссылка на вкладку снаружи (уведомление, тост «Позвать») — переключаем, пока страница открыта
  $effect(() => {
    const r = router.route;
    if (r.name === 'friends' && r.tab) untrack(() => (tab = viewOf(r.tab)));
  });
  $effect(() => {
    // «Найти компанию» под карточками, когда друзей мало, — те же пати, что во вкладке «Поиск пати»
    const few = tab === 'friends' && friends !== null && friends.length <= FEW_FRIENDS;
    if ((tab === 'party' || few) && lobbies === null) void call('party_lobbies').then((l) => (lobbies = l)).catch(() => (lobbies = []));
  });
  // 01.12 (владелец: «перехожу из чата в Поиск пати — справа вылезает чат с последним игроком»): переписка вкладки «Чаты»
  // живёт только там — на других вкладках её шторка не всплывает сама
  let prevTab = untrack(() => tab);
  $effect(() => {
    if (prevTab === 'chats' && tab !== 'chats') chat.close();
    prevTab = tab;
  });

  const order = { playing: 0, online: 1, away: 2, offline: 3 };
  const sorted = $derived((friends ?? []).slice().sort((a, b) => order[a.presence] - order[b.presence]));
  const onlineCount = $derived(sorted.filter((f) => f.presence !== 'offline').length);
  const incoming = $derived((reqs ?? []).filter((r) => r.incoming).length);

  /* ---------- Добавить друга ---------- */
  let addOpen = $state(false);
  let addNick = $state('');
  const reload = () => {
    void call('friend_requests').then((r) => (reqs = r));
    void call('friends_list').then((f) => (friends = f));
  };
  async function add(e?: Event, nick = addNick) {
    e?.preventDefault();
    hits = [];
    const r = await call('friend_add', { nick: nick.trim() });
    if (r.ok) {
      // Встречная заявка: он уже звал — сайт сразу сделал друзьями
      if (r.accepted) toasts.ok(`${nick.trim()} теперь в друзьях`, 'Он уже отправлял тебе заявку — вы друзья.');
      else toasts.ok(`Заявка отправлена ${nick.trim()}`, 'Когда примет — появится в списке.');
      addNick = '';
      addOpen = false;
      reload();
    } else toasts.error('Не получилось', r.message || (r.code === 'offline' ? 'Нет связи с сайтом VORDA — попробуй через минуту.' : 'Проверь ник: 3–16 символов, латиница.'));
  }
  // Свой ник для друзей (29.11): друг добавляет по нику VORDA — его видно здесь, с кнопкой «Скопировать».
  const myNick = $derived(app.account?.nick ?? '');
  async function copyNick() {
    try {
      await navigator.clipboard.writeText(myNick);
      toasts.ok('Ник скопирован', 'Отправь его другу — он добавит тебя в «Друзья».');
    } catch {
      /* буфер недоступен */
    }
  }
  // Заявки и список обновляются, пока страница открыта: принятая другом заявка видна без перезахода.
  $effect(() => {
    const t = setInterval(() => {
      if (document.hidden) return;
      void call('friend_requests').then((r) => (reqs = r));
      void call('friends_list').then((f) => (friends = f));
    }, 30_000);
    return () => clearInterval(t);
  });
  async function answer(r: FriendRequest, accept: boolean) {
    const res = await call('friend_request_answer', { id: r.id, accept });
    if (!res.ok) {
      toasts.error('Не получилось', res.message);
      reload();
      return;
    }
    reqs = (reqs ?? []).filter((x) => x.id !== r.id);
    sfx(accept ? 'ready' : 'back');
    if (accept) {
      toasts.ok(`${r.nick} теперь в друзьях`);
      void call('friends_list').then((f) => (friends = f));
    }
  }
  // Подсказки ника (29.11): начало логина VORDA или точный ник Minecraft — сайт ищет сам, раз в 300 мс после ввода.
  let hits = $state<FriendHit[]>([]);
  let hitTimer = 0;
  function suggest() {
    clearTimeout(hitTimer);
    const q = addNick.trim().replace(/^@/, '');
    if (q.length < 2) return void (hits = []);
    hitTimer = window.setTimeout(async () => {
      const found = await call('friend_search', { q });
      if (addNick.trim().replace(/^@/, '') === q) hits = found.filter((h) => h.friendship !== 'accepted');
    }, 300);
  }
  const hitNote = (h: FriendHit) => (h.friendship === 'pending' ? (h.requestedByMe ? 'заявка уже отправлена' : 'ждёт твоего ответа') : h.byMinecraft ? 'ник Minecraft' : '');
  function findPlayer(q: string) {
    addNick = q.replace(/^@/, '').slice(0, 17);
    addOpen = true;
    suggest();
  }
  let addBox = $state<HTMLDivElement | null>(null);
  let addInput = $state<HTMLInputElement | null>(null);
  // окно «Добавить»: фокус в поле, щелчок мимо и Esc закрывают его (Esc — не «назад» всего лаунчера, shell/keys.ts)
  $effect(() => {
    if (!addOpen) return;
    addInput?.focus();
    const down = (e: PointerEvent) => addBox && !addBox.contains(e.target as Node) && (addOpen = false);
    const esc = (e: KeyboardEvent) => {
      if (e.key !== 'Escape') return;
      e.stopPropagation();
      e.preventDefault();
      addOpen = false;
    };
    const t = setTimeout(() => window.addEventListener('pointerdown', down), 0);
    window.addEventListener('keydown', esc, true);
    return () => (clearTimeout(t), window.removeEventListener('pointerdown', down), window.removeEventListener('keydown', esc, true));
  });

  /* ---------- Позвать (своё приглашение) ---------- */
  let inviteFor = $state<FriendRef | null>(null);
  // 30.11 (обращение №5): раньше без запущенной игры отказ ядра терялся — окно просто ничего не делало. Теперь: игра этой
  // сборки идёт — зовём сразу; не идёт — пати с этим другом и запуск: мир откроется сам, приглашение уйдёт само.
  let inviting = $state(false);
  function callFriend(f: FriendRef) {
    // есть пати — зовём в неё; нет — окно выбора сборки
    if (party.current) {
      if (inParty.has(f.id)) return;
      void party
        .invite([f.id])
        .then(() => toasts.ok(`${f.nick} позван в пати`, party.current?.state === 'gathering' ? 'Приглашение уйдёт, когда нажмёшь «Запустить всем».' : 'Приглашение уже в пути — у друга 30 секунд, чтобы принять.'))
        .catch((e: Error) => toasts.error(`Не получилось позвать ${f.nick}`, e?.message || 'Попробуй ещё раз.'));
      return;
    }
    inviteFor = f;
    sfx('open');
  }
  async function invite(slug: string) {
    const f = inviteFor;
    if (!f || inviting) return;
    inviting = true;
    try {
      const running = await call('game_state').then((g) => (g as { running?: { slug?: string } | null })?.running?.slug ?? null).catch(() => null);
      if (running === slug) {
        await call('friend_invite', { friendId: f.id, slug });
        toasts.ok(`Позвали ${f.nick}`, 'Друг нажмёт «Принять» — лаунчер сам поставит сборку и зайдёт к тебе.');
      } else {
        const name = app.library.find((i) => i.slug === slug)?.name ?? slug;
        if (party.current) await party.leave();
        await party.create({ kind: 'pack', slug, name }, [f.id]);
        await party.start();
        toasts.ok(`Запускаем «${name}»`, `Зайди в любой мир — VORDA откроет его и сама позовёт ${f.nick}.`);
      }
      friendsHub.answered(f.id);
      inviteFor = null;
    } catch (e) {
      toasts.error(`Не получилось позвать ${f.nick}`, (e as Error).message);
    } finally {
      inviting = false;
    }
  }
  const askInvite = (f: FriendRef) => void friendsHub.askInvite(f);
  // «Играть со мной»: игра уже идёт — приглашение сразу в неё; нет — окно выбора сборки (мир откроется сам)
  function playWith(f: FriendRef) {
    const g = app.game;
    inviteFor = f;
    if (g.state === 'running') void invite(g.slug);
    else sfx('open');
  }
  // «В пати»: есть пати — зовём в неё, нет — как «Играть со мной» (пати создастся с этим другом)
  const partyWith = (f: FriendRef) => (party.current ? callFriend(f) : playWith(f));

  /* ---------- Жалоба, удаление, блокировка ---------- */
  let reportFor = $state<Friend | null>(null);
  let reason = $state('');
  async function report(e: Event) {
    e.preventDefault();
    if (!reportFor) return;
    await call('friend_report', { friendId: reportFor.id, reason });
    toasts.ok('Жалоба отправлена', 'Модераторы ответят в уведомлениях. Спасибо, что сообщил.');
    reportFor = null;
    reason = '';
  }
  // Сверка с 1.x (29.11): «Удалить из друзей» и «Заблокировать» — в том же окне, что и жалоба; второе нажатие подтверждает
  let sure = $state<'remove' | 'block' | null>(null);
  async function drop(kind: 'remove' | 'block') {
    const f = reportFor;
    if (!f) return;
    if (sure !== kind) return void (sure = kind);
    try {
      await call(kind === 'remove' ? 'friend_remove' : 'friend_block', { friendId: f.id });
      friends = (friends ?? []).filter((x) => x.id !== f.id);
      toasts.ok(kind === 'remove' ? `${f.nick} больше не в друзьях` : `${f.nick} заблокирован`, kind === 'remove' ? 'Заявку можно отправить снова в любой момент.' : 'Он не сможет писать, звать и звонить тебе.');
      reportFor = null;
    } catch (e) {
      toasts.error('Не получилось', String(e));
    } finally {
      sure = null;
    }
  }
  // Чат с другом — личная переписка сайта (state/chat.svelte.ts); непрочитанные — числом на кнопке чата
  const openChat = (f: Friend) => void chat.open(f);
  // ушёл со страницы — переписку больше не опрашиваем
  $effect(() => {
    const stop = chat.watchUnread();
    return () => (stop(), chat.close());
  });
  function callF(f: Friend) {
    // Без голосового в этой сборке — честно, а не «Звоним…» в пустоту.
    if (!V) return toasts.show({ title: 'Голосовой скоро', text: 'Звонки друзьям появятся в обновлении лаунчера.', icon: 'phone' });
    void V.voice.call([f.id]);
  }

  /* ---------- Меню друга и группы ---------- */
  let menu = $state<{ f: Friend; el: HTMLElement } | null>(null);
  const openMenu = (f: Friend, el: HTMLElement) => (menu = menu?.f.id === f.id ? null : { f, el });
  function act(a: MenuAct) {
    const f = menu?.f;
    menu = null;
    if (!f) return;
    if (a === 'chat') openChat(f);
    else if (a === 'invite') callFriend(f);
    else if (a === 'ask') askInvite(f);
    else if (a === 'watch') W?.openWatch(f);
    else if (a === 'call') callF(f);
    else if (a === 'gift') gift.open({ friendId: f.id });
    else ((reportFor = f), sfx('open'));
  }
  let groupEdit = $state<{ id: string | null } | null>(null);

  /* ---------- Поиск пати ---------- */
  // Комната пати (владелец 29.11): после «Вступить» сразу открывается — участники, сборка, чат, голос.
  let lobbyId = $state<string | null>(null);
  void call('party_lobby_mine').then((id) => (lobbyId = id)).catch(() => {});
  // 01.12: своё пати само стало лобби «Поиска пати» — его комната (чат с вступившими) идёт от party.lobbyId
  $effect(() => {
    if (party.lobbyId && lobbyId === party.lobbyId) lobbyId = null;
  });
  const roomId = $derived(party.current && party.visible && party.lobbyId ? party.lobbyId : lobbyId);
  async function joinLobby(l: Lobby) {
    try {
      await call('party_join', { id: l.id });
    } catch (e) {
      return toasts.error('Не получилось вступить', e instanceof Error ? e.message : String(e));
    }
    lobbyId = l.id;
    sfx('ready');
    // голос — сразу, если у пати он есть (как в Discord: зашёл в пати — ты в канале; выйти можно одной кнопкой)
    if (l.voice && V) void V.voice.joinLobby(l.id);
  }
  const setTab = (t: View) => {
    tab = t;
    router.replace({ name: 'friends', tab: t });
  };
</script>

<div class="fp">
  <div class="head">
    <h1 class="disp">Друзья</h1>
    {#if friends}<span class="cnt mono">{friends.length}</span>{#if onlineCount}<span class="tag ok"><span class="dot ok"></span>{onlineCount} в сети</span>{/if}{/if}
    <Tabs
      label="Друзья"
      bind:value={tab}
      onchange={(t) => router.replace({ name: 'friends', tab: t })}
      tabs={[
        { id: 'friends', label: 'Друзья', icon: 'friends', badge: incoming + friendsHub.asks.length },
        { id: 'chats', label: 'Чаты', icon: 'message', badge: chat.total },
        { id: 'party', label: 'Поиск пати', icon: 'gamepad' },
      ]}
    />
    <span class="grow"></span>
    {#if tab === 'friends' && app.account}<button class="btn sm ghost fx" onclick={() => openProfile({ id: app.account!.id })} title="Так тебя видят друзья"><Icon name="user" size={16} />Мой профиль</button>{/if}
    {#if tab === 'friends' && !profileId}<button class="btn sm ghost fx" onclick={() => friendsHub.toggleFeed()} aria-pressed={!friendsHub.feedHidden} title={friendsHub.feedHidden ? 'Показать ленту друзей справа' : 'Скрыть ленту — список друзей на всю ширину'}><Icon name={friendsHub.feedHidden ? 'eye' : 'layers'} size={16} />{friendsHub.feedHidden ? 'Показать ленту' : 'Скрыть ленту'}</button>{/if}
    <!-- Приглашение по ссылке (docs/features/invite-link.md): для тех, кого ещё нет в друзьях и даже нет лаунчера -->
    <button class="btn sm ghost fx" onclick={() => ((linkOpen = true), sfx('open'))} title="Позвать по ссылке"><Icon name="link" size={16} />Ссылка-приглашение</button>
    <div class="addw" bind:this={addBox}>
      <button class="btn sm glass fx" aria-expanded={addOpen} onclick={() => (addOpen = !addOpen)}><Icon name="userPlus" size={16} />Добавить</button>
      {#if addOpen}
        <form class="addp panel" onsubmit={add}>
          <b>Добавить друга</b>
          <div class="ar">
            <input class="input" bind:this={addInput} placeholder="Ник в VORDA или Minecraft" bind:value={addNick} oninput={suggest} aria-label="Ник друга в VORDA или Minecraft" maxlength="17" autocomplete="off" />
            <button class="btn sm primary fx" disabled={addNick.trim().length < 3}>Отправить</button>
          </div>
          {#if hits.length}
            <ul class="hits" role="listbox" aria-label="Похожие ники">
              {#each hits as h (h.id)}
                <li><button type="button" role="option" aria-selected="false" disabled={h.friendship === 'pending' && h.requestedByMe} onmousedown={(e) => e.preventDefault()} onclick={() => (h.friendship === 'pending' && !h.requestedByMe ? ((addOpen = false), (hits = []), setTab('friends')) : add(undefined, h.nick))}><Avatar id={h.avatar} src={h.avatarUrl ?? null} size={24} /><b>{h.nick}</b>{#if hitNote(h)}<small>{hitNote(h)}</small>{/if}</button></li>
              {/each}
            </ul>
          {/if}
          {#if myNick}<button type="button" class="mynick" onclick={copyNick} title="Скопировать свой ник">Твой ник для друзей: <b>{myNick}</b><Icon name="copy" size={14} /></button>{/if}
        </form>
      {/if}
    </div>
  </div>

  {#if tab === 'friends' && profileId}
    {#key profileId}
      <FriendProfile id={profileId} friend={sorted.find((f) => f.id === profileId) ?? null} onclose={() => ((profileId = null), sfx('close'))} onask={askInvite} onplay={playWith} onparty={partyWith} onchat={openChat} ongift={(f) => gift.open({ friendId: f.id })} onmenu={openMenu} />
    {/key}
  {:else if tab === 'friends'}
    <div class="fv2" class:nofeed={friendsHub.feedHidden}>
      <section class="fmain" aria-label="Друзья">
        {#if friends === null}
          <div class="load" aria-busy="true">{#each Array.from({ length: 6 }, (_, k) => k) as k (k)}<i style:--k={k}></i>{/each}</div>
        {:else if friends.length === 0}
          <div class="first">
            <Empty icon="friends" title="Друзей пока нет" text="Добавь по нику или позови ссылкой — даже тех, у кого ещё нет VORDA." action={{ label: 'Добавить друга', icon: 'userPlus', run: () => (addOpen = true) }} second={{ label: 'Поиск пати', run: () => setTab('party') }} />
          </div>
          <Inbox reqs={reqs ?? []} onanswer={answer} oncall={callFriend} />
        {:else}
          <FriendsList
            friends={sorted}
            {cards}
            {inParty}
            onopen={openProfile}
            onplay={playWith}
            onparty={partyWith}
            onask={askInvite}
            onchat={openChat}
            ongift={(f) => gift.open({ friendId: f.id })}
            onfind={findPlayer}
            ongroup={(id) => ((groupEdit = { id }), sfx('open'))}
          >
            {#snippet top()}<Inbox reqs={reqs ?? []} onanswer={answer} oncall={callFriend} />{/snippet}
            {#snippet bottom()}
              {#if lobbies?.length}
                <div class="sec"><h2>Найти компанию</h2><span class="c mono">{lobbies.length}</span><span class="hint">пати из «Поиска пати» — вступил, и хост позовёт тебя сам</span></div>
                <div class="lobs">
                  {#each lobbies.slice(0, 3) as l (l.id)}
                    {@const cover = packCovers.of(l.packId)}
                    <div class="lob">
                      <div class="lcv">{#if cover}<img src={cover} alt="" loading="lazy" onerror={() => packCovers.failed(cover)} />{:else}<GenCover name={l.packName} loader="" compact />{/if}<span class="mono">{l.members}/{l.slots}</span></div>
                      <div class="lb2"><b>{l.title}</b><small>{l.packName}{l.voice ? ' · с голосом' : ''}</small><button class="btn xs glass fx tight" disabled={l.members >= l.slots || l.id === party.lobbyId} onclick={() => joinLobby(l).then(() => setTab('party'))}>{l.members >= l.slots ? 'Мест нет' : 'Вступить'}</button></div>
                    </div>
                  {/each}
                </div>
              {/if}
              <div class="sec"><h2>Ещё друзья</h2></div>
              <div class="ghosts">
                <button class="gcard fx" onclick={() => (addOpen = true)}><span class="gi"><Icon name="userPlus" size={20} /></span><b>Добавить друга</b><span>По нику VORDA или Minecraft</span></button>
                <button class="gcard fx" onclick={() => ((linkOpen = true), sfx('open'))}><span class="gi"><Icon name="link" size={20} /></span><b>Ссылка-приглашение</b><span>Даже тем, у кого нет VORDA — лаунчер поставится сам</span></button>
                <button class="gcard fx" onclick={() => setTab('party')}><span class="gi"><Icon name="gamepad" size={20} /></span><b>Поиск пати</b><span>Найди компанию прямо сейчас</span></button>
              </div>
            {/snippet}
          </FriendsList>
        {/if}
        <PartyBar {V} onmore={() => ((morePeople = true), sfx('open'))} oncreate={() => ((wizard = true), sfx('open'))} onsearch={() => setTab('party')} />
      </section>
      <FeedColumn hidden={friendsHub.feedHidden} />
    </div>
  {:else}
    <div class="body scroll">
      {#key tab}
        <div class="tp">
          {#if party.current && tab === 'party'}<PartyLobby oninvite={() => ((morePeople = true), sfx('open'))} />{/if}
          {#if roomId}{#key roomId}<LobbyRoom id={roomId} onleft={() => { party.lobbyClosed(roomId); lobbyId = null; lobbies = null; if (tab === 'party') void call('party_lobbies').then((l) => (lobbies = l)); }} />{/key}{/if}
          {#if tab === 'chats'}
            {#if friends === null}
              <p class="muted">Загружаем друзей…</p>
            {:else if sorted.length === 0}
              <Empty icon="friends" title="Друзей пока нет" action={{ label: 'Поиск пати', icon: 'gamepad', run: () => setTab('party') }} />
            {:else}
              <ChatPane friends={sorted} onask={askInvite} oninvite={callFriend} oncall={callF} />
            {/if}
          {:else if lobbies === null}
            <p class="muted">Ищем пати…</p>
          {:else if lobbies.length === 0}
            <Empty icon="gamepad" title="Сейчас никто не ищет компанию" action={party.current ? undefined : { label: 'Создать пати', icon: 'plus', run: () => (wizard = true) }} />
          {:else}
            <div class="lobbies">
              {#each lobbies as l (l.id)}
                {@const cover = packCovers.of(l.packId)}
                {@const full = l.members >= l.slots}
                <article class="lb" class:full>
                  <div class="lbb">
                    {#if cover}<img src={cover} srcset={coverSrcset(cover) ?? undefined} sizes="auto" alt="" loading="lazy" onerror={() => packCovers.failed(cover)} />{:else}<GenCover name={l.packName} loader="" compact />{/if}
                    <span class="lbp">{l.packName}</span>
                    <span class="lbs mono">{l.members}/{l.slots}</span>
                  </div>
                  <div class="lbm">
                    <b class="lbt">{l.title}</b>
                    <span class="host"><Avatar id={l.host.avatar} user={l.host.id} size={22} />Ведёт <b>{l.host.nick}</b></span>
                    {#if l.note}<p class="note">«{l.note}»</p>{/if}
                    <div class="seats" aria-label="Занято {l.members} из {l.slots}">
                      {#each Array.from({ length: l.slots }, (_, k) => k) as k (k)}<i class:on={k < l.members}></i>{/each}
                      <span>{full ? 'мест нет' : `${l.slots - l.members} ${plural(l.slots - l.members, ['место свободно', 'места свободно', 'мест свободно'])}`}</span>
                    </div>
                    <div class="lt">
                      {#if l.lang === 'ru'}<span class="tag">Русский</span>{/if}
                      {#if l.voice}<span class="tag"><Icon name="phone" size={12} />С голосом</span>{/if}
                    </div>
                    {#if l.id === party.lobbyId}<button class="btn glass fx tight" disabled>Твоё пати</button>{:else}<button class="btn primary fx tight" disabled={full} onclick={() => joinLobby(l)}>{#if full}Мест нет{:else}<Icon name="arrow" size={16} />Вступить{/if}</button>{/if}
                  </div>
                </article>
              {/each}
            </div>
          {/if}
        </div>
      {/key}
    </div>
  {/if}
</div>

{#if menu}<FriendMenu f={menu.f} anchor={menu.el} canWatch={W?.watch.access[menu.f.id] ?? null} onact={act} onclose={() => (menu = null)} />{/if}
{#if groupEdit}<GroupSheet friends={sorted} group={friendsHub.groups.find((g) => g.id === groupEdit?.id) ?? null} onclose={() => ((groupEdit = null), sfx('close'))} />{/if}

{#if inviteFor}
  <Sheet title="Позвать {inviteFor.nick}" onclose={() => ((inviteFor = null), sfx('close'))} width={420}>
    <p class="muted">Выбери сборку: игра запустится, мир откроется сам, и {inviteFor.nick} получит приглашение.</p>
    <div class="pick">
      {#each app.sortedLibrary.filter((i) => i.state !== 'installing') as i (i.slug)}
        <button class="pi fx" disabled={inviting} onclick={() => invite(i.slug)}>
          {#if i.cover}<img src={i.cover} alt="" width="64" height="36" />{/if}<b>{i.name}</b><Icon name="send" size={16} />
        </button>
      {:else}
        <Empty icon="library" title="Пока нет сборок" text="Поставь сборку из каталога или собери свою — и зови друзей." action={{ label: 'Открыть каталог', icon: 'packs', run: () => ((inviteFor = null), go({ name: 'packs' })) }} second={{ label: 'Собрать свою', run: () => ((inviteFor = null), builder.openStudio()) }} />
      {/each}
    </div>
  </Sheet>
{/if}

{#if chat.peer && tab !== 'chats'}<ChatSheet />{/if}
{#if linkOpen}<InviteLinkSheet onclose={() => ((linkOpen = false), sfx('close'))} />{/if}
{#if wizard}<PartyWizard onclose={() => ((wizard = false), sfx('close'))} />{/if}

{#if morePeople && party.current}
  <Sheet title="Позвать в пати" onclose={() => ((morePeople = false), sfx('close'))} width={420}>
    <p class="muted">«{party.current.target.name}»</p>
    <div class="pick">
      {#each sorted.filter((x) => !inParty.has(x.id)) as f (f.id)}
        <button class="pi fx" onclick={() => party.invite([f.id])}>
          <Avatar id={f.avatar} src={f.avatarUrl ?? null} size={32} /><b>{f.nick}</b><span class="muted">{f.presence === 'offline' ? 'не в сети' : ''}</span><Icon name="send" size={16} />
        </button>
      {:else}
        <Empty icon="friends" title="Все друзья уже в пати" />
      {/each}
    </div>
  </Sheet>
{/if}

{#if reportFor}
  <Sheet title="Пожаловаться на {reportFor.nick}" onclose={() => ((reportFor = null), (sure = null), sfx('close'))} width={420}>
    <form class="rep" onsubmit={report}>
      <p class="muted">Жалобу увидят только модераторы VORDA. Друг не узнает, кто пожаловался.</p>
      {#each ['Оскорбления', 'Читы', 'Спам или реклама', 'Мошенничество'] as r (r)}
        <label class="rr fx tight"><input type="radio" name="reason" value={r} bind:group={reason} />{r}</label>
      {/each}
      <button class="btn danger fx" disabled={!reason}>Отправить жалобу</button>
      <div class="rdrop">
        <button type="button" class="btn fx" onclick={() => drop('remove')}>{sure === 'remove' ? 'Точно удалить?' : 'Удалить из друзей'}</button>
        <button type="button" class="btn danger fx" onclick={() => drop('block')}>{sure === 'block' ? 'Точно заблокировать?' : 'Заблокировать'}</button>
      </div>
    </form>
  </Sheet>
{/if}

<style>
  .fp {
    height: 100%;
    display: flex;
    flex-direction: column;
    min-height: 0;
  }
  .head {
    position: relative;
    z-index: 5;
    flex: none;
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 18px 20px 14px 28px;
    min-width: 0;
  }
  .head > :global(.tabs) {
    flex: none;
    margin-left: 14px;
  }
  h1 {
    font-size: 26px;
    font-weight: 700;
    letter-spacing: -0.02em;
  }
  .cnt {
    font-size: 14px;
    font-weight: 600;
    color: var(--ink-4);
  }
  .grow {
    flex: 1;
  }
  .addw {
    position: relative;
  }
  .addp {
    position: absolute;
    right: 0;
    top: calc(100% + 8px);
    z-index: 20;
    display: grid;
    gap: 10px;
    width: 340px;
    padding: 14px;
    border-radius: 14px;
    animation: addin 0.16s var(--ease-in, ease-out) both;
  }
  @keyframes addin {
    from {
      opacity: 0;
      transform: translateY(-4px);
    }
  }
  .ar {
    display: flex;
    gap: 8px;
  }
  .ar .input {
    flex: 1;
    min-width: 0;
    height: 36px;
  }
  .hits {
    margin: 0;
    padding: 0;
    list-style: none;
  }
  .hits button {
    display: flex;
    align-items: center;
    gap: 8px;
    width: 100%;
    padding: 7px 8px;
    border: 0;
    border-radius: 8px;
    background: none;
    color: inherit;
    font: inherit;
    text-align: left;
    cursor: pointer;
  }
  .hits button:hover:not(:disabled),
  .hits button:focus-visible {
    background: var(--fill);
  }
  .hits button:disabled {
    opacity: 0.55;
    cursor: default;
  }
  .hits small {
    margin-left: auto;
    color: var(--ink-3);
    font-size: 11.5px;
  }
  .mynick {
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 0;
    border: 0;
    background: none;
    color: var(--ink-3);
    font: inherit;
    font-size: 12.5px;
    cursor: pointer;
  }
  .mynick b {
    color: var(--ink);
  }
  .mynick:hover b {
    text-decoration: underline;
  }
  /* слева большая часть — друзья, справа — лента (выбор владельца 04.12) */
  .fv2 {
    flex: 1;
    min-height: 0;
    display: grid;
    --feed-w: 420px;
    grid-template-columns: minmax(0, 1fr) var(--feed-w);
    border-top: 1px solid var(--line);
    /* скрыть/показать ленту — колонка плавно сужается до нуля, список занимает всю ширину */
    transition: grid-template-columns var(--t-panel, 0.32s) var(--ease, ease);
  }
  .fv2.nofeed {
    grid-template-columns: minmax(0, 1fr) 0px;
  }
  @media (max-width: 1240px) {
    .fv2 {
      --feed-w: 340px;
    }
  }
  @media (prefers-reduced-motion: reduce) {
    .fv2 {
      transition-duration: 0.18s;
    }
  }
  .fmain {
    display: flex;
    flex-direction: column;
    min-width: 0;
    min-height: 0;
    padding-top: 14px;
  }
  .first {
    padding: 10px 28px 0;
  }
  .load {
    flex: 1;
    display: grid;
    align-content: start;
    gap: 10px;
    padding: 50px 28px 0;
  }
  .load i {
    height: 44px;
    border-radius: 12px;
    background: var(--fill);
    opacity: calc(1 - var(--k) * 0.1);
    animation: pulse 1.4s ease-in-out infinite;
  }
  @keyframes pulse {
    50% {
      opacity: calc(0.6 - var(--k) * 0.06);
    }
  }
  .sec {
    display: flex;
    align-items: baseline;
    gap: 8px;
    margin: 10px 6px 10px;
  }
  .sec h2 {
    font-size: 15px;
    font-weight: 750;
  }
  .sec .c {
    color: var(--ink-4);
    font-size: 12.5px;
  }
  .sec .hint {
    margin-left: auto;
    font-size: 12px;
    color: var(--ink-4);
  }
  .lobs,
  .ghosts {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: 12px;
    margin-bottom: 14px;
  }
  .lob {
    border-radius: 14px;
    overflow: hidden;
    background: var(--bg-2);
    border: 1px solid var(--line);
  }
  .lcv {
    position: relative;
    height: 64px;
    overflow: hidden;
  }
  .lcv img,
  .lcv > :global(:not(span)) {
    width: 100%;
    height: 100%;
    object-fit: cover;
  }
  .lcv span {
    position: absolute;
    top: 8px;
    right: 8px;
    padding: 2px 8px;
    border-radius: 99px;
    background: rgba(6, 7, 10, 0.72);
    font-size: 11.5px;
    font-weight: 700;
  }
  .lb2 {
    display: grid;
    gap: 6px;
    padding: 10px 12px 12px;
  }
  .lb2 b {
    font-size: 13.5px;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .lb2 small {
    font-size: 12px;
    color: var(--ink-3);
  }
  .btn.xs {
    height: 30px;
    padding: 0 11px;
    font-size: 12.5px;
    font-weight: 700;
    border-radius: 9px;
  }
  .gcard {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 4px;
    min-height: 124px;
    padding: 14px 16px;
    border: 1.5px dashed var(--line-2);
    border-radius: 16px;
    background: none;
    color: var(--ink-3);
    font: inherit;
    font-size: 12.5px;
    text-align: left;
    cursor: pointer;
    transition:
      border-color 0.2s,
      background-color 0.2s,
      color 0.2s;
  }
  .gcard:hover {
    border-color: var(--ac-line);
    background: var(--ac-soft);
    color: var(--ink);
  }
  .gcard b {
    color: var(--ink);
    font-size: 14.5px;
  }
  .gi {
    display: grid;
    place-items: center;
    width: 38px;
    height: 38px;
    margin-bottom: auto;
    border-radius: 12px;
    background: var(--fill-2);
  }
  .body {
    flex: 1;
    min-height: 0;
    padding: 18px 32px 48px 28px;
  }
  .tp {
    animation: up var(--t-panel) var(--ease-in) both;
  }
  .rdrop {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    padding-top: 10px;
    border-top: 1px solid var(--line);
  }
  .lobbies {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(290px, 1fr));
    gap: 16px;
    max-width: 1200px;
  }
  .lb {
    display: grid;
    grid-template-rows: auto 1fr;
    border-radius: 20px;
    overflow: hidden;
    background: rgba(14, 15, 21, 0.9);
    border: 1px solid rgba(255, 255, 255, 0.08);
    transition:
      transform var(--t-micro) var(--ease),
      border-color var(--t-el);
  }
  .lb:hover {
    transform: translateY(-3px);
    border-color: var(--ac-line);
  }
  .lb.full {
    opacity: 0.7;
  }
  .lbb {
    position: relative;
    height: 110px;
    overflow: hidden;
  }
  .lbb img,
  .lbb > :global(:not(span)) {
    width: 100%;
    height: 100%;
    object-fit: cover;
  }
  .lbb::after {
    content: '';
    position: absolute;
    inset: 0;
    background: linear-gradient(180deg, rgba(14, 15, 21, 0) 30%, rgba(14, 15, 21, 0.92));
  }
  .lbp {
    position: absolute;
    z-index: 1;
    left: 14px;
    bottom: 10px;
    right: 70px;
    font-size: 12px;
    font-weight: 700;
    color: rgba(255, 255, 255, 0.85);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .lbs {
    position: absolute;
    z-index: 1;
    top: 10px;
    right: 10px;
    padding: 4px 10px;
    border-radius: 99px;
    background: rgba(8, 10, 14, 0.75);
    backdrop-filter: blur(8px);
    font-size: 12px;
    font-weight: 800;
  }
  .lbm {
    display: flex;
    flex-direction: column;
    gap: 10px;
    padding: 12px 16px 16px;
  }
  .lbt {
    font-family: var(--f-disp, inherit);
    font-size: 17px;
    line-height: 1.2;
  }
  .host {
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 12.5px;
    color: var(--ink-3);
  }
  .host b {
    color: var(--ink);
  }
  .note {
    padding: 8px 12px;
    border-radius: 12px;
    background: rgba(255, 255, 255, 0.04);
    border-left: 3px solid var(--ac-line);
    font-size: 13px;
    color: var(--ink-2);
  }
  .seats {
    display: flex;
    align-items: center;
    gap: 5px;
  }
  .seats i {
    width: 22px;
    height: 8px;
    border-radius: 99px;
    background: rgba(255, 255, 255, 0.09);
  }
  .seats i.on {
    background: linear-gradient(90deg, var(--ac), #37d67a);
  }
  .seats span {
    margin-left: 6px;
    font-size: 12px;
    color: var(--ink-3);
  }
  .lbm > .btn {
    margin-top: auto;
  }
  .lt {
    display: flex;
    gap: 6px;
    flex-wrap: wrap;
  }
  .pick {
    display: grid;
    gap: 6px;
    margin-top: 12px;
  }
  .pi {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 8px;
    border-radius: var(--r1);
    background: rgba(255, 255, 255, 0.04);
  }
  .pi:hover {
    background: rgba(255, 255, 255, 0.08);
  }
  .pi b {
    flex: 1;
    text-align: left;
  }
  .pi img {
    width: 64px;
    height: 36px;
    object-fit: cover;
    border-radius: 6px;
  }
  .rep {
    display: grid;
    gap: 8px;
  }
  .rr {
    display: flex;
    gap: 10px;
    align-items: center;
    padding: 10px;
    border-radius: var(--r1);
    background: rgba(255, 255, 255, 0.04);
    cursor: pointer;
  }
  .rr input {
    accent-color: var(--ac);
  }
</style>
