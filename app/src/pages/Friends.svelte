<script lang="ts">
  // Друзья (ТЗ §4.5): вкладки «Друзья», «Заявки», «Поиск пати». У друга: статус и активность,
  // «Присоединиться», «Позвать», чат, звонок, «Пожаловаться». Волна 3: «Создать пати» — мастер
  // (сборка → мир → друзья) и карточка своего пати со статусами и «Запустить всем».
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
  import BrandMark from '$lib/auth/BrandMark.svelte';
  import { router, go } from '$lib/state/router.svelte';
  import { app } from '$lib/state/app.svelte';
  import { toasts } from '$lib/state/toasts.svelte';
  import { call, type Friend, type FriendHit, type FriendRequest, type Lobby } from '$lib/bridge';
  import type { FriendsTab } from '$lib/logic/routes';
  import { relTime, plural } from '$lib/logic/text';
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

  // 30.11 (владелец: «заходишь в Друзья — сразу чаты»): первая вкладка — «Чаты»
  let tab = $state<FriendsTab>(router.route.name === 'friends' ? (router.route.tab ?? 'chats') : 'chats');
  let friends = $state<Friend[] | null>(null);
  let reqs = $state<FriendRequest[] | null>(null);
  let lobbies = $state<Lobby[] | null>(null);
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
  const inParty = $derived(new Set(party.current?.members.map((m) => m.id) ?? []));
  $effect(() => {
    if (tab === 'party' && lobbies === null) void call('party_lobbies').then((l) => (lobbies = l));
  });
  // 01.12 (владелец: «перехожу из чата в Поиск пати — справа вылезает чат с последним игроком»): переписка вкладки «Чаты»
  // живёт только там — на других вкладках её шторка не всплывает сама
  let prevTab = untrack(() => tab);
  $effect(() => {
    if (prevTab === 'chats' && tab !== 'chats') chat.close();
    prevTab = tab;
  });

  const PRES = { playing: 'Играет', online: 'В сети', away: 'Отошёл', offline: 'Не в сети' };
  const order = { playing: 0, online: 1, away: 2, offline: 3 };
  const sorted = $derived((friends ?? []).slice().sort((a, b) => order[a.presence] - order[b.presence]));
  const incoming = $derived((reqs ?? []).filter((r) => r.incoming).length);
  // группы: играют — крупные карточки с обложкой, в сети — строки, не в сети — компактно внизу
  const playingNow = $derived(sorted.filter((f) => f.presence === 'playing'));
  const onlineNow = $derived(sorted.filter((f) => f.presence === 'online' || f.presence === 'away'));
  const offlineNow = $derived(sorted.filter((f) => f.presence === 'offline'));
  // Сайт отдаёт служебный экран лаунчера («settings», «home»…) — игроку это ничего не говорит (скриншот владельца 29.11).
  const SCREEN_RU: Record<string, string> = { home: 'На главной', settings: 'В настройках', packs: 'Выбирает сборку', catalog: 'Выбирает сборку', library: 'В библиотеке', friends: 'В друзьях', workshop: 'В Мастерской', profile: 'В профиле', create: 'Создаёт мод в Genesis', worlds: 'Смотрит миры', server: 'На сервере 24/7', instance: 'Настраивает сборку', museum: 'В Музее' };
  function activityText(f: Friend): string {
    if (f.presence === 'offline') return 'Не в сети';
    const a = (f.activity ?? '').trim();
    if (!a) return PRES[f.presence];
    if (/^[a-z_:-]+$/.test(a)) return SCREEN_RU[a.split(/[:_-]/)[0]] ?? 'В лаунчере';
    return a;
  }
  const packOf = (f: Friend) => (f.activity ?? '').replace(/^Играет в\s*/i, '') || 'Minecraft';
  const asTitle = (k: 'microsoft' | 'elyby' | 'vorda') => (k === 'microsoft' ? 'лицензия Microsoft' : k === 'elyby' ? 'Ely.by' : 'без лицензии, ник VORDA');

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
      reload();
    } else toasts.error('Не получилось', r.message || (r.code === 'offline' ? 'Нет связи с сайтом VORDA — попробуй через минуту.' : 'Проверь ник: 3–16 символов, латиница.'));
  }
  // Свой ник для друзей (29.11): друг добавляет по нику VORDA — его видно здесь, с кнопкой «Скопировать».
  const myNick = $derived(app.account?.nick ?? '');
  async function copyNick() {
    try { await navigator.clipboard.writeText(myNick); toasts.ok('Ник скопирован', 'Отправь его другу — он добавит тебя в «Друзья».'); } catch { /* буфер недоступен */ }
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
  const join = (f: Friend) => app.joinFriend(f);

  // Позвать: выбрать сборку
  let inviteFor = $state<Friend | null>(null);
  // 30.11 (обращение №5): раньше без запущенной игры отказ ядра терялся — окно просто ничего не делало. Теперь: игра этой
  // сборки идёт — зовём сразу; не идёт — пати с этим другом и запуск: мир откроется сам, приглашение уйдёт само.
  let inviting = $state(false);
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
      inviteFor = null;
    } catch (e) {
      toasts.error(`Не получилось позвать ${f.nick}`, (e as Error).message);
    } finally {
      inviting = false;
    }
  }
  // Пожаловаться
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
</script>

