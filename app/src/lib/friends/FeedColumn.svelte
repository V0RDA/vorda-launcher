<script lang="ts">
  // Правая колонка «Друзей» (концепт «А»): что нового у друзей — клипы, вещи, рекорды, открытые миры, с реакциями.
  // Ленивая: первая страница — после того как нарисован список друзей, дальше — когда долистал до конца (наблюдатель).
  // Карточки за экраном не рисуются (content-visibility), видео — только по нажатию. Открытый мир — без «Зайти»:
  // правило владельца 04.12 — к другу в мир только по приглашению («Попросить приглашение»).
  import Icon from '../icons/Icon.svelte';
  import type { IconName } from '../icons/icons';
  import Avatar from '../components/Avatar.svelte';
  import type { FeedItem, FeedReaction } from '../bridge';
  import { relTime, plural } from '../logic/text';
  import { go } from '../state/router.svelte';
  import { ui } from '../state/ui.svelte';
  import { feed, type FeedFilter } from './feed.svelte';
  import { friendsHub } from './hub.svelte';

  const FILTERS: { id: FeedFilter; label: string }[] = [
    { id: 'all', label: 'Всё' },
    { id: 'clip', label: 'Клипы' },
    { id: 'item', label: 'Вещи' },
    { id: 'rec', label: 'Рекорды' },
    { id: 'world', label: 'Миры' },
  ];
  const RARITY: Record<string, { name: string; color: string }> = {
    rare: { name: 'Редкая', color: '#5bb8ff' },
    epic: { name: 'Эпическая', color: '#b98cff' },
    legendary: { name: 'Легендарная', color: '#ffb84d' },
    mythic: { name: 'Мифическая', color: '#ff6b9a' },
  };
  const SLOT: Record<string, { name: string; icon: IconName }> = {
    pet: { name: 'питомец', icon: 'pet' },
    wings: { name: 'крылья', icon: 'wings' },
    cape: { name: 'плащ', icon: 'cape' },
    aura: { name: 'аура', icon: 'aura' },
    hat: { name: 'головной убор', icon: 'hat' },
    head: { name: 'головной убор', icon: 'hat' },
    emote: { name: 'эмоция', icon: 'dance' },
    dance: { name: 'танец', icon: 'dance' },
    body: { name: 'одежда', icon: 'shirt' },
    graffiti: { name: 'граффити', icon: 'palette' },
  };
  const REACT: { id: FeedReaction; icon: IconName | null; label: string }[] = [
    { id: 'fire', icon: 'fire', label: 'Огонь' },
    { id: 'wow', icon: 'sparkles', label: 'Вау' },
    { id: 'gg', icon: null, label: 'GG' },
  ];

  let { hidden = false }: { hidden?: boolean } = $props();
  let sentinel = $state<HTMLDivElement | null>(null);
  let list = $state<HTMLDivElement | null>(null);
  let playing = $state<string | null>(null);
  let now = $state(Date.now());
  // первая страница — после отрисовки списка друзей (свободное время браузера), а не вместе с ним
  // скрытая лента не грузится; показали — первая страница сразу
  $effect(() => {
    if (hidden) return;
    const ric = (window as unknown as { requestIdleCallback?: (cb: () => void, o?: { timeout: number }) => number }).requestIdleCallback;
    const id = ric ? ric(() => void feed.open(), { timeout: 600 }) : window.setTimeout(() => void feed.open(), 150);
    const t = setInterval(() => (now = Date.now()), 60_000);
    return () => {
      clearInterval(t);
      if (ric) (window as unknown as { cancelIdleCallback: (n: number) => void }).cancelIdleCallback(id);
      else clearTimeout(id);
    };
  });
  $effect(() => {
    const el = sentinel;
    if (!el) return;
    const io = new IntersectionObserver((e) => e.some((x) => x.isIntersecting) && void feed.more(), { root: list, rootMargin: '400px 0px' });
    io.observe(el);
    return () => io.disconnect();
  });
  function pick(f: FeedFilter) {
    playing = null;
    feed.setFilter(f);
    list?.scrollTo({ top: 0 });
  }
  const dur = (ms: number | null) => {
    const s = Math.round((ms ?? 0) / 1000);
    return `${Math.floor(s / 60)}:${String(s % 60).padStart(2, '0')}`;
  };
  const time = (ms: number | null) => {
    if (ms == null) return '—';
    const t = ms / 1000;
    return `${Math.floor(t / 60)}:${(t % 60).toFixed(1).padStart(4, '0').replace('.', ',')}`;
  };
  const views = (n: number) => (n >= 1000 ? `${(n / 1000).toFixed(1).replace('.', ',').replace(',0', '')} тыс. просмотров` : `${n} ${plural(n, ['просмотр', 'просмотра', 'просмотров'])}`);
  function who(it: FeedItem): string {
    if (it.clip) return 'выложил клип';
    if (it.item) return `получил ${(RARITY[it.item.rarity]?.name ?? 'новую').toLowerCase()} вещь`;
    if (it.record) return `прошёл испытание «${it.record.title}»`;
    return 'открыл мир друзьям';
  }
  function where(it: FeedItem): string {
    const t = relTime(it.at, now);
    if (it.clip) return `${t} · ${views(it.clip.views)}`;
    if (it.item) return `${t} · Мастерская`;
    if (it.record) return `${t} · Испытания`;
    return t;
  }
