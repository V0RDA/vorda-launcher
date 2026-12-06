<script lang="ts">
  // Карточка друга (концепт 06.12): объёмная голова скина, ник, уровень Тропы, где он сейчас, надетое и значки,
  // быстрые действия. Нажатие на карточку — профиль друга. Правило владельца: у друга в игре — только «Попросить
  // приглашение» (к другу в мир — по приглашению), у друга в сети — «Играть со мной» (позвать к себе) и «В пати».
  import Icon from '../icons/Icon.svelte';
  import type { IconName } from '../icons/icons';
  import type { Friend, FriendCardInfo } from '../bridge';
  import { packCovers } from '../state/packCovers.svelte';
  import { chat } from '../state/chat.svelte';
  import { relTime } from '../logic/text';
  import Badge from '../profile/Badge.svelte';
  import { BADGES } from '../profile/badges';
  import { friendsHub } from './hub.svelte';
  import { activityText, packOf, type CardSize } from './list';
  import { skinUrlFor } from './skin';
  import Head3D from './Head3D.svelte';

  let {
    f,
    info,
    size = 'card',
    inParty = false,
    onopen,
    onplay,
    onparty,
    onask,
    onchat,
    ongift,
  }: {
    f: Friend;
    info: FriendCardInfo | undefined;
    size?: CardSize;
    inParty?: boolean;
    onopen: (f: Friend) => void;
    onplay: (f: Friend) => void;
    onparty: (f: Friend) => void;
    onask: (f: Friend) => void;
    onchat: (f: Friend) => void;
    ongift: (f: Friend) => void;
  } = $props();

  const SLOT_ICON: Record<string, IconName> = { cape: 'cape', wings: 'wings', pet: 'pet', aura: 'aura', hat: 'hat', hair: 'hat', face: 'user', ears: 'hat', body: 'shirt', emote: 'dance', dance: 'dance', graffiti: 'palette' };
  const RARITY: Record<string, string> = { mythic: '#ff6b9a', legendary: '#ffb84d', epic: '#b98cff', rare: '#5bb8ff', uncommon: '#6be0a0', common: '#c9ced8' };
  const RNAME: Record<string, string> = { mythic: 'Мифическая', legendary: 'Легендарная', epic: 'Эпическая', rare: 'Редкая', uncommon: 'Необычная', common: 'Обычная' };
  const ST = { playing: 'В игре', online: 'В сети', away: 'Отошёл', offline: 'Не в сети' } as const;

  const skin = $derived(skinUrlFor({ playingAs: f.playingAs, mock: info?.skin }));
  const cover = $derived(f.presence === 'playing' ? packCovers.of(f.packId) : null);
  const fav = $derived(friendsHub.favs.has(f.id));
  const asked = $derived(friendsHub.askedRecently(f.id));
  const unread = $derived(chat.unread[f.id] ?? 0);
  const badges = $derived((info?.badges ?? []).map((b) => ({ ...b, def: BADGES.find((d) => d.id === b.id) })).filter((b) => b.def));
  let hover = $state(false);
</script>