<div class="fp">
  <div class="head">
    <h1 class="disp">Друзья</h1>
    <Tabs
      label="Друзья"
      bind:value={tab}
      onchange={(t) => router.replace({ name: 'friends', tab: t })}
      tabs={[
        { id: 'chats', label: 'Чаты', icon: 'message', badge: chat.total },
        { id: 'friends', label: 'Друзья', icon: 'friends' },
        { id: 'requests', label: 'Заявки', icon: 'userPlus', badge: incoming },
        { id: 'party', label: 'Поиск пати', icon: 'gamepad' },
      ]}
    />
    <div class="quick">
      <button class="btn glass fx" onclick={() => go({ name: 'library' })} title="Твои сборки"><Icon name="library" size={18} />Библиотека</button>
      <!-- Приглашение по ссылке (docs/features/invite-link.md): для тех, кого ещё нет в друзьях и даже нет лаунчера -->
      <button class="btn glass fx" onclick={() => ((linkOpen = true), sfx('open'))} title="Позвать по ссылке" aria-label="Позвать по ссылке"><Icon name="link" size={18} />По ссылке</button>
      {#if !party.current}<button class="btn fx" class:primary={!playingNow.some((f) => f.joinable)} class:glass={playingNow.some((f) => f.joinable)} onclick={() => ((wizard = true), sfx('open'))}><Icon name="party" size={18} />Создать пати</button>{/if}
    </div>
    <form class="add" onsubmit={add}>
      <input class="input" placeholder="Ник друга в VORDA" bind:value={addNick} oninput={suggest} onblur={() => setTimeout(() => (hits = []), 200)} aria-label="Ник друга в VORDA или Minecraft" maxlength="17" autocomplete="off" />
      {#if hits.length}
        <ul class="hits" role="listbox" aria-label="Похожие ники">
          {#each hits as h (h.id)}
            <li><button type="button" role="option" aria-selected="false" disabled={h.friendship === 'pending' && h.requestedByMe} onmousedown={(e) => e.preventDefault()} onclick={() => (h.friendship === 'pending' && !h.requestedByMe ? ((tab = 'requests'), (hits = [])) : add(undefined, h.nick))}><Avatar id={h.avatar} src={h.avatarUrl ?? null} size={24} /><b>{h.nick}</b>{#if hitNote(h)}<small>{hitNote(h)}</small>{/if}</button></li>
          {/each}
        </ul>
      {/if}
      <button class="btn glass fx" disabled={addNick.trim().length < 3}><Icon name="userPlus" size={18} />Добавить</button>
    </form>
  </div>

  <div class="body scroll">
    {#key tab}
      <div class="tp">
        {#if myNick && tab !== 'party'}<button type="button" class="mynick" onclick={copyNick} title="Скопировать свой ник">Твой ник для друзей: <b>{myNick}</b><Icon name="copy" size={14} /></button>{/if}
        {#if party.current && tab !== 'requests'}<PartyLobby oninvite={() => ((morePeople = true), sfx('open'))} />{/if}
        {#if roomId && tab !== 'requests'}{#key roomId}<LobbyRoom id={roomId} onleft={() => { party.lobbyClosed(roomId); lobbyId = null; lobbies = null; if (tab === 'party') void call('party_lobbies').then((l) => (lobbies = l)); }} />{/key}{/if}
        {#if tab === 'chats'}
          {#if friends === null}
            <p class="muted">Загружаем друзей…</p>
          {:else if sorted.length === 0}
            <Empty icon="friends" title="Друзей пока нет" action={{ label: 'Поиск пати', icon: 'gamepad', run: () => (tab = 'party') }} />
          {:else}
            <ChatPane friends={sorted} onjoin={join} oninvite={(f) => ((inviteFor = f), sfx('open'))} oncall={callF} />
          {/if}
        {:else if tab === 'friends'}
          {#if friends === null}
            <p class="muted">Загружаем друзей…</p>
          {:else if sorted.length === 0}
            <Empty icon="friends" title="Друзей пока нет" action={{ label: 'Поиск пати', icon: 'gamepad', run: () => (tab = 'party') }} />
          {:else}
            <div class="fsum">
              <div class="stk" aria-hidden="true">
                {#each [...playingNow, ...onlineNow].slice(0, 5) as f (f.id)}<Avatar id={f.avatar} src={f.avatarUrl ?? null} size={30} />{/each}
              </div>
              <span class="sn"><b class="mono">{playingNow.length}</b> {plural(playingNow.length, ['играет', 'играют', 'играют'])}</span>
              <span class="sn"><b class="mono">{onlineNow.length}</b> в сети</span>
              <span class="sn dim"><b class="mono">{sorted.length}</b> {plural(sorted.length, ['друг', 'друга', 'друзей'])}</span>
            </div>

            {#if playingNow.length}
              <h2 class="gh"><span class="dot ok"></span>Сейчас играют<span class="gc mono">{playingNow.length}</span></h2>
              <div class="pgrid">
                {#each playingNow as f, n (f.id)}
                  {@const cover = packCovers.of(f.packId)}
                  <article class="pc">
                    <div class="pcb">
                      {#if cover}<img src={cover} srcset={coverSrcset(cover) ?? undefined} sizes="auto" alt="" loading="lazy" />{:else}<GenCover name={packOf(f)} loader="" compact />{/if}
                      <span class="live"><i></i>В игре</span>
                    </div>
                    <div class="pcm">
                      <span class="pav"><Avatar id={f.avatar} src={f.avatarUrl ?? null} size={52} ring="ok" /></span>
                      <div class="fn">
                        <b>{f.nick}</b>
                        {#if f.playingAs}<span class="pa" title="В Minecraft — {asTitle(f.playingAs.kind)}: {f.playingAs.name}"><BrandMark brand={f.playingAs.kind} size={13} />{f.playingAs.name}</span>{/if}
                      </div>
                    </div>
                    <p class="pw"><Icon name="gamepad" size={15} /><span>{packOf(f)}</span></p>
                    <div class="pca">
                      {#if f.joinable}
                        <!-- главная (медная) — только у первого, у остальных стеклянная -->
                        <button class="btn fx tight grow" class:primary={n === 0} class:glass={n !== 0} onclick={() => join(f)}><Icon name="arrow" size={16} />Присоединиться</button>
                      {:else if party.current}
                        <button class="btn fx tight grow" disabled={inParty.has(f.id)} onclick={() => party.invite([f.id])}><Icon name="party" size={16} />{inParty.has(f.id) ? 'Уже в пати' : 'Позвать в пати'}</button>
                      {:else}
                        <button class="btn fx tight grow" onclick={() => ((inviteFor = f), sfx('open'))} title="Позвать в одну из твоих сборок"><Icon name="userPlus" size={16} />Позвать к себе</button>
                      {/if}
                      <!-- «Смотреть друга»: только если друг разрешил (сайт watch/friends) -->
                      {#if W?.watch.access[f.id]}<button class="btn glass fx tight" onclick={() => W?.openWatch(f)} title={W.watch.access[f.id] === 'ask' ? `${f.nick} получит запрос и решит, показывать ли игру` : 'Трансляция игры прямо в лаунчер'}><Icon name="eye" size={16} />{W.watch.access[f.id] === 'ask' ? 'Попросить' : 'Смотреть'}</button>{/if}
                      <span class="ig">
                        <button class="ibtn fx tight" onclick={() => openChat(f)} aria-label="Чат с {f.nick}{chat.unread[f.id] ? `, новых: ${chat.unread[f.id]}` : ''}" title="Чат"><Icon name="message" size={17} />{#if chat.unread[f.id]}<span class="ub mono">{chat.unread[f.id]}</span>{/if}</button>
                        <button class="ibtn fx tight" onclick={() => callF(f)} aria-label="Позвонить {f.nick}" title="Звонок"><Icon name="phone" size={17} /></button>
                        <button class="ibtn fx tight" onclick={() => gift.open({ friendId: f.id })} aria-label="Подарок для {f.nick}" title="Подарить"><Icon name="gift" size={16} /></button>
                    <button class="ibtn fx tight rp" onclick={() => ((reportFor = f), sfx('open'))} aria-label="Пожаловаться на {f.nick}" title="Пожаловаться"><Icon name="flag" size={15} /></button>
                      </span>
                    </div>
                  </article>
                {/each}
              </div>
            {/if}

            {#snippet row(f: Friend)}
              <div class="fr {f.presence}">
                <Avatar id={f.avatar} src={f.avatarUrl ?? null} size={42} ring={f.presence === 'online' ? 'ok' : f.presence === 'away' ? 'warn' : null} />
                <div class="fn">
                  <b>{f.nick}{#if f.playingAs}<span class="pa" title="В Minecraft — {asTitle(f.playingAs.kind)}: {f.playingAs.name}"><BrandMark brand={f.playingAs.kind} size={13} />{f.playingAs.name}</span>{/if}</b>
                  <span><span class="dot {f.presence === 'offline' ? '' : f.presence === 'away' ? 'warn' : 'ok'}"></span>{activityText(f)}{f.presence === 'offline' && f.lastSeen ? ` · был ${relTime(f.lastSeen)}` : ''}</span>
                </div>
                <div class="fa">
                  {#if f.joinable}<button class="btn sm glass fx tight" onclick={() => join(f)}><Icon name="arrow" size={14} />Присоединиться</button>{/if}
                  {#if W?.watch.access[f.id]}<button class="btn sm glass fx tight" onclick={() => W?.openWatch(f)}><Icon name="eye" size={14} />{W.watch.access[f.id] === 'ask' ? 'Попросить посмотреть' : 'Смотреть'}</button>{/if}
                  {#if f.presence !== 'offline'}
                    {#if party.current}
                      <button class="btn sm fx tight" disabled={inParty.has(f.id)} onclick={() => party.invite([f.id])}><Icon name="party" size={14} />{inParty.has(f.id) ? 'Уже в пати' : 'Позвать в пати'}</button>
                    {:else}
                      <button class="btn sm fx tight" onclick={() => ((inviteFor = f), sfx('open'))} title="Позвать в одну из твоих сборок"><Icon name="userPlus" size={14} />Позвать</button>
                    {/if}
                  {/if}
                  <span class="ig">
                    <button class="ibtn fx tight" onclick={() => openChat(f)} aria-label="Чат с {f.nick}{chat.unread[f.id] ? `, новых: ${chat.unread[f.id]}` : ''}" title="Чат"><Icon name="message" size={17} />{#if chat.unread[f.id]}<span class="ub mono">{chat.unread[f.id]}</span>{/if}</button>
                    {#if f.presence !== 'offline'}<button class="ibtn fx tight" onclick={() => callF(f)} aria-label="Позвонить {f.nick}" title="Звонок"><Icon name="phone" size={17} /></button>{/if}
                    <button class="ibtn fx tight" onclick={() => gift.open({ friendId: f.id })} aria-label="Подарок для {f.nick}" title="Подарить"><Icon name="gift" size={16} /></button>
                    <button class="ibtn fx tight rp" onclick={() => ((reportFor = f), sfx('open'))} aria-label="Пожаловаться на {f.nick}" title="Пожаловаться"><Icon name="flag" size={15} /></button>
                  </span>
                </div>
              </div>
            {/snippet}

            {#if !playingNow.length && !onlineNow.length}
              <div class="quiet">
                <span class="qi" aria-hidden="true"><Icon name="moon" size={26} /></span>
                <div class="qt"><b>Сейчас все друзья не в сети</b><span>Позови их в пати — приглашение придёт в лаунчер и в Telegram, а друзья с VORDA зайдут в твой мир в один клик. Или найди компанию прямо сейчас.</span></div>
                <div class="qa">
                  {#if !party.current}<button class="btn primary fx tight" onclick={() => ((wizard = true), sfx('open'))}><Icon name="party" size={16} />Создать пати</button>{/if}
                  <button class="btn fx tight" onclick={() => (tab = 'party')}><Icon name="gamepad" size={16} />Поиск пати</button>
                </div>
              </div>
            {/if}
            {#if onlineNow.length}
              <h2 class="gh"><span class="dot ok"></span>В сети<span class="gc mono">{onlineNow.length}</span></h2>
              <div class="list">{#each onlineNow as f (f.id)}{@render row(f)}{/each}</div>
            {/if}
            {#if offlineNow.length}
              <h2 class="gh muted"><span class="dot"></span>Не в сети<span class="gc mono">{offlineNow.length}</span></h2>
              <div class="list">{#each offlineNow as f (f.id)}{@render row(f)}{/each}</div>
            {/if}
          {/if}
        {:else if tab === 'requests'}
          {#if reqs === null}
            <p class="muted">Загружаем заявки…</p>
          {:else if reqs.length === 0}
            <Empty icon="userPlus" title="Заявок нет" />
          {:else}
            <div class="list">
              {#each reqs as r (r.id)}
                <div class="fr" class:in={r.incoming}>
                  <Avatar id={r.avatar} user={r.id} size={42} />
                  <div class="fn"><b>{r.nick}</b><span>{r.incoming ? 'Хочет в друзья' : 'Ты отправил заявку'} · {relTime(r.sentAt)}</span></div>
                  <div class="fa">
                    {#if r.incoming}
                      <button class="btn sm primary fx tight" onclick={() => answer(r, true)}><Icon name="check" size={14} />Принять</button>
                      <button class="btn sm fx tight" onclick={() => answer(r, false)}>Отклонить</button>
                    {:else}
                      <button class="btn sm fx tight" onclick={() => answer(r, false)}>Отменить</button>
                    {/if}
                  </div>
                </div>
              {/each}
            </div>
          {/if}
        {:else}
          {#if lobbies === null}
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
                    {#if cover}<img src={cover} srcset={coverSrcset(cover) ?? undefined} sizes="auto" alt="" loading="lazy" />{:else}<GenCover name={l.packName} loader="" compact />{/if}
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
        {/if}
      </div>
    {/key}
  </div>
</div>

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
  .rdrop {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    padding-top: 10px;
    border-top: 1px solid var(--line);
  }
  .ibtn:has(.ub) {
    position: relative;
  }
  .ub {
    position: absolute;
    top: -4px;
    right: -4px;
    min-width: 18px;
    height: 18px;
    padding: 0 5px;
    border-radius: 99px;
    background: var(--ac);
    color: var(--ac-ink);
    font-size: 11px;
    font-weight: 700;
    line-height: 18px;
    text-align: center;
  }
  .fp {
    height: 100%;
    display: flex;
    flex-direction: column;
    padding: 8px 0 0 48px;
  }
  .head {
    /* подсказки ника (.hits) выпадают поверх списка ниже */
    position: relative;
    z-index: 5;
    display: flex;
    align-items: center;
    gap: 24px;
    padding-right: 32px;
  }
  /* вкладки не сжимаются полем «Ник друга»: «Поиск пати» всегда виден целиком */
  .head > :global(.tabs) {
    flex: none;
  }
  h1 {
    font-size: 26px;
    font-weight: 700;
  }
  /* быстрые действия — в правом верхнем углу, после поиска по нику */
  /* «играет как …»: значок способа входа и ник в игре — рядом с ником VORDA */
  .pa {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    margin-left: 10px;
    font-size: 12px;
    font-weight: 600;
    color: var(--ink-3);
    vertical-align: 1px;
  }
  .quick {
    order: 2;
    display: flex;
    gap: 8px;
  }
  .hits {
    position: absolute;
    z-index: 20;
    top: calc(100% + 6px);
    left: 0;
    min-width: 240px;
    margin: 0;
    padding: 6px;
    list-style: none;
    border-radius: 12px;
    background: var(--surface-2, #121a2e);
    box-shadow: 0 12px 32px #0008, inset 0 0 0 1px #ffffff14;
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
  .hits button:hover:not(:disabled), .hits button:focus-visible {
    background: #ffffff10;
  }
  .hits button:disabled {
    opacity: 0.55;
    cursor: default;
  }
  .hits small {
    margin-left: auto;
    color: var(--text-2, #a9b6d8);
    font-size: 11.5px;
  }
  .mynick {
    display: flex;
    align-items: center;
    margin: 0 0 12px;
    gap: 6px;
    padding: 0;
    border: 0;
    background: none;
    color: var(--text-2, #a9b6d8);
    font: inherit;
    font-size: 12.5px;
    cursor: pointer;
  }
  .mynick b {
    color: var(--text, #fff);
  }
  .mynick:hover b {
    text-decoration: underline;
  }
  .add {
    position: relative;
    margin-left: auto;
    display: flex;
    gap: 8px;
    min-width: 0;
    flex: 0 1 auto;
  }
  .add .input {
    width: 200px;
    min-width: 96px;
    flex: 0 1 auto;
    height: 40px;
  }
  .add .btn {
    height: 40px;
  }
  .body {
    flex: 1;
    min-height: 0;
    padding: 18px 32px 48px 0;
  }
  .tp {
    animation: up var(--t-panel) var(--ease-in) both;
  }
  /* никто не в сети — понятный следующий шаг (владелец 29.11: «сделать красивей, интересней, понятней») */
  .quiet { display: flex; flex-wrap: wrap; align-items: center; gap: 14px 18px; margin: 0 0 18px; padding: 18px 20px; border-radius: 18px; background: linear-gradient(135deg, color-mix(in srgb, var(--ac) 12%, transparent), rgba(255, 255, 255, 0.02) 70%); border: 1px solid var(--ac-line); }
  .qi { display: grid; place-items: center; width: 52px; height: 52px; flex: none; border-radius: 16px; color: var(--ac); background: color-mix(in srgb, var(--ac) 14%, #0b0d14); }
  .qt { display: grid; gap: 4px; min-width: 240px; flex: 1; }
  .qt b { font-size: 16px; }
  .qt span { font-size: 13.5px; line-height: 1.45; color: var(--ink-2); }
  .qa { display: flex; flex-wrap: wrap; gap: 8px; }
  /* сводка: кто сейчас в сети */
  .fsum {
    display: flex;
    align-items: center;
    gap: 14px;
    flex-wrap: wrap;
    padding: 12px 16px;
    margin-bottom: 18px;
    max-width: 1100px;
    border-radius: 18px;
    background: linear-gradient(100deg, rgba(55, 214, 122, 0.1), rgba(14, 15, 21, 0.82) 45%);
    border: 1px solid rgba(255, 255, 255, 0.07);
  }
  .stk {
    display: flex;
  }
  .stk > :global(*) {
    margin-left: -8px;
    box-shadow: 0 0 0 2px #0e0f15;
    border-radius: 50%;
  }
  .stk > :global(*:first-child) {
    margin-left: 0;
  }
  .sn {
    font-size: 13px;
    color: var(--ink-2);
  }
  .sn b {
    font-size: 17px;
    font-weight: 800;
    color: #fff;
    margin-right: 2px;
  }
  .sn.dim b {
    color: var(--ink-2);
  }
  .gh {
    display: flex;
    align-items: center;
    gap: 8px;
    margin: 4px 0 10px;
    font-size: 13px;
    font-weight: 700;
    letter-spacing: 0.04em;
    text-transform: uppercase;
    color: var(--ink-2);
  }
  .gh.muted {
    color: var(--ink-3);
  }
  .gc {
    padding: 1px 8px;
    border-radius: 99px;
    background: rgba(255, 255, 255, 0.07);
    font-size: 11.5px;
    color: var(--ink-3);
  }
  /* играют — карточки с обложкой сборки */
  .pgrid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(280px, 1fr));
    gap: 14px;
    max-width: 1100px;
    margin-bottom: 22px;
  }
  .pc {
    position: relative;
    display: grid;
    border-radius: 20px;
    overflow: hidden;
    background: rgba(14, 15, 21, 0.9);
    border: 1px solid rgba(55, 214, 122, 0.22);
    box-shadow: 0 10px 30px -18px rgba(55, 214, 122, 0.5);
    transition:
      transform var(--t-micro) var(--ease),
      border-color var(--t-el);
  }
  .pc:hover {
    transform: translateY(-3px);
    border-color: rgba(55, 214, 122, 0.45);
  }
  .pcb {
    position: relative;
    height: 96px;
    overflow: hidden;
  }
  .pcb img,
  .pcb > :global(:not(span)) {
    width: 100%;
    height: 100%;
    object-fit: cover;
  }
  .pcb::after {
    content: '';
    position: absolute;
    inset: 0;
    background: linear-gradient(180deg, rgba(14, 15, 21, 0.05), rgba(14, 15, 21, 0.95));
  }
  .live {
    position: absolute;
    z-index: 1;
    top: 10px;
    right: 10px;
    display: inline-flex;
    align-items: center;
    gap: 6px;
    padding: 4px 10px;
    border-radius: 99px;
    background: rgba(8, 10, 14, 0.75);
    backdrop-filter: blur(8px);
    font-size: 11.5px;
    font-weight: 700;
    color: var(--ok);
  }
  .live i {
    width: 7px;
    height: 7px;
    border-radius: 50%;
    background: var(--ok);
    box-shadow: 0 0 0 0 rgba(55, 214, 122, 0.6);
    animation: livepulse 1.8s ease-out infinite;
  }
  @keyframes livepulse {
    to {
      box-shadow: 0 0 0 8px rgba(55, 214, 122, 0);
    }
  }
  .pcm {
    position: relative;
    z-index: 1;
    display: flex;
    align-items: flex-end;
    gap: 12px;
    margin: -34px 14px 0;
  }
  .pav {
    border-radius: 50%;
    box-shadow: 0 0 0 4px rgba(14, 15, 21, 0.95);
  }
  .pcm .fn b {
    font-size: 16px;
  }
  .pcm .pa {
    margin-left: 0;
  }
  .pw {
    display: flex;
    align-items: center;
    gap: 8px;
    margin: 10px 14px 0;
    font-size: 13px;
    color: var(--ink-2);
  }
  .pw :global(svg) {
    color: var(--ok);
    flex: none;
  }
  .pw span {
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .pca {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 12px 14px 14px;
  }
  .grow {
    flex: 1;
  }
  /* группа иконок-действий в одной капсуле */
  .ig {
    display: inline-flex;
    padding: 2px;
    border-radius: 12px;
    background: rgba(255, 255, 255, 0.04);
    border: 1px solid rgba(255, 255, 255, 0.06);
  }
  .ig .ibtn {
    width: 34px;
    height: 34px;
  }
  .ig .rp {
    color: var(--ink-3);
  }
  .ig .rp:hover {
    color: var(--bad);
  }
  .list {
    display: grid;
    gap: 6px;
    max-width: 1100px;
    margin-bottom: 22px;
  }
  .fr {
    position: relative;
    display: flex;
    align-items: center;
    gap: 14px;
    padding: 10px 12px 10px 16px;
    border-radius: 16px;
    background: rgba(14, 15, 21, 0.82);
    border: 1px solid rgba(255, 255, 255, 0.06);
    overflow: hidden;
    transition:
      background var(--t-el),
      border-color var(--t-el);
  }
  .fr::before {
    content: '';
    position: absolute;
    left: 0;
    top: 10px;
    bottom: 10px;
    width: 3px;
    border-radius: 0 3px 3px 0;
    background: transparent;
  }
  .fr.online::before,
  .fr.in::before {
    background: var(--ok);
  }
  .fr.away::before {
    background: var(--warn);
  }
  .fr:hover {
    background: rgba(20, 22, 30, 0.9);
    border-color: rgba(255, 255, 255, 0.1);
  }
  .fr.offline {
    background: rgba(14, 15, 21, 0.55);
  }
  .fr.offline :global(.av),
  .fr.offline .fn {
    opacity: 0.65;
  }
  .fn {
    flex: 1;
    display: grid;
    gap: 2px;
    min-width: 0;
  }
  .fn > span {
    display: flex;
    align-items: center;
    gap: 6px;
    font-size: 12.5px;
    color: var(--ink-3);
  }
  .fa {
    display: flex;
    align-items: center;
    gap: 4px;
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
