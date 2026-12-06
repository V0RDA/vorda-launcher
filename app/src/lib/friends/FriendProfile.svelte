<script lang="ts">
  // Профиль друга в лаунчере (06.12, концепт docs/concepts-06-12/friends-cards.html): слева — скин в 3D с надетыми вещами
  // (манекен Мастерской, грузится только здесь; без WebGL — объёмная голова), статус, уровень Тропы, действия.
  // Справа — сводка, «Надето сейчас», значки, любимые сборки, испытания против твоих, «Вместе» и стена.
  // Свой профиль открывается так же: «так тебя видят друзья».
  import type { Component } from 'svelte';
  import Icon from '../icons/Icon.svelte';
  import type { IconName } from '../icons/icons';
  import { call, type Friend, type FriendProfile } from '../bridge';
  import { relTime } from '../logic/text';
  import { go } from '../state/router.svelte';
  import { perf } from '../state/perf.svelte';
  import Badge from '../profile/Badge.svelte';
  import { BADGES } from '../profile/badges';
  import { friendsHub } from './hub.svelte';
  import { activityText, packOf } from './list';
  import { skinUrlFor } from './skin';
  import type { FriendWear } from './friendWear';
  import Head3D from './Head3D.svelte';
  import Wall from './Wall.svelte';

  let {
    id,
    friend = null,
    onclose,
    onask,
    onplay,
    onparty,
    onchat,
    ongift,
    onmenu,
  }: {
    id: string;
    /** присутствие друга из списка (в игре, в сети…); для своего профиля — null */
    friend?: Friend | null;
    onclose: () => void;
    onask: (f: Friend) => void;
    onplay: (f: Friend) => void;
    onparty: (f: Friend) => void;
    onchat: (f: Friend) => void;
    ongift: (f: Friend) => void;
    onmenu: (f: Friend, el: HTMLElement) => void;
  } = $props();

  let p = $state<FriendProfile | null>(null);
  let err = $state<string | null>(null);
  $effect(() => {
    const want = id;
    p = null;
    err = null;
    void call('friend_profile', { id: want })
      .then((r) => want === id && (p = r))
      .catch((e) => (err = (e as Error).message || 'Профиль не загрузился.'));
  });
  // Esc — назад к друзьям (раньше общего «назад» лаунчера)
  $effect(() => {
    const k = (e: KeyboardEvent) => {
      if (e.key !== 'Escape' || (e.target as HTMLElement)?.closest?.('textarea,input')) return;
      e.stopPropagation();
      e.preventDefault();
      onclose();
    };
    window.addEventListener('keydown', k, true);
    return () => window.removeEventListener('keydown', k, true);
  });

  const skin = $derived(skinUrlFor({ playingAs: friend?.playingAs ?? (p?.user.mcName && p.user.mcType ? { kind: p.user.mcType === 'microsoft' ? 'microsoft' : p.user.mcType === 'elyby' ? 'elyby' : 'vorda', name: p.user.mcName } : null), mock: p?.skin }));
  // манекен Мастерской: модуль и образ — только когда профиль открыт; на слабом ПК — без анимации и эффектов (как на главной)
  let Man = $state.raw<Component<Record<string, unknown>> | null>(null);
  let wear = $state.raw<FriendWear | null>(null);
  let move = $state<{ id: string; sub: string } | null>(null);
  $effect(() => {
    if (!p) return;
    const worn = p.worn, s = skin;
    let live = true;
    void Promise.all([import('../workshop/gl/GlMannequin.svelte'), import('./friendWear')])
      .then(async ([m, fw]) => {
        const w = await fw.friendWear(worn, s);
        if (!live) return;
        Man = m.default as unknown as Component<Record<string, unknown>>;
        wear = w;
      })
      .catch(() => {});
    return () => (live = false);
  });
  let moveTimer = 0;
  function emote() {
    if (!wear?.emote) return;
    move = wear.emote;
    clearTimeout(moveTimer);
    moveTimer = window.setTimeout(() => (move = null), 4000);
  }

  const SLOT_ICON: Record<string, IconName> = { cape: 'cape', wings: 'wings', pet: 'pet', aura: 'aura', hat: 'hat', hair: 'hat', face: 'user', ears: 'hat', body: 'shirt', emote: 'dance', dance: 'dance', graffiti: 'palette' };
  const SLOT_NAME: Record<string, string> = { cape: 'плащ', wings: 'крылья', pet: 'питомец', aura: 'аура', hat: 'головной убор', hair: 'причёска', face: 'лицо', ears: 'уши', body: 'одежда', emote: 'эмоция', dance: 'танец', graffiti: 'граффити' };
  const RARITY: Record<string, { name: string; color: string }> = { mythic: { name: 'Мифическая', color: '#ff6b9a' }, legendary: { name: 'Легендарная', color: '#ffb84d' }, epic: { name: 'Эпическая', color: '#b98cff' }, rare: { name: 'Редкая', color: '#5bb8ff' }, uncommon: { name: 'Необычная', color: '#6be0a0' }, common: { name: 'Обычная', color: '#c9ced8' } };
  const fmt = (ms: number | null) => {
    if (ms == null) return '—';
    const t = ms / 1000;
    return `${Math.floor(t / 60)}:${(t % 60).toFixed(1).padStart(4, '0').replace('.', ',')}`;
  };
  const shown = $derived(
    p
      ? [...p.badges.showcase.map((b) => p!.badges.items.find((x) => x.id === b) ?? { id: b, rarity: 'common' }), ...p.badges.items.filter((x) => !p!.badges.showcase.includes(x.id))]
          .map((b) => ({ ...b, def: BADGES.find((d) => d.id === b.id) }))
          .filter((b) => b.def)
          .slice(0, 8)
      : [],
  );
  const maxH = $derived(Math.max(1, ...(p?.packs.map((x) => x.hours) ?? [1])));
  const fav = $derived(friendsHub.favs.has(id));
  const asked = $derived(friendsHub.askedRecently(id));
  const status = $derived(!friend ? null : friend.presence === 'playing' ? `В игре · ${packOf(friend)}` : friend.presence === 'offline' ? (friend.lastSeen ? `Был ${relTime(friend.lastSeen)}` : 'Не в сети') : activityText(friend));
  let moreBtn = $state<HTMLButtonElement | null>(null);