</script>

<aside class="feed" aria-label="Что нового у друзей" aria-hidden={hidden} inert={hidden}>
  <div class="fh">
    <div class="ft"><h2>Что нового у друзей</h2><span class="dim">за две недели</span></div>
    <div class="seg" role="tablist" aria-label="Что показывать">
      {#each FILTERS as f (f.id)}<button role="tab" aria-selected={feed.filter === f.id} class:on={feed.filter === f.id} onclick={() => pick(f.id)}>{f.label}</button>{/each}
    </div>
  </div>
  <div class="fl scroll" bind:this={list}>
    {#each feed.items as it (it.id)}
      <article class="fp" data-k={it.kind}>
        <Avatar id={it.user.avatar} src={it.user.avatarUrl ?? null} user={it.user.id} size={36} />
        <div class="fb">
          <div class="who"><b>{it.user.nick}</b> {who(it)}</div>
          <div class="when">{where(it)}</div>
          {#if it.clip}
            {@const c = it.clip}
            {#if playing === it.id && c.url}
              <!-- svelte-ignore a11y_media_has_caption -->
              <video class="clip" src={c.url} poster={c.poster ?? undefined} controls autoplay preload="metadata" onended={() => (playing = null)}></video>
            {:else}
              <button class="clip" class:noplay={!c.url} onclick={() => c.url && (playing = it.id)} disabled={!c.url} aria-label={c.url ? `Смотреть клип «${c.title}»` : `Клип «${c.title}»`}>
                {#if c.poster}<img src={c.poster} alt="" loading="lazy" decoding="async" />{:else}<span class="gen" aria-hidden="true"></span>{/if}
                {#if c.url}<span class="play" aria-hidden="true"><Icon name="play" size={20} /></span>{/if}
                <span class="dur mono">{dur(c.durationMs)}</span>
                <span class="ttl">{c.title}</span>
              </button>
            {/if}
          {:else if it.item}
            {@const r = RARITY[it.item.rarity] ?? RARITY.rare}
            {@const sl = SLOT[it.item.slot] ?? { name: 'вещь', icon: 'shirt' as IconName }}
            <div class="att" style:--rc={r.color}>
              <span class="ith" aria-hidden="true"><Icon name={sl.icon} size={26} /></span>
              <div class="grow"><b>{it.item.name}</b><div class="sub"><span class="rc">{r.name}</span> · {sl.name}</div></div>
              <button class="btn xs glass fx tight" onclick={() => go({ name: 'workshop' })}><Icon name="eye" size={14} />Примерить</button>
            </div>
          {:else if it.record}
            {@const rec = it.record}
            <div class="att">
              <span class="tro" aria-hidden="true"><Icon name="trophy" size={26} /></span>
              <div class="grow times">
                <div><span class="lbl">{it.user.nick}</span><div class="mono">{rec.rank === 'time' ? time(rec.timeMs) : (rec.score ?? '—')}</div></div>
                <div><span class="lbl">Ты</span><div class="mono dim">{rec.me ? (rec.rank === 'time' ? time(rec.me.timeMs) : (rec.me.score ?? '—')) : 'ещё нет'}</div></div>
              </div>
              <button class="btn xs glass fx tight" onclick={() => ui.open('quests')}><Icon name="bolt" size={14} />{rec.me ? 'Обогнать' : 'Попробовать'}</button>
            </div>
          {:else if it.world}
            {@const w = it.world}
            {@const asked = friendsHub.askedRecently(it.user.id)}
            <div class="att">
              <span class="wth" aria-hidden="true"><Icon name="cube" size={22} /></span>
              <div class="grow"><b>«{w.pack}»</b><div class="sub">{[w.minecraft && `Minecraft ${w.minecraft}`, w.guests === 'licensed' ? 'только с лицензией' : 'для друзей'].filter(Boolean).join(' · ')}</div></div>
              <button class="btn xs glass fx tight" disabled={asked} onclick={() => friendsHub.askInvite(it.user)} title="Зайти можно только по приглашению — друг получит запрос">{#if asked}<Icon name="check" size={14} />Попросили{:else}<Icon name="send" size={14} />Попросить приглашение{/if}</button>
            </div>
          {/if}
          {#if it.kind !== 'world'}
            <div class="reacts">
              {#each REACT as r (r.id)}
                {@const n = it.reactions[r.id] ?? 0}
                <button class="react" class:on={it.mine.includes(r.id)} aria-pressed={it.mine.includes(r.id)} onclick={() => feed.react(it.id, r.id)} title={r.label}>
                  {#if r.icon}<Icon name={r.icon} size={14} />{:else}<b>GG</b>{/if}{#if n}<span class="mono">{n}</span>{/if}
                </button>
              {/each}
            </div>
          {/if}
        </div>
      </article>
    {/each}
    {#if feed.loading}
      {#each Array.from({ length: feed.items.length ? 2 : 4 }, (_, k) => k) as k (k)}<div class="fp sk" aria-hidden="true"><i class="a"></i><div><i class="l1"></i><i class="l2"></i><i class="bx"></i></div></div>{/each}
    {:else if feed.error}
      <div class="fe"><p>{feed.error}</p><button class="btn xs glass fx tight" onclick={() => (feed.error = null, void feed.more())}><Icon name="refresh" size={14} />Ещё раз</button></div>
    {:else if !feed.items.length}
      <div class="fe"><Icon name="friends" size={26} /><p>{feed.filter === 'all' ? 'Пока тихо. Клипы, новые вещи и рекорды друзей появятся здесь.' : 'Здесь пока пусто — загляни во «Всё».'}</p></div>
    {:else if feed.done}
      <p class="end">Это всё за две недели</p>
    {/if}
    <div class="sent" bind:this={sentinel} aria-hidden="true"></div>
  </div>
</aside>

<style>
  .feed {
    display: flex;
    flex-direction: column;
    min-width: 0;
    min-height: 0;
    overflow: hidden;
    border-left: 1px solid var(--line);
    background: var(--bg-2);
  }
  .fh,
  .fl {
    /* ширина своя: при скрытии колонка сужается, а содержимое не переливается — просто уходит за край */
    width: var(--feed-w, 420px);
  }
  .fh {
    flex: none;
    display: flex;
    flex-direction: column;
    gap: 10px;
    padding: 18px 20px 12px;
  }
  .ft {
    display: flex;
    align-items: baseline;
    gap: 10px;
  }
  .ft h2 {
    font-size: 17px;
    font-weight: 750;
    letter-spacing: -0.01em;
  }
  .dim {
    color: var(--ink-4);
    font-size: 12px;
    margin-left: auto;
  }
  .seg {
    display: flex;
    align-self: flex-start;
    gap: 2px;
    padding: 3px;
    border-radius: 11px;
    background: var(--fill);
  }
  .seg button {
    height: 28px;
    padding: 0 11px;
    border: 0;
    border-radius: 8px;
    background: none;
    color: var(--ink-3);
    font: inherit;
    font-size: 12.5px;
    font-weight: 700;
    cursor: pointer;
    transition:
      background-color var(--t-micro, 0.18s),
      color var(--t-micro, 0.18s);
  }
  .seg button:hover {
    color: var(--ink);
  }
  .seg button.on {
    background: var(--fill-3);
    color: var(--ink);
  }
  .fl {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    padding: 0 12px 16px 20px;
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  .fp {
    display: grid;
    grid-template-columns: 36px minmax(0, 1fr);
    gap: 12px;
    padding: 14px 14px 12px;
    border-radius: 14px;
    background: var(--fill);
    transition: background-color var(--t-micro, 0.18s);
    /* карточки за экраном не считаются и не рисуются — длинная лента не тормозит */
    content-visibility: auto;
    contain-intrinsic-size: auto 170px;
    animation: fpin var(--t-panel, 0.32s) var(--ease-in, ease-out) both;
  }
  @keyframes fpin {
    from {
      opacity: 0;
      transform: translateY(6px);
    }
  }
  .fp:hover {
    background: rgba(255, 255, 255, 0.075);
  }
  .fb {
    min-width: 0;
  }
  .who {
    font-size: 13.5px;
    line-height: 1.4;
  }
  .who b {
    font-weight: 750;
  }
  .when {
    margin-top: 1px;
    font-size: 11.5px;
    color: var(--ink-4);
  }
  .clip {
    position: relative;
    display: block;
    width: 100%;
    aspect-ratio: 16 / 9;
    margin-top: 10px;
    padding: 0;
    border: 0;
    border-radius: 10px;
    overflow: hidden;
    background: #000;
    color: #fff;
    cursor: pointer;
  }
  .clip.noplay {
    cursor: default;
  }
  .clip img,
  .clip .gen {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    object-fit: cover;
  }
  .clip .gen {
    background:
      radial-gradient(120% 90% at 20% 10%, color-mix(in srgb, var(--ac) 35%, transparent), transparent 60%),
      linear-gradient(160deg, #1b2030, #0b0d14);
  }
  button.clip::after {
    content: '';
    position: absolute;
    inset: 0;
    background: linear-gradient(180deg, transparent 50%, rgba(0, 0, 0, 0.65));
  }
  .clip > span {
    z-index: 1;
  }
  .play {
    position: absolute;
    left: 50%;
    top: 50%;
    display: grid;
    place-items: center;
    width: 46px;
    height: 46px;
    margin: -23px;
    border-radius: 50%;
    background: rgba(0, 0, 0, 0.55);
    box-shadow: inset 0 0 0 1.5px rgba(255, 255, 255, 0.5);
    transition: transform 0.2s var(--ease, ease);
  }
  .clip:hover .play {
    transform: scale(1.06);
  }
  .dur {
    position: absolute;
    right: 8px;
    bottom: 6px;
    padding: 1px 6px;
    border-radius: 5px;
    background: rgba(0, 0, 0, 0.6);
    font-size: 11px;
  }
  .ttl {
    position: absolute;
    left: 10px;
    right: 60px;
    bottom: 8px;
    font-size: 13px;
    font-weight: 700;
    text-align: left;
    text-shadow: 0 1px 3px rgba(0, 0, 0, 0.9);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  video.clip {
    cursor: auto;
  }
  .att {
    display: flex;
    align-items: center;
    gap: 12px;
    margin-top: 10px;
    padding: 10px;
    border-radius: 12px;
    background: rgba(0, 0, 0, 0.28);
  }
  .att .grow {
    flex: 1;
    min-width: 0;
  }
  .att b {
    font-size: 14px;
  }
  .sub {
    font-size: 12px;
    color: var(--ink-3);
  }
  .rc {
    color: var(--rc);
    font-weight: 700;
  }
  .ith {
    display: grid;
    place-items: center;
    width: 48px;
    height: 48px;
    flex: none;
    border-radius: 12px;
    color: var(--rc);
    background: color-mix(in srgb, var(--rc) 14%, transparent);
    box-shadow: inset 0 0 0 1px color-mix(in srgb, var(--rc) 35%, transparent);
  }
  .tro {
    color: #ffb84d;
    flex: none;
  }
  .wth {
    display: grid;
    place-items: center;
    width: 44px;
    height: 44px;
    flex: none;
    border-radius: 10px;
    background: var(--fill-2);
    color: var(--ok);
  }
  .times {
    display: grid;
    grid-template-columns: minmax(0, 1fr) minmax(0, 1fr);
    gap: 12px;
  }
  .times > div {
    min-width: 0;
  }
  .times .lbl {
    display: block;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .times .mono {
    font-size: 14.5px;
    font-weight: 700;
    white-space: nowrap;
  }
  .times .dim {
    margin: 0;
    font-size: 14.5px;
    color: var(--ink-3);
  }
  .btn.xs {
    height: 30px;
    padding: 0 11px;
    gap: 6px;
    font-size: 12.5px;
    font-weight: 700;
    border-radius: 9px;
    flex: none;
  }
  .reacts {
    display: flex;
    gap: 6px;
    margin-top: 8px;
  }
  .react {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    height: 28px;
    padding: 0 10px;
    border: 0;
    border-radius: 99px;
    background: var(--fill);
    color: var(--ink-2);
    font: inherit;
    font-size: 12px;
    font-weight: 700;
    cursor: pointer;
    transition:
      background-color 0.2s,
      transform 0.2s var(--ease, ease);
  }
  .react b {
    font-size: 11.5px;
    letter-spacing: 0.04em;
  }
  .react:hover {
    background: var(--fill-2);
    transform: translateY(-1px);
  }
  .react.on {
    background: var(--ac-soft);
    color: var(--ac);
    box-shadow: inset 0 0 0 1px var(--ac-line);
  }
  .sk i {
    display: block;
    border-radius: 8px;
    background: linear-gradient(90deg, var(--fill), var(--fill-2), var(--fill));
    background-size: 200% 100%;
    animation: shim 1.6s ease-in-out infinite;
  }
  .sk .a {
    width: 36px;
    height: 36px;
    border-radius: 50%;
  }
  .sk .l1 {
    width: 70%;
    height: 12px;
    margin-top: 4px;
  }
  .sk .l2 {
    width: 40%;
    height: 10px;
    margin-top: 8px;
  }
  .sk .bx {
    width: 100%;
    height: 64px;
    margin-top: 12px;
  }
  @keyframes shim {
    to {
      background-position: -200% 0;
    }
  }
  .fe {
    display: grid;
    justify-items: center;
    gap: 10px;
    padding: 36px 16px;
    text-align: center;
    color: var(--ink-3);
    font-size: 13px;
  }
  .end {
    padding: 10px 0 4px;
    text-align: center;
    font-size: 12px;
    color: var(--ink-4);
  }
  .sent {
    height: 1px;
    flex: none;
  }
</style>