<article class="card {f.presence} {size}" onpointerenter={() => (hover = true)} onpointerleave={() => (hover = false)}>
  <!-- вся карточка — кнопка «профиль»; действия лежат поверх неё -->
  <button class="open" onclick={() => onopen(f)} onfocus={() => (hover = true)} onblur={() => (hover = false)} aria-label="{f.nick}: {ST[f.presence]}. Открыть профиль"></button>
  <div class="band" class:cv={!!cover}>
    {#if cover}<img src={cover} alt="" loading="lazy" decoding="async" />{/if}
    {#if size !== 'mini'}<span class="st"><span class="dot"></span>{ST[f.presence]}</span>{/if}
    {#if info?.level}<span class="lv mono" title="Уровень Тропы сезона"><Icon name="star" size={11} />{info.level}</span>{/if}
  </div>
  <div class="who">
    <Head3D {skin} size={size === 'big' ? 84 : size === 'mini' ? 42 : 52} dim={f.presence === 'offline'} turn={hover} />
    <div class="nm">
      <b>{f.nick}{#if fav}<Icon name="star" size={12} />{/if}</b>
      {#if f.presence === 'playing'}
        <span class="pl"><em>{packOf(f)}</em>{f.joinable ? ' · открыл мир друзьям' : ' · в игре'}</span>
      {:else if f.presence === 'offline'}
        <span>{f.lastSeen ? `был ${relTime(f.lastSeen)}` : 'не в сети'}</span>
      {:else}
        <span>{activityText(f)}</span>
      {/if}
    </div>
  </div>
  {#if size === 'big' && info?.fav}
    <div class="fav"><Icon name="trophy" size={14} />Любимая сборка — <b>{info.fav.name}</b>{info.fav.hours ? ` · ${Math.round(info.fav.hours)} ч` : ''}</div>
  {/if}
  <div class="wear">
    {#each info?.worn ?? [] as w (w.slot + w.id)}
      {#if size === 'big'}
        <span class="wn" style:--rc={RARITY[w.rarity] ?? RARITY.common} title="{RNAME[w.rarity] ?? ''}"><Icon name={SLOT_ICON[w.slot] ?? 'sparkles'} size={13} />{w.name}</span>
      {:else}
        <span class="wi" style:--rc={RARITY[w.rarity] ?? RARITY.common} title="{w.name} · {RNAME[w.rarity] ?? ''}"><Icon name={SLOT_ICON[w.slot] ?? 'sparkles'} size={13} /></span>
      {/if}
    {/each}
    <span class="grow"></span>
    {#each badges as b (b.id)}<span class="bd" title={b.def!.title}><Badge def={b.def!} size={22} rarity={b.rarity as 'common'} /></span>{/each}
  </div>
  <div class="acts">
    {#if f.presence === 'playing'}
      <button class="btn xs glass fx tight grow" disabled={asked} onclick={() => onask(f)} title="Зайти к другу можно только по его приглашению — он получит запрос">{#if asked}<Icon name="check" size={13} />Попросили{:else}<Icon name="send" size={13} />Попросить приглашение{/if}</button>
    {:else if f.presence !== 'offline'}
      <button class="btn xs primary fx tight grow" onclick={() => onplay(f)} title="Позвать в твою игру — у друга сборка поставится сама"><Icon name="play" size={13} />Играть со мной</button>
      <button class="ibtn sm" disabled={inParty} onclick={() => onparty(f)} title={inParty ? 'Уже в пати' : 'Позвать в пати'} aria-label="Позвать {f.nick} в пати"><Icon name={inParty ? 'check' : 'party'} size={16} /></button>
    {:else}
      <button class="btn xs ghost fx tight grow" onclick={() => onchat(f)}><Icon name="message" size={13} />Написать</button>
      <button class="ibtn sm" onclick={() => ongift(f)} title="Подарить" aria-label="Подарок для {f.nick}"><Icon name="gift" size={16} /></button>
    {/if}
    {#if f.presence !== 'offline'}<button class="ibtn sm" onclick={() => onchat(f)} title="Написать" aria-label="Написать {f.nick}"><Icon name="message" size={16} />{#if unread}<span class="ub mono">{unread}</span>{/if}</button>{/if}
  </div>
</article>

<style>
  .card {
    position: relative;
    display: flex;
    flex-direction: column;
    height: 100%;
    border-radius: 16px;
    background: var(--bg-2);
    border: 1px solid var(--line);
    overflow: hidden;
    cursor: pointer;
    outline: none;
    transition:
      transform 0.25s var(--ease, ease),
      border-color 0.25s,
      box-shadow 0.25s;
  }
  .card:hover,
  .card:focus-within {
    transform: translateY(-3px);
    border-color: var(--line-2);
    box-shadow: 0 14px 30px -18px rgba(0, 0, 0, 0.9);
  }
  .card:has(.open:focus-visible) {
    box-shadow: 0 0 0 2px var(--ac-line);
  }
  .open {
    position: absolute;
    inset: 0;
    z-index: 0;
    border: 0;
    background: none;
    cursor: pointer;
    outline: none;
  }
  .band,
  .who,
  .fav {
    pointer-events: none;
  }
  .wear,
  .acts {
    position: relative;
    z-index: 2;
  }
  .band {
    position: relative;
    flex: none;
    height: 74px;
    background: linear-gradient(135deg, #1a1d29, #0f1117);
  }
  .card.playing .band {
    background: linear-gradient(135deg, color-mix(in srgb, var(--ok) 28%, #0b0c11), #0b0c11 85%);
  }
  .band img {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    object-fit: cover;
    opacity: 0.7;
  }
  .band::after {
    content: '';
    position: absolute;
    inset: 0;
    background: linear-gradient(180deg, transparent 35%, var(--bg-2));
  }
  .mini .band {
    height: 44px;
  }
  .big .band {
    height: 110px;
  }
  .st,
  .lv {
    position: absolute;
    z-index: 1;
    top: 9px;
    display: inline-flex;
    align-items: center;
    gap: 6px;
    height: 22px;
    padding: 0 8px;
    border-radius: 99px;
    background: rgba(6, 7, 10, 0.72);
    backdrop-filter: blur(6px);
    font-size: 11.5px;
    font-weight: 700;
  }
  .st {
    left: 10px;
    color: var(--ink-2);
  }
  .playing .st,
  .online .st {
    color: var(--ok);
  }
  .away .st {
    color: var(--warn);
  }
  .dot {
    width: 7px;
    height: 7px;
    border-radius: 50%;
    background: currentColor;
  }
  .lv {
    right: 10px;
    color: #ffb84d;
  }
  .who {
    position: relative;
    z-index: 1;
    display: flex;
    gap: 10px;
    align-items: flex-end;
    margin: -34px 14px 0;
    min-width: 0;
  }
  .mini .who {
    margin-top: -22px;
  }
  .big .who {
    margin-top: -56px;
  }
  .nm {
    min-width: 0;
    padding-bottom: 2px;
  }
  .nm > b {
    display: flex;
    align-items: center;
    gap: 5px;
    font-size: 15px;
    font-weight: 750;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .big .nm > b {
    font-size: 18px;
  }
  .nm > b :global(svg) {
    color: #ffb84d;
    flex: none;
  }
  .nm > span {
    display: block;
    font-size: 12px;
    color: var(--ink-3);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .nm .pl {
    color: var(--ink-2);
  }
  .nm em {
    font-style: normal;
    font-weight: 700;
    color: var(--ink);
  }
  .fav {
    display: flex;
    align-items: center;
    gap: 6px;
    margin: 10px 14px 0;
    padding: 7px 10px;
    border-radius: 10px;
    background: var(--fill);
    font-size: 12.5px;
    color: var(--ink-3);
    white-space: nowrap;
    overflow: hidden;
  }
  .fav b {
    color: var(--ink);
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .wear {
    display: flex;
    align-items: center;
    gap: 5px;
    min-height: 26px;
    margin: 10px 14px 0;
    overflow: hidden;
  }
  .big .wear {
    flex-wrap: wrap;
    max-height: 58px;
  }
  .wi {
    display: grid;
    place-items: center;
    width: 24px;
    height: 24px;
    flex: none;
    border-radius: 7px;
    color: var(--rc);
    background: color-mix(in srgb, var(--rc) 14%, transparent);
    box-shadow: inset 0 0 0 1px color-mix(in srgb, var(--rc) 35%, transparent);
  }
  .wn {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    height: 26px;
    padding: 0 9px 0 6px;
    border-radius: 99px;
    font-size: 12px;
    font-weight: 700;
    color: var(--rc);
    background: color-mix(in srgb, var(--rc) 12%, transparent);
    white-space: nowrap;
  }
  .grow {
    flex: 1;
  }
  .bd {
    display: grid;
    place-items: center;
    flex: none;
  }
  .acts {
    display: flex;
    gap: 4px;
    align-items: center;
    padding: 10px 10px 12px 14px;
    margin-top: auto;
  }
  .btn.xs {
    height: 30px;
    padding: 0 10px;
    gap: 6px;
    font-size: 12.5px;
    font-weight: 700;
    border-radius: 9px;
    white-space: nowrap;
    min-width: 0;
  }
  .btn.grow {
    flex: 1;
  }
  .ibtn.sm {
    position: relative;
    width: 32px;
    height: 32px;
    flex: none;
  }
  .ub {
    position: absolute;
    top: -3px;
    right: -3px;
    min-width: 16px;
    height: 16px;
    padding: 0 4px;
    border-radius: 99px;
    background: var(--ac);
    color: var(--ac-ink);
    font-size: 10px;
    font-weight: 800;
    line-height: 16px;
  }
  .offline {
    opacity: 0.82;
  }
  .offline:hover,
  .offline:focus-within {
    opacity: 1;
  }
  @media (prefers-reduced-motion: reduce) {
    .card {
      transition-duration: 0.15s;
    }
  }
</style>