</script>

<div class="prof">
  <aside class="pl">
    <button class="back fx tight" onclick={onclose}><Icon name="back" size={15} />Друзья</button>
    <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
    <div class="stage" onclick={emote} title={wear?.emote ? 'Нажми — покажет танец' : undefined}>
      {#if Man && wear}
        <Man skin={wear.skin} px={8} yaw={-24} items={wear.items} models={wear.models} cape={wear.cape} capeItem={wear.capeItem} {move} still={!perf.rich || !perf.motion} fx={perf.rich} label="Персонаж {p?.user.nick ?? ''} в образе из Мастерской" />
      {:else}
        <span class="h3w"><Head3D {skin} size={120} /></span>
      {/if}
    </div>
    {#if p}
      <div class="pn">
        <h1>{p.user.nick}</h1>
        <div class="mc">{p.self ? 'Это ты · так тебя видят друзья' : p.user.mcName ? `В Minecraft — ${p.user.mcName}` : `В VORDA с ${p.user.since ? new Date(p.user.since).getFullYear() : '—'} года`}</div>
        {#if status}<span class="pst {friend?.presence}"><span class="dot"></span>{status}</span>{/if}
      </div>
      {#if p.level}
        <div class="trail">
          <div class="tr"><span class="lbl lv">Тропа сезона «{p.level.season}»</span><span class="grow"></span><b class="mono">ур. {p.level.level}</b><span class="mono dim">/{p.level.levels}</span></div>
          <div class="bar" style:--p="{Math.min(100, (p.level.level / p.level.levels) * 100)}%"><i></i></div>
        </div>
      {/if}
      <div class="acts">
        {#if p.self}
          <button class="btn sm glass fx tight wide" onclick={() => go({ name: 'workshop' })}><Icon name="cape" size={15} />Изменить образ в Мастерской</button>
          <button class="btn sm ghost fx tight wide" onclick={() => go({ name: 'profile' })}><Icon name="user" size={15} />Профиль и витрина значков</button>
        {:else if friend}
          {#if friend.presence === 'playing'}
            <button class="btn sm primary fx tight wide" disabled={asked} onclick={() => onask(friend)} title="Зайти к другу можно только по его приглашению">{#if asked}<Icon name="check" size={15} />Попросили приглашение{:else}<Icon name="send" size={15} />Попросить приглашение{/if}</button>
          {:else if friend.presence !== 'offline'}
            <button class="btn sm primary fx tight wide" onclick={() => onplay(friend)}><Icon name="play" size={15} />Играть со мной</button>
          {/if}
          <button class="btn sm glass fx tight" onclick={() => onchat(friend)}><Icon name="message" size={15} />Написать</button>
          <button class="btn sm glass fx tight" onclick={() => onparty(friend)}><Icon name="party" size={15} />В пати</button>
          <button class="btn sm ghost fx tight" onclick={() => ongift(friend)}><Icon name="gift" size={15} />Подарить</button>
          <button class="btn sm ghost fx tight" onclick={() => friendsHub.toggleFav(friend.id)}><Icon name="star" size={15} />{fav ? 'Из избранных' : 'В избранные'}</button>
          <button class="btn sm ghost fx tight wide" bind:this={moreBtn} onclick={() => moreBtn && onmenu(friend, moreBtn)}><Icon name="more" size={15} />Группы, жалоба, удалить</button>
        {/if}
      </div>
    {:else if err}
      <p class="err">{err}</p>
    {/if}
  </aside>

  <section class="pr scroll">
    {#if p}
      <div class="main">
        <div class="box stats">
          <div><b class="mono">{Math.round(p.totalHours)} ч</b><span>в игре</span></div>
          <div><b class="mono">{p.badges.items.length}</b><span>значков</span></div>
          <div><b class="mono">{p.challengesDone}</b><span>испытаний пройдено</span></div>
          <div>{#if p.together}<b class="mono">{p.together.games}</b><span>игр вместе с тобой</span>{:else}<b class="mono">{p.owned ?? '—'}</b><span>вещей в Мастерской</span>{/if}</div>
        </div>
        <div class="box">
          <h3>Надето сейчас<small class="mono">{p.worn.length}</small>{#if p.owned != null}<span class="a">всё из Мастерской · {p.owned}</span>{/if}</h3>
          {#if p.worn.length}
            <div class="items">
              {#each p.worn as w (w.slot + w.id)}
                {@const r = RARITY[w.rarity] ?? RARITY.common}
                <div class="it" style:--rc={r.color}><span class="ic2"><Icon name={SLOT_ICON[w.slot] ?? 'sparkles'} size={20} /></span><b>{w.name}</b><small>{r.name} · {SLOT_NAME[w.slot] ?? 'вещь'}</small></div>
              {/each}
            </div>
          {:else}
            <p class="none">{p.self ? 'Пока ничего не надето — загляни в Мастерскую.' : 'Ничего не надето — классический скин.'}</p>
          {/if}
        </div>
        {#if shown.length}
          <div class="box">
            <h3>Значки<small>витрина</small></h3>
            <div class="badges">{#each shown as b (b.id)}<span class="bdg" title={b.def!.how}><Badge def={b.def!} size={28} rarity={b.rarity as 'common'} />{b.def!.title}</span>{/each}</div>
          </div>
        {/if}
        {#if p.packs.length}
          <div class="box">
            <h3>Любимые сборки</h3>
            <div class="packs">
              {#each p.packs as k (k.id)}
                <div class="pk"><span class="pki"><Icon name="cube" size={18} /></span><div><b>{k.name}</b><div class="hb" style:--p="{(k.hours / maxH) * 100}%"><i></i></div></div><span class="h mono">{Math.round(k.hours)} ч</span></div>
              {/each}
            </div>
          </div>
        {/if}
        {#if p.challenges.length}
          <div class="box">
            <h3>Испытания<small>лучшие результаты</small></h3>
            <div class="trials">
              {#each p.challenges as c (c.id)}
                <div class="tri"><span class="tro"><Icon name="trophy" size={16} /></span><span class="tn">{c.title}</span><span class="t mono">{c.rank === 'time' ? fmt(c.timeMs) : (c.score ?? '—')}</span>{#if !p.self}<span class="me mono">ты {c.me ? (c.rank === 'time' ? fmt(c.me.timeMs) : (c.me.score ?? '—')) : 'ещё нет'}</span>{/if}</div>
              {/each}
            </div>
          </div>
        {/if}
        {#if p.together && p.together.games}
          <div class="box tog">
            <Icon name="friends" size={22} />
            <div><b>{p.together.games} {p.together.games % 10 === 1 && p.together.games % 100 !== 11 ? 'игра' : p.together.games % 10 >= 2 && p.together.games % 10 <= 4 && (p.together.games % 100 < 12 || p.together.games % 100 > 14) ? 'игры' : 'игр'} вместе</b>{#if p.together.last} · последний раз {relTime(p.together.last)}{p.together.pack ? ` в «${p.together.pack}»` : ''}{/if}<small>по приглашениям VORDA</small></div>
          </div>
        {/if}
      </div>
      <Wall nick={p.user.nick} self={p.self} />
    {:else if !err}
      <div class="main">{#each [0, 1, 2] as k (k)}<div class="box sk" style:height="{[84, 150, 120][k]}px"></div>{/each}</div>
    {/if}
  </section>
</div>

<style>
  .prof {
    flex: 1;
    min-height: 0;
    display: grid;
    grid-template-columns: 380px minmax(0, 1fr);
    background: radial-gradient(900px 500px at 10% 0%, rgba(107, 224, 196, 0.06), transparent 60%);
    border-top: 1px solid var(--line);
    animation: pin var(--t-panel, 0.32s) var(--ease-in, ease-out) both;
  }
  @keyframes pin {
    from {
      opacity: 0;
      transform: translateY(6px);
    }
  }
  .pl {
    display: flex;
    flex-direction: column;
    align-items: center;
    min-height: 0;
    overflow-y: auto;
    padding: 12px 24px 20px;
    border-right: 1px solid var(--line);
  }
  .back {
    align-self: flex-start;
    display: inline-flex;
    align-items: center;
    gap: 6px;
    height: 30px;
    padding: 0 8px;
    margin-left: -8px;
    border: 0;
    border-radius: 8px;
    background: none;
    color: var(--ink-3);
    font: inherit;
    font-size: 13px;
    font-weight: 700;
    cursor: pointer;
  }
  .back:hover {
    background: var(--fill);
    color: var(--ink);
  }
  .stage {
    position: relative;
    display: grid;
    place-items: center;
    width: 100%;
    height: 320px;
    flex: none;
  }
  .stage::after {
    content: '';
    position: absolute;
    bottom: 14px;
    left: 50%;
    width: 150px;
    height: 22px;
    margin-left: -75px;
    border-radius: 50%;
    background: radial-gradient(closest-side, rgba(0, 0, 0, 0.6), transparent);
    pointer-events: none;
  }
  .stage > :global(*) {
    max-height: 100%;
  }
  .h3w {
    display: grid;
    place-items: center;
    height: 100%;
  }
  .pn {
    text-align: center;
  }
  .pn h1 {
    font: 700 24px/1.1 var(--f-disp);
    letter-spacing: -0.02em;
  }
  .mc {
    margin-top: 4px;
    font-size: 12.5px;
    color: var(--ink-3);
  }
  .pst {
    display: inline-flex;
    align-items: center;
    gap: 7px;
    height: 28px;
    margin-top: 10px;
    padding: 0 11px;
    border-radius: 99px;
    background: var(--fill);
    color: var(--ink-2);
    font-size: 12.5px;
    font-weight: 700;
  }
  .pst.playing,
  .pst.online {
    background: var(--ok-soft);
    color: var(--ok);
  }
  .pst.away {
    color: var(--warn);
  }
  .dot {
    width: 7px;
    height: 7px;
    border-radius: 50%;
    background: currentColor;
  }
  .trail {
    width: 100%;
    margin-top: 14px;
    padding: 12px 14px;
    border-radius: 14px;
    background: var(--fill);
  }
  .tr {
    display: flex;
    align-items: baseline;
    gap: 6px;
  }
  .lbl.lv {
    color: #ffb84d;
  }
  .grow {
    flex: 1;
  }
  .dim {
    color: var(--ink-4);
  }
  .bar {
    height: 8px;
    margin-top: 8px;
    border-radius: 99px;
    background: var(--fill-2);
    overflow: hidden;
  }
  .bar i {
    display: block;
    width: var(--p);
    height: 100%;
    border-radius: inherit;
    background: linear-gradient(90deg, var(--ac), #ffb84d);
  }
  .acts {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 8px;
    width: 100%;
    margin-top: 12px;
  }
  .acts .wide {
    grid-column: 1 / -1;
  }
  .acts .btn {
    height: 38px;
  }
  .err {
    margin-top: 20px;
    color: var(--ink-3);
  }
  .pr {
    min-width: 0;
    min-height: 0;
    overflow-y: auto;
    padding: 16px 24px 20px;
    display: grid;
    grid-template-columns: minmax(0, 1fr) minmax(300px, 380px);
    gap: 14px;
    align-items: start;
  }
  .main {
    display: grid;
    gap: 14px;
    min-width: 0;
  }
  .pr > :global(.wall) {
    position: sticky;
    top: 0;
    max-height: calc(100vh - 170px);
  }
  .box {
    padding: 14px 16px;
    border-radius: 16px;
    background: var(--bg-2);
    border: 1px solid var(--line);
  }
  .box.sk {
    background: var(--fill);
    animation: pulse 1.4s ease-in-out infinite;
  }
  @keyframes pulse {
    50% {
      opacity: 0.6;
    }
  }
  h3 {
    display: flex;
    align-items: baseline;
    gap: 8px;
    margin: 0 0 10px;
    font-size: 14px;
    font-weight: 750;
  }
  h3 small {
    color: var(--ink-4);
    font-size: 12px;
    font-weight: 600;
  }
  h3 .a {
    margin-left: auto;
    font-size: 12px;
    font-weight: 600;
    color: var(--ink-4);
  }
  .stats {
    display: grid;
    grid-template-columns: repeat(4, 1fr);
    gap: 8px;
  }
  .stats div {
    padding: 10px 12px;
    border-radius: 12px;
    background: var(--fill);
  }
  .stats b {
    display: block;
    font-size: 20px;
    line-height: 1.1;
  }
  .stats span {
    font-size: 12px;
    color: var(--ink-3);
  }
  .items {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(140px, 1fr));
    gap: 8px;
  }
  .it {
    display: flex;
    flex-direction: column;
    gap: 6px;
    padding: 10px;
    border-radius: 12px;
    background: color-mix(in srgb, var(--rc) 8%, var(--fill));
    box-shadow: inset 0 0 0 1px color-mix(in srgb, var(--rc) 25%, transparent);
  }
  .ic2 {
    display: grid;
    place-items: center;
    width: 36px;
    height: 36px;
    border-radius: 10px;
    color: var(--rc);
    background: color-mix(in srgb, var(--rc) 16%, transparent);
  }
  .it b {
    font-size: 13px;
    line-height: 1.2;
  }
  .it small {
    font-size: 11.5px;
    font-weight: 700;
    color: var(--rc);
  }
  .none {
    font-size: 13px;
    color: var(--ink-3);
  }
  .badges {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
  }
  .bdg {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    height: 38px;
    padding: 0 12px 0 5px;
    border-radius: 99px;
    background: var(--fill);
    font-size: 12.5px;
    font-weight: 700;
  }
  .packs {
    display: grid;
    gap: 10px;
  }
  .pk {
    display: grid;
    grid-template-columns: 36px minmax(0, 1fr) auto;
    gap: 10px;
    align-items: center;
  }
  .pki {
    display: grid;
    place-items: center;
    width: 36px;
    height: 36px;
    border-radius: 10px;
    background: var(--fill-2);
    color: var(--ok);
  }
  .pk b {
    font-size: 13.5px;
  }
  .hb {
    height: 5px;
    margin-top: 5px;
    border-radius: 99px;
    background: var(--fill-2);
    overflow: hidden;
  }
  .hb i {
    display: block;
    width: var(--p);
    height: 100%;
    border-radius: inherit;
    background: var(--ok);
  }
  .h {
    font-size: 13px;
    font-weight: 700;
    color: var(--ink-2);
  }
  .trials {
    display: grid;
    gap: 6px;
  }
  .tri {
    display: grid;
    grid-template-columns: 22px minmax(0, 1fr) auto auto;
    gap: 10px;
    align-items: center;
    padding: 7px 10px;
    border-radius: 10px;
    background: var(--fill);
    font-size: 13px;
  }
  .tro {
    color: #ffb84d;
  }
  .tn {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .t {
    font-weight: 700;
  }
  .me {
    font-size: 12px;
    color: var(--ink-4);
  }
  .tog {
    display: flex;
    align-items: center;
    gap: 14px;
    font-size: 13.5px;
    color: var(--ink-2);
  }
  .tog :global(svg) {
    color: var(--ok);
    flex: none;
  }
  .tog small {
    display: block;
    font-size: 12px;
    color: var(--ink-4);
  }
  @media (max-width: 1180px) {
    .pr {
      grid-template-columns: minmax(0, 1fr);
    }
    .pr > :global(.wall) {
      position: static;
      max-height: none;
    }
  }
</style>
