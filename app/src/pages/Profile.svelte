<script lang="ts">
  // Профиль: шапка — свой баннер (или фон сцены из Мастерской), свой аватар (загрузка и обрезка в лаунчере, тот же
  // в шапке лаунчера — state/me), значки-награды с сайта, уровень и звание, история игр с мастерством по сборкам, «Костёр» и его награды, задания недели, друзья,
  // паспорт игрока, ворды и VORDA+.
  import Icon from '$lib/icons/Icon.svelte';
  import type { IconName } from '$lib/icons/icons';
  import Avatar from '$lib/components/Avatar.svelte';
  import WalletSheet from '$lib/workshop/WalletSheet.svelte';
  import Dialog from '$lib/workshop/Dialog.svelte';
  import AvatarEditor from '$lib/profile/AvatarEditor.svelte';
  import BannerEditor from '$lib/profile/BannerEditor.svelte';
  import ShareProfile from '$lib/profile/ShareProfile.svelte';
  import QuestTiles from '$lib/profile/QuestTiles.svelte';
  import VordsCard from '$lib/profile/VordsCard.svelte';
  import Badge from '$lib/profile/Badge.svelte';
  import BadgesSheet from '$lib/profile/BadgesSheet.svelte';
  import { badgeList, showcaseOf } from '$lib/profile/badges';
  import { me } from '$lib/state/me.svelte';
  import { loadMoments } from '$lib/clips/flag';
  import { call, type AvatarId, type ProfileFull, type Quest } from '$lib/bridge';
  import { app } from '$lib/state/app.svelte';
  import { go } from '$lib/state/router.svelte';
  import { wallet } from '$lib/state/wallet.svelte';
  import { toasts } from '$lib/state/toasts.svelte';
  import { perf } from '$lib/state/perf.svelte';
  import { sfx } from '$lib/sound/audio';
  import { ACH_XP, sinceText, agoText, hoursText, levelOf, mastery, MASTERY, xpOf } from '$lib/profile/level';
  import { DEFAULT_LOOK, normalizeLook, type Look } from '$lib/workshop/look';
  import { buildItems, plural, type CatalogFile } from '$lib/workshop/catalog';
  import { SCENES } from '$lib/workshop/texture';
  import { sceneStill } from '$lib/backgrounds/still';
  import { sceneForWorkshop } from '$lib/backgrounds/scenes';
  import Campfire from '$lib/profile/Campfire.svelte';
  import FriendSheet from '$lib/profile/FriendSheet.svelte';
  import type { Friend, StreakInfo } from '$lib/bridge';

  let p = $state<ProfileFull | null>(null);
  let err = $state<string | null>(null);
  let quests = $state<Quest[]>([]);
  async function load() {
    try {
      const [full, old] = await Promise.all([call('profile_full', {}), call('profile_get').catch(() => null)]);
      me.set(full.avatar, full.avatarUrl);
      p = { ...full, achievements: full.achievements.length ? full.achievements : (old?.achievements ?? []), streak: full.streak.best ? full.streak : { days: old?.streakDays ?? 0, best: old?.streakBest ?? 0 } };
    } catch (e) {
      err = e instanceof Error ? e.message : String(e);
    }
  }
  void load();
  void wallet.refresh();
  void call('quests_board').then((q) => (quests = q)).catch(() => undefined);

  /* «Костёр»: серия, поленья, день по Москве (GET streak); без ответа — из профиля */
  let streak = $state<StreakInfo | null>(null);
  void call('streak_get').then((x) => (streak = x)).catch(() => undefined);
  const fire = $derived<StreakInfo>(streak ?? { days: p?.streak.days ?? 0, best: p?.streak.best ?? 0, logs: 0, lastDay: null, today: false });

  /* Друзья: присутствие из friends_list, поленья — раз в день каждому */
  let friendsLive = $state<Friend[]>([]);
  void call('friends_list').then((f) => (friendsLive = f)).catch(() => undefined);
  const WOOD = 'vorda.profile.wood.';
  const todayKey = () => new Date(Date.now() + 3 * 3_600_000).toISOString().slice(0, 10);
  let woodGiven = $state(new Set<string>((() => { try { return JSON.parse(localStorage.getItem(WOOD + todayKey()) ?? '[]') as string[]; } catch { return []; } })()));
  function markWood(id: string) {
    woodGiven = new Set([...woodGiven, id]);
    try { localStorage.setItem(WOOD + todayKey(), JSON.stringify([...woodGiven])); } catch { /* нет хранилища */ }
  }
  async function wood(id: string, nick: string) {
    const r = await call('streak_wood', { userId: id });
    if (r.ok) {
      markWood(id);
      sfx('ready');
      toasts.ok('Полено для ' + nick, r.message);
    } else {
      if (/уже/.test(r.message)) markWood(id);
      toasts.error('Не получилось', r.message);
    }
  }
  const PRES: Record<string, string> = { online: 'В сети', playing: 'Играет', away: 'Отошёл', offline: 'Не в сети' };
  const friendRows = $derived(
    (p?.friends ?? []).map((f) => {
      const live = friendsLive.find((x) => x.id === f.id);
      return { ...f, avatarUrl: live?.avatarUrl ?? f.avatarUrl ?? null, presence: live?.presence ?? 'offline', activity: live?.activity ?? null, lastSeen: live?.lastSeen ?? null };
    }).sort((a, b) => ['playing', 'online', 'away', 'offline'].indexOf(a.presence) - ['playing', 'online', 'away', 'offline'].indexOf(b.presence)),
  );
  let friendOpen = $state<{ id: string; nick: string } | null>(null);

  /* Цвет ника (VORDA+) */
  let colorOpen = $state(false);
  async function setColor(c: string | null) {
    const r = await call('profile_nick_color', { color: c });
    if (r.ok && p) {
      p = { ...p, nickColor: c };
      sfx('select');
    } else if (!r.ok) toasts.error('Цвет не сохранился', r.message);
    colorOpen = false;
  }

  /* Опыт: откуда он берётся */
  let xpOpen = $state(false);
  let achFilter = $state<'all' | 'done' | 'todo'>('all');

  /* Фон шапки без своего баннера — сцена из образа Мастерской */
  let file = $state<CatalogFile | null>(null);
  void import('$lib/workshop/catalog.json').then((m) => (file = m.default as unknown as CatalogFile));
  const byKey = $derived(new Map((file ? buildItems(file, null, 0) : []).map((i) => [i.key, i])));
  const look = $derived.by((): Look => {
    try {
      const raw = JSON.parse(localStorage.getItem('vorda.workshop.look') ?? 'null');
      return (file && normalizeLook(raw, (k) => byKey.has(k))) || DEFAULT_LOOK;
    } catch {
      return DEFAULT_LOOK;
    }
  });
  const sceneM = $derived(byKey.get('scene:' + look.scene)?.m ?? 'studio');
  // кадр живой сцены фона (lib/backgrounds); градиент — пока кадр готовится
  let sceneArt = $state<string | null>(null);
  $effect(() => {
    const id = sceneForWorkshop(sceneM).id;
    let alive = true;
    void sceneStill(id, 1200, 300).then((u) => alive && (sceneArt = u || null));
    return () => {
      alive = false;
    };
  });
  const scene = $derived(sceneArt ? `center / cover no-repeat url("${sceneArt}")` : (SCENES[sceneM] ?? SCENES.studio));
  /* Баннер */
  let bannerOpen = $state(false);
  let shareOpen = $state(false);
  function bannerSet(url: string | null) {
    if (p) p = { ...p, bannerUrl: url };
    bannerOpen = false;
  }
  /* Значки */
  const badges = $derived(p ? badgeList(p, true) : []);
  const badgesGot = $derived(badges.filter((b) => b.got).length);
  const shelf = $derived(p ? showcaseOf(p) : []);
  let badgesOpen = $state(false);

  /* Уровень */
  const xp = $derived(p ? xpOf(p.achievements, p.playtime, p.streak.best) : 0);
  const lv = $derived(levelOf(xp));
  const hoursTotal = $derived(p ? p.playtime.reduce((s, x) => s + x.seconds, 0) : 0);
  const maxSeconds = $derived(p ? Math.max(1, ...p.playtime.map((x) => x.seconds)) : 1);
  const doneAch = $derived(p ? p.achievements.filter((a) => a.done).length : 0);

  /* Аватар */
  const AVATARS: { id: AvatarId; label: string }[] = [
    { id: 'traveler', label: 'Путник' },
    { id: 'knight', label: 'Рыцарь' },
    { id: 'mage', label: 'Маг' },
    { id: 'fox', label: 'Лиса' },
    { id: 'creeper', label: 'Крипер' },
    { id: 'ender', label: 'Эндер' },
  ];
  let pickOpen = $state(false);
  let editOpen = $state(false);
  async function setPreset(a: AvatarId) {
    await call('profile_set_avatar', { avatar: a });
    if (p?.avatarUrl) await call('profile_avatar_remove');
    if (app.account) app.account = { ...app.account, avatar: a };
    if (p) p = { ...p, avatar: a, avatarUrl: null };
    me.set(a, null);
    pickOpen = false;
    sfx('select');
  }
  function uploaded(url: string) {
    if (p) p = { ...p, avatarUrl: url };
    me.set(p?.avatar ?? me.avatar, url);
    editOpen = false;
    pickOpen = false;
  }

  /* О себе */
  let editingAbout = $state(false);
  let about = $state('');
  async function saveAbout() {
    const r = await call('profile_update', { about });
    if (r.ok) {
      if (p) p = { ...p, about: about.trim() };
      editingAbout = false;
      toasts.ok('Сохранено');
    } else toasts.error('Не сохранилось', r.message);
  }

  /* Задания */
  async function claim(q: Quest) {
    const r = await call('quest_claim', { id: q.id });
    if (r.ok) {
      sfx('ready');
      toasts.ok(`+${r.reward ?? q.reward} бонусных вордов`, q.title);
      quests = await call('quests_board');
      void wallet.refresh();
    } else toasts.error('Награда не получена', r.message);
  }

  let walletOpen = $state(false);
  let walletTab = $state<'topup' | 'plus' | 'history' | 'promo'>('topup');
  const openWallet = (t: typeof walletTab) => ((walletTab = t), (walletOpen = true));

  // Цвет ника VORDA+: ровно палитра сайта (site/lib/badges.mjs, NICK_COLORS) — сайт хранит и отдаёт hex, другие значения отклоняет.
  // Раньше здесь были свои id (patina, copper…) — сайт отвечал «Выбери цвет из палитры».
  const NICK: [hex: string, name: string][] = [
    ['#8ff5ae', 'Мята'], ['#5ee2ff', 'Лёд'], ['#7aa2ff', 'Сапфир'], ['#c9a6ff', 'Аметист'],
    ['#ff8fcf', 'Роза'], ['#ff9b4a', 'Медь'], ['#ffcb45', 'Золото'], ['#ff5468', 'Рубин'],
  ];
  const nickHex = (c: string | null) => (c && /^#[0-9a-f]{6}$/i.test(c) ? c : undefined);
  const since = sinceText;
  const ACH_ICON: Record<string, IconName> = { friend: 'friends', invite: 'link', look: 'shirt', install: 'download', 'first-login': 'star', 'library-10': 'library', 'streak-7': 'fire', 'crash-doctor': 'wrench' };
  const BOSS: Record<string, string> = { dragon: 'Эндер-дракон', wither: 'Иссушитель', warden: 'Хранитель', elderGuardian: 'Древний страж' };
</script>

<div class="pf scroll">
  {#if err}
    <div class="card panel"><p class="muted">Профиль не загрузился: {err}</p><button class="btn fx" onclick={load}>Ещё раз</button></div>
  {:else if !p}
    <div class="hero skel" aria-busy="true"></div>
  {:else}
    <!-- ===== Шапка ===== -->
    <section class="hero" class:own={!!p.bannerUrl} style:background={p.bannerUrl ? `center / cover no-repeat url("${p.bannerUrl}")` : scene}>
      <div class="veil" aria-hidden="true"></div>
      <div class="me">
        <button class="ava fx" class:ember={p.streak.best >= 15} onclick={() => (pickOpen = true)} aria-label="Сменить аватар" title="Сменить аватар">
          <Avatar id={p.avatar} src={p.avatarUrl} size={112} />
        </button>
        <div class="who">
          <div class="nickrow">
            <h1 class="disp" style:color={nickHex(p.nickColor)}>{p.nick}</h1>
            {#if p.plus.active}<span class="plus" title="VORDA+ до {new Date(p.plus.endsAt ?? '').toLocaleDateString('ru-RU')}"><Icon name="crown" size={14} />VORDA+</span>{/if}
            <button class="ibtn tiny-c" title={p.plus.active ? 'Цвет ника' : 'Цветной ник — с VORDA+'} aria-label="Цвет ника" onclick={() => (p!.plus.active ? (colorOpen = !colorOpen) : openWallet('plus'))}><Icon name="palette" size={14} /></button>
          </div>
          {#if shelf.length}
            <button class="shelf" onclick={() => (badgesOpen = true)} aria-label="Значки">
              {#each shelf as b (b.def.id)}<span title={b.def.title}><Badge def={b.def} rarity={b.rarity} size={34} /></span>{/each}
            </button>
          {/if}
          {#if colorOpen}
            <div class="colors" role="radiogroup" aria-label="Цвет ника">
              <button class="sw none" role="radio" aria-checked={!p.nickColor} onclick={() => setColor(null)} title="Обычный">Aa</button>
              {#each NICK as [hex, name] (hex)}
                <button class="sw" role="radio" aria-checked={p.nickColor === hex} class:on={p.nickColor === hex} style:background={hex} onclick={() => setColor(hex)} title={name} aria-label={name}></button>
              {/each}
            </div>
          {/if}
          {#if editingAbout}
            <div class="about-ed">
              <input class="input" bind:value={about} maxlength="160" placeholder="О себе" aria-label="О себе" onkeydown={(e) => (e.key === 'Enter' ? saveAbout() : e.key === 'Escape' ? (e.stopPropagation(), (editingAbout = false)) : null)} />
              <span class="cnt mono" class:max={about.length >= 150}>{about.length}/160</span>
              <button class="btn sm primary fx" onclick={saveAbout}>Сохранить</button>
              <button class="btn sm ghost fx" onclick={() => (editingAbout = false)}>Отмена</button>
            </div>
          {:else}
            <button class="about" onclick={() => ((about = p!.about), (editingAbout = true))}>
              {p.about || 'О себе'}<Icon name="settings" size={12} />
            </button>
          {/if}
          <div class="lvl">
            <span class="ring" style:--p={lv.progress} aria-label="Уровень {lv.level}"><b>{lv.level}</b></span>
            <div>
              <b>{lv.rank}</b>
              <span class="muted">{lv.into} / {lv.need} опыта до {lv.level + 1} уровня{p.joinedAt ? ` · в VORDA с ${since(p.joinedAt)}` : ''}</span>
              <span class="xpbar"><i style:transform="scaleX({lv.progress})"></i></span>
              <button class="xpwhy" aria-expanded={xpOpen} onclick={() => (xpOpen = !xpOpen)}>Откуда опыт?</button>
              {#if xpOpen}
                <span class="xpsrc">
                  <span>Достижения: {doneAch} × {ACH_XP}</span>
                  <span>Часы в игре: {Math.min(2000, Math.floor(hoursTotal / 3600))} × 10</span>
                  <span>Мастерство в сборках: {p.playtime.reduce((n, g) => n + MASTERY.filter((m) => g.seconds / 3600 >= m.hours).length, 0)} × 150</span>
                  <span>Рекорд «Костра»: {p.streak.best} × 5</span>
                </span>
              {/if}
            </div>
          </div>
        </div>
      </div>
      <!-- Только смена фона: ворды и VORDA+ — в верхней панели (владелец 27.11) -->
      <span class="hero-tools">
        <button class="bg-edit" onclick={() => (shareOpen = true)} title="Поделиться профилем" aria-label="Поделиться профилем"><Icon name="share" size={18} tone="mono" /></button>
        <button class="bg-edit" onclick={() => (bannerOpen = true)} title="Сменить фон" aria-label="Сменить фон"><Icon name="image" size={18} tone="mono" /></button>
      </span>
    </section>

    <!-- ===== Цифры ===== -->
    <section class="stats">
      <div><Icon name="clock" size={18} /><b class="mono">{Math.floor(hoursTotal / 3600)}</b><span>{plural(Math.floor(hoursTotal / 3600), ['час', 'часа', 'часов'])} в игре</span></div>
      <div><Icon name="packs" size={18} /><b class="mono">{p.playtime.length}</b><span>{plural(p.playtime.length, ['сборка', 'сборки', 'сборок'])}</span></div>
      <div><Icon name="fire" size={18} /><b class="mono">{fire.days}</b><span>{plural(fire.days, ['день', 'дня', 'дней'])} «Костра» · рекорд {fire.best}</span></div>
      <div><Icon name="trophy" size={18} /><b class="mono">{doneAch}/{p.achievements.length}</b><span>достижений</span></div>
      <div><Icon name="friends" size={18} /><b class="mono">{p.friends.length}</b><span>{plural(p.friends.length, ['друг', 'друга', 'друзей'])}</span></div>
    </section>

    <div class="cols">
      <div class="col">
        <!-- Значки-награды (site/lib/profile-badges.mjs, рисунок — lib/profile/badges.ts) -->
        <section class="card panel">
          <header class="ch"><h2 class="lbl">Значки · {badgesGot} из {badges.length}</h2><button class="btn sm ghost fx" onclick={() => (badgesOpen = true)}>Все</button></header>
          <div class="badges">
            {#each badges as b (b.def.id)}
              {@const left = !b.got && b.need && b.have !== undefined && b.need > 1 ? b.need - b.have : 0}
              <button class="bdg" class:got={!!b.got} onclick={() => (badgesOpen = true)} title={b.got ? b.def.how + (b.got.at ? ' · ' + new Date(b.got.at).toLocaleDateString('ru-RU') : '') : b.soon ? 'Скоро' : b.def.how + (left > 0 ? ` · ещё ${left}` : '')}>
                <Badge def={b.def} got={!!b.got} rarity={b.rarity} size={44} />
                <span>{b.def.title}</span>
                {#if left > 0}<i class="pg" style:--p={(b.have ?? 0) / (b.need ?? 1)}></i>{/if}
              </button>
            {/each}
          </div>
        </section>

        <!-- История игр -->
        <section class="card panel">
          <header class="ch"><h2 class="lbl">История игр</h2></header>
          {#each p.playtime.slice(0, 8) as g (g.packId)}
            {@const m = mastery(g.seconds)}
            <div class="game">
              <span class="gi" class:has={!!m.tier}><Icon name={m.tier?.id === 'legend' ? 'crown' : m.tier ? 'trophy' : 'gamepad'} size={18} /></span>
              <span class="gt">
                <b>{g.packName}</b>
                <span class="muted">{hoursText(g.seconds)} · {agoText(g.lastAt)}{m.tier ? ` · ${m.tier.title}` : ''}{m.next ? ` · до «${m.next.title}» ${Math.ceil(m.toNext)} ч` : ''}</span>
                <span class="gbar"><i style:transform="scaleX({g.seconds / maxSeconds})"></i></span>
              </span>
            </div>
          {:else}
            <p class="muted">Пока пусто</p>
          {/each}
        </section>

        <!-- Музей построек (lib/museum, docs/features/museum.md) — сюрприз к 01.12: только в сборке с VITE_VORDA_MUSEUM=1,
             иначе условие сворачивается в false и код музея в бандл не попадает. -->
        {#if import.meta.env.VITE_VORDA_MUSEUM === '1'}
          {#await import('$lib/museum/MyMuseum.svelte') then m}<m.default />{/await}
        {/if}

        <!-- Достижения -->
        <section class="card panel">
          <header class="ch"><h2 class="lbl">Достижения · {doneAch} из {p.achievements.length}</h2>
            <span class="seg3" role="radiogroup" aria-label="Показать">
              {#each [['all', 'Все'], ['done', 'Получены'], ['todo', 'В пути']] as [id, label] (id)}<button role="radio" aria-checked={achFilter === id} class:on={achFilter === id} onclick={() => (achFilter = id as typeof achFilter)}>{label}</button>{/each}
            </span>
          </header>
          <div class="ach">
            {#each p.achievements.filter((a) => achFilter === 'all' || (achFilter === 'done') === a.done) as a (a.id)}
              <div class="a" class:done={a.done}>
                <span class="ai"><Icon name={a.done ? (ACH_ICON[a.id] ?? 'trophy') : 'lock'} size={18} /></span>
                <span class="at"><b>{a.title}</b><span>{a.text}</span>{#if !a.done && a.progress !== null}<span class="bar2"><i style:transform="scaleX({a.progress})"></i></span>{/if}</span>
              </div>
            {/each}
          </div>
        </section>

        <!-- Внутренний флаг (lib/clips/flag.ts): в публичной сборке блока нет совсем -->
        {#if loadMoments}
          {#await loadMoments() then m}<m.default />{/await}
        {/if}

        {#if p.passport}
          <section class="card panel">
            <header class="ch"><h2 class="lbl">Паспорт игрока</h2></header>
            <div class="pass">
              <div><b class="mono">{p.passport.hours}</b><span>часов в мирах</span></div>
              <div><b class="mono">{p.passport.km}</b><span>км пройдено</span></div>
              <div><b class="mono">{p.passport.mined.toLocaleString('ru-RU')}</b><span>блоков добыто</span></div>
              <div><b class="mono">{p.passport.mobKills.toLocaleString('ru-RU')}</b><span>мобов побеждено</span></div>
              <div><b class="mono">{p.passport.deaths}</b><span>{plural(p.passport.deaths, ['смерть', 'смерти', 'смертей'])}</span></div>
            </div>
            {#if p.passport.bosses.length}<div class="bosses">{#each p.passport.bosses as b (b)}<span class="tag warn"><Icon name="trophy" size={12} />{BOSS[b] ?? b}</span>{/each}</div>{/if}
          </section>
        {/if}
      </div>

      <div class="col">
        <!-- Костёр -->
        <Campfire s={fire} rewards={file?.streak ?? []} still={!perf.rich} />

        <!-- Задания недели -->
        {#if quests.length}
          <section class="card panel">
            <header class="ch"><h2 class="lbl">Задания недели</h2><span class="mono small muted">{quests.filter((q) => q.claimed || q.progress >= q.goal).length}/{quests.length}</span></header>
            <QuestTiles {quests} onclaim={claim} />
          </section>
        {/if}

        <!-- Ворды -->
        <VordsCard onopen={openWallet} />

        <!-- Друзья -->
        <section class="card panel">
          <header class="ch"><h2 class="lbl">Друзья · {p.friends.length}</h2><button class="btn sm ghost fx" onclick={() => go({ name: 'friends' })}>Все</button></header>
          {#each friendRows.slice(0, 8) as f (f.id)}
            <div class="frow">
              <button class="fwho" onclick={() => (friendOpen = { id: f.id, nick: f.nick })} title="Открыть профиль">
                <span class="fav"><Avatar id={f.avatar} src={f.avatarUrl ?? null} size={36} /><i class="pres p-{f.presence}"></i></span>
                <span class="fname"><b>{f.nick}</b><span class="muted">{f.activity ?? PRES[f.presence]}{f.presence === 'offline' && f.lastSeen ? ' · ' + agoText(f.lastSeen) : ''}</span></span>
              </button>
              <button class="ibtn wood" class:done={woodGiven.has(f.id)} disabled={woodGiven.has(f.id)} title={woodGiven.has(f.id) ? 'Полено уже подкинуто' : 'Подкинуть полено'} aria-label="Подкинуть полено: {f.nick}" onclick={() => wood(f.id, f.nick)}><Icon name="fire" size={16} /></button>
            </div>
          {:else}
            <p class="muted">Друзей пока нет</p>
          {/each}
          {#if friendRows.length > 8}<button class="btn sm ghost fx" onclick={() => go({ name: 'friends' })}>Ещё {friendRows.length - 8}</button>{/if}
        </section>
      </div>
    </div>
  {/if}
</div>

{#if pickOpen && p}
  <Dialog title="Аватар" width={520} onclose={() => (pickOpen = false)}>
    <div class="pick">
      <button class="upl fx" data-autofocus onclick={() => (editOpen = true)}>
        <span class="ic"><Icon name="upload" size={22} tone="mono" /></span>
        <b>Загрузить свою картинку</b>
      </button>
      <div class="lbl">Готовые</div>
      <div class="avs" role="radiogroup" aria-label="Готовые аватары">
        {#each AVATARS as a (a.id)}
          {@const on = !p.avatarUrl && p.avatar === a.id}
          <button class="av fx" role="radio" aria-checked={on} class:on onclick={() => setPreset(a.id)}>
            <Avatar id={a.id} size={56} /><span>{a.label}</span>
          </button>
        {/each}
      </div>
      {#if p.avatarUrl}<button class="btn sm ghost fx" onclick={() => setPreset(p!.avatar)}><Icon name="trash" size={14} />Убрать свою картинку</button>{/if}
    </div>
  </Dialog>
{/if}
{#if friendOpen}
  <FriendSheet id={friendOpen.id} nick={friendOpen.nick} woodGiven={woodGiven.has(friendOpen.id)} onwood={() => friendOpen && markWood(friendOpen.id)} onclose={() => (friendOpen = null)} />
{/if}
{#if badgesOpen && p}
  <BadgesSheet rows={badges} showcase={p.showcase ?? []} onclose={() => (badgesOpen = false)} onshowcase={(ids) => p && (p = { ...p, showcase: ids })} />
{/if}
{#if shareOpen && p}
  <ShareProfile nick={p.nick} onclose={() => (shareOpen = false)} />
{/if}
{#if bannerOpen && p}
  <BannerEditor current={p.bannerUrl} onclose={() => (bannerOpen = false)} ondone={bannerSet} />
{/if}
{#if editOpen}
  <AvatarEditor onclose={() => (editOpen = false)} ondone={uploaded} />
{/if}
{#if walletOpen}
  <WalletSheet bind:tab={walletTab} onclose={() => (walletOpen = false)} />
{/if}

<style>
  .pf {
    height: 100%;
    padding: 8px 32px 48px 40px;
    display: grid;
    align-content: start;
    gap: 16px;
  }
  .hero {
    position: relative;
    min-height: 280px;
    border-radius: 24px;
    overflow: hidden;
    display: grid;
    grid-template-columns: 1fr auto;
    align-items: end;
    padding: 28px 28px 22px;
    border: 1px solid var(--line-2);
    animation: up var(--t-panel) var(--ease-in) both;
  }
  .hero.skel {
    background: var(--fill);
    animation: pulse 1.4s ease-in-out infinite;
  }
  .veil {
    position: absolute;
    inset: 0;
    background: linear-gradient(90deg, rgba(6, 7, 10, 0.92) 0%, rgba(6, 7, 10, 0.7) 45%, rgba(6, 7, 10, 0.1) 100%);
  }
  .me {
    position: relative;
    display: flex;
    gap: 22px;
    align-items: center;
  }
  .ava {
    position: relative;
    width: 112px;
    height: 112px;
    border-radius: 50%;
    padding: 0;
    overflow: visible;
    flex: none;
  }
  .ava :global(.av),
  .ava :global(.av img) {
    width: 112px;
    height: 112px;
    border-radius: 50% !important;
    box-shadow: 0 0 0 3px rgba(255, 255, 255, 0.85), 0 14px 40px rgba(0, 0, 0, 0.5);
    object-fit: cover;
  }
  .ava.ember :global(.av) {
    box-shadow: 0 0 0 3px #ff9a4c, 0 0 26px rgba(255, 120, 50, 0.6);
  }
  .ava:hover :global(.av) {
    filter: brightness(1.08);
  }
  .who {
    display: grid;
    gap: 8px;
    min-width: 0;
  }
  .nickrow {
    display: flex;
    gap: 10px;
    align-items: center;
  }
  h1 {
    font-size: 34px;
    font-weight: 800;
    text-shadow: 0 2px 20px rgba(0, 0, 0, 0.5);
  }
  .plus {
    display: inline-flex;
    gap: 4px;
    align-items: center;
    padding: 4px 10px;
    border-radius: 99px;
    font-size: 12px;
    font-weight: 800;
    color: #1b1206;
    background: linear-gradient(140deg, #ffe08a, #ffb84d);
  }
  .about {
    display: inline-flex;
    gap: 6px;
    align-items: center;
    justify-self: start;
    color: var(--ink-2);
    font-size: 14px;
    text-align: left;
  }
  .about :global(svg) {
    opacity: 0;
    transition: opacity var(--t-el);
  }
  .about:hover :global(svg) {
    opacity: 0.7;
  }
  .about-ed {
    display: flex;
    gap: 6px;
  }
  .about-ed .input {
    width: 340px;
  }
  .lvl {
    display: flex;
    gap: 12px;
    align-items: center;
    margin-top: 4px;
  }
  .lvl > div {
    display: grid;
    gap: 3px;
    font-size: 13px;
  }
  .ring {
    display: grid;
    place-items: center;
    width: 52px;
    height: 52px;
    border-radius: 50%;
    background: conic-gradient(var(--ac) calc(var(--p) * 360deg), rgba(255, 255, 255, 0.12) 0);
    position: relative;
  }
  .ring::before {
    content: '';
    position: absolute;
    inset: 5px;
    border-radius: 50%;
    background: var(--bg-2);
  }
  .ring b {
    position: relative;
    font-family: var(--f-disp);
    font-size: 18px;
  }
  .xpbar,
  .gbar,
  .bar2 {
    display: block;
    height: 5px;
    border-radius: 3px;
    background: var(--fill-2);
    overflow: hidden;
  }
  .xpbar {
    width: 260px;
  }
  .xpbar i,
  .gbar i,
  .bar2 i {
    display: block;
    height: 100%;
    background: var(--ac);
    transform-origin: left;
  }
  .hero.own .veil {
    background: linear-gradient(90deg, rgba(6, 7, 10, 0.82) 0%, rgba(6, 7, 10, 0.45) 50%, rgba(6, 7, 10, 0) 100%);
  }
  .badges {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(84px, 1fr));
    gap: 6px;
  }
  .bdg {
    display: grid;
    justify-items: center;
    gap: 6px;
    padding: 10px 4px 8px;
    border-radius: var(--r2);
    font-size: 11.5px;
    font-weight: 700;
    text-align: center;
    color: var(--ink-4);
    transition: background var(--t-el);
  }
  .bdg.got {
    color: var(--ink-2);
  }
  .bdg:hover {
    background: var(--fill);
  }
  .bdg :global(.bd) {
    transition: transform var(--t-el) var(--ease);
  }
  .bdg.got:hover :global(.bd) {
    transform: translateY(-2px);
  }
  .pg {
    width: 70%;
    height: 3px;
    border-radius: 2px;
    background: linear-gradient(90deg, var(--ac) calc(var(--p) * 100%), var(--fill-2) 0);
  }
  .shelf {
    display: flex;
    gap: 6px;
    justify-self: start;
    padding: 4px 6px;
    border-radius: 12px;
    background: rgba(8, 9, 13, 0.45);
  }
  .shelf:hover {
    background: rgba(8, 9, 13, 0.65);
  }
  /* смена фона — прозрачная иконка без плашки, ярче при наведении */
  .hero-tools {
    position: absolute;
    right: 16px;
    top: 14px;
    display: flex;
    gap: 4px;
  }
  .bg-edit {
    display: grid;
    place-items: center;
    width: 34px;
    height: 34px;
    border-radius: 10px;
    color: #fff;
    opacity: 0.45;
    filter: drop-shadow(0 1px 3px rgba(0, 0, 0, 0.6));
    transition: opacity var(--t-el), background var(--t-el);
  }
  .bg-edit:hover,
  .bg-edit:focus-visible {
    opacity: 1;
    background: rgba(8, 9, 13, 0.35);
  }
  .stats {
    display: grid;
    grid-template-columns: repeat(5, 1fr);
    gap: 10px;
  }
  .stats div {
    display: grid;
    grid-template-columns: auto 1fr;
    align-items: center;
    gap: 2px 10px;
    padding: 14px 16px;
    border-radius: var(--r2);
    background: rgba(14, 15, 21, 0.85);
    border: 1px solid var(--line);
  }
  .stats :global(svg) {
    grid-row: span 2;
    color: var(--ac);
  }
  .stats b {
    font-size: 20px;
  }
  .stats span {
    font-size: 12px;
    color: var(--ink-3);
  }
  .cols {
    display: grid;
    grid-template-columns: 1.35fr 1fr;
    gap: 16px;
    align-items: start;
  }
  .col {
    display: grid;
    gap: 16px;
  }
  .card {
    padding: 18px;
    display: grid;
    gap: 12px;
    animation: up var(--t-panel) var(--ease-in) both;
  }
  .ch {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
  }
  .small {
    font-size: 12px;
  }
  .game {
    display: flex;
    gap: 12px;
    align-items: center;
  }
  .gi {
    display: grid;
    place-items: center;
    width: 40px;
    height: 40px;
    border-radius: 12px;
    background: var(--fill);
    color: var(--ink-3);
    flex: none;
  }
  .gi.has {
    background: var(--warn-soft);
    color: var(--warn);
  }
  .gt {
    flex: 1;
    display: grid;
    gap: 3px;
    font-size: 13px;
    min-width: 0;
  }
  .gt b {
    font-family: var(--f-text);
    font-size: 14px;
  }
  .gt .muted {
    font-size: 12px;
  }
  .ach {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(220px, 1fr));
    gap: 8px;
  }
  .a {
    display: flex;
    gap: 10px;
    padding: 10px;
    border-radius: var(--r2);
    background: rgba(255, 255, 255, 0.035);
    opacity: 0.7;
  }
  .a.done {
    opacity: 1;
  }
  .ai {
    display: grid;
    place-items: center;
    width: 36px;
    height: 36px;
    border-radius: 10px;
    background: var(--fill);
    color: var(--ink-3);
    flex: none;
  }
  .done .ai {
    background: var(--warn-soft);
    color: var(--warn);
  }
  .at {
    flex: 1;
    display: grid;
    gap: 3px;
    font-size: 13px;
  }
  .at > span {
    font-size: 11.5px;
    color: var(--ink-3);
  }
  .pass {
    display: grid;
    grid-template-columns: repeat(5, 1fr);
    gap: 8px;
  }
  .pass div {
    display: grid;
    gap: 2px;
    padding: 10px;
    border-radius: var(--r2);
    background: var(--fill);
  }
  .pass b {
    font-size: 18px;
  }
  .pass span {
    font-size: 11px;
    color: var(--ink-3);
  }
  .bosses {
    display: flex;
    gap: 6px;
    flex-wrap: wrap;
  }
  .big {
    font-size: 22px;
  }
  .cnt {
    align-self: center;
    font-size: 11px;
    color: var(--ink-4);
  }
  .cnt.max {
    color: var(--warn);
  }
  .tiny-c {
    width: 28px;
    height: 28px;
    color: var(--ink-3);
  }
  .colors {
    display: flex;
    gap: 6px;
    align-items: center;
  }
  .sw {
    width: 24px;
    height: 24px;
    border-radius: 50%;
    box-shadow: 0 0 0 2px rgba(0, 0, 0, 0.4);
  }
  .sw.on {
    box-shadow: 0 0 0 2px #fff;
  }
  .sw.none {
    width: auto;
    padding: 0 8px;
    border-radius: 12px;
    font-size: 11px;
    font-weight: 800;
    background: var(--fill-2);
  }
  .xpwhy {
    justify-self: start;
    font-size: 11.5px;
    color: var(--ac);
    text-decoration: underline dotted;
  }
  .xpsrc {
    display: grid;
    gap: 2px;
    font-size: 11.5px;
    color: var(--ink-3);
  }
  .seg3 {
    display: inline-flex;
    padding: 2px;
    border-radius: 10px;
    background: var(--fill);
  }
  .seg3 button {
    padding: 4px 10px;
    border-radius: 8px;
    font-size: 12px;
    font-weight: 700;
    color: var(--ink-3);
  }
  .seg3 button.on {
    background: var(--ac-soft);
    color: var(--ac);
  }
  .frow {
    display: flex;
    gap: 8px;
    align-items: center;
  }
  .fwho {
    flex: 1;
    display: flex;
    gap: 10px;
    align-items: center;
    min-width: 0;
    padding: 4px;
    border-radius: var(--r2);
    text-align: left;
  }
  .fwho:hover {
    background: var(--fill);
  }
  .fav {
    position: relative;
    flex: none;
  }
  .pres {
    position: absolute;
    right: -2px;
    bottom: -2px;
    width: 12px;
    height: 12px;
    border-radius: 50%;
    border: 2px solid var(--bg-2);
    background: var(--ink-4);
  }
  .p-online {
    background: var(--ok);
  }
  .p-playing {
    background: var(--ac);
  }
  .p-away {
    background: var(--warn);
  }
  .fname {
    display: grid;
    min-width: 0;
    font-size: 13px;
  }
  .fname > span {
    font-size: 11.5px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .wood {
    color: #ffb36b;
  }
  .wood.done {
    color: var(--ink-4);
  }
  @media (max-width: 1180px) {
    .cols {
      grid-template-columns: 1fr;
    }
    .stats {
      grid-template-columns: repeat(auto-fit, minmax(170px, 1fr));
    }
  }
  .pick {
    display: grid;
    gap: 12px;
  }
  .upl {
    display: flex;
    gap: 12px;
    align-items: center;
    padding: 14px;
    border-radius: var(--r2);
    background: var(--ac-soft);
    border: 1px solid var(--ac-line);
    text-align: left;
  }
  .ic {
    display: grid;
    place-items: center;
    width: 44px;
    height: 44px;
    border-radius: 12px;
    background: var(--ac);
    color: var(--ac-ink);
  }
  .avs {
    display: grid;
    grid-template-columns: repeat(6, 1fr);
    gap: 8px;
  }
  .av {
    display: grid;
    justify-items: center;
    gap: 6px;
    padding: 10px 4px;
    border-radius: var(--r2);
    font-size: 12px;
    font-weight: 700;
    color: var(--ink-3);
    background: rgba(255, 255, 255, 0.03);
  }
  .av.on {
    background: var(--ac-soft);
    color: var(--ac);
    box-shadow: inset 0 0 0 2px var(--ac);
  }
</style>
