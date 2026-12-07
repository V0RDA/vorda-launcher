<!-- Карточка работы в Музее: постройка (3D-превью из файлов игры), кадр (постер) или клип (постер + длительность).
     Лайк прямо на карточке, автор — ссылка на его страницу, своё — с пометкой проверки. -->
<script lang="ts">
  import Icon from '../icons/Icon.svelte';
  import Avatar from '../components/Avatar.svelte';
  import Thumb from './Thumb.svelte';
  import { openBuild } from './thumbs';
  import { museum } from './api';
  import { hall, reviewText, type Work } from './hall';
  import { sfx } from '../sound/audio';
  import type { AvatarId } from '../bridge';

  let {
    work,
    onopen,
    onauthor,
    big = false,
    badge = null,
    vote = null,
  }: {
    work: Work;
    onopen: (w: Work) => void;
    onauthor?: (id: string) => void;
    big?: boolean;
    badge?: string | null;
    /** конкурс: кнопка «Голос» вместо лайка */
    vote?: { on: boolean; disabled: boolean; toggle: () => void } | null;
  } = $props();

  // лайк меняется прямо на карточке; новая работа (другой id) — свои начальные значения
  let likes = $state(0);
  let liked = $state(false);
  $effect.pre(() => {
    likes = work.likes;
    liked = work.liked;
  });
  let busy = false;
  const TYPE = { build: 'Постройка', shot: 'Кадр', clip: 'Клип', world: 'Мир' } as const;
  const dur = (ms?: number | null) => (ms ? `${Math.floor(ms / 60000)}:${String(Math.round((ms % 60000) / 1000)).padStart(2, '0')}` : '');
  const note = $derived(work.mine ? reviewText(work) : null);
  const avatar = (a: string | null) => (['traveler', 'knight', 'mage', 'fox', 'creeper', 'ender'].includes(a ?? '') ? a : 'traveler') as AvatarId;

  async function like(e: MouseEvent) {
    e.stopPropagation();
    if (busy || work.mine) return;
    busy = true;
    const on = !liked;
    liked = on;
    likes += on ? 1 : -1;
    if (on) sfx('select');
    try {
      const r = work.type === 'build' ? await museum.like(work.id, on) : await hall.mediaLike(work.id, on);
      likes = r.likes;
      liked = r.liked;
    } catch {
      liked = !on;
      likes += on ? -1 : 1;
    } finally {
      busy = false;
    }
  }
</script>

<article class="wc" class:big>
  <button class="pic fx" onclick={() => onopen(work)} aria-label="{TYPE[work.type]} «{work.title}» от {work.author.nickname}">
    {#if work.type === 'build'}
      <Thumb key={work.id} load={() => openBuild(work.id)} alt="" />
    {:else if work.poster}
      <img src={work.poster} alt="" loading="lazy" decoding="async" />
    {:else}
      <span class="nopic"><Icon name={work.type === 'clip' ? 'play' : 'image'} size={28} /></span>
    {/if}
    <span class="kind"><Icon name={work.type === 'build' ? 'cube' : work.type === 'clip' ? 'play' : work.type === 'world' ? 'globe' : 'camera'} size={12} />{TYPE[work.type]}{#if work.type === 'clip' && work.durationMs} · {dur(work.durationMs)}{/if}</span>
    {#if badge}<span class="badge">{badge}</span>{/if}
    {#if work.type === 'clip'}<span class="play" aria-hidden="true"><Icon name="play" size={22} /></span>{/if}
  </button>
  <div class="meta">
    <b class="t" title={work.title}>{work.title}</b>
    <div class="row">
      <button class="au fx" onclick={() => onauthor?.(work.author.id)} disabled={!onauthor} title="Все работы автора">
        <Avatar id={avatar(work.author.avatar)} src={work.author.avatarUrl} size={20} /><span>{work.author.nickname}</span>
      </button>
      {#if vote}
        <button class="lk fx" class:on={vote.on} disabled={vote.disabled && !vote.on} onclick={(e) => (e.stopPropagation(), vote.toggle())} aria-pressed={vote.on} title={vote.on ? 'Снять голос' : 'Голосовать за эту работу'}>
          <Icon name="star" size={14} />{vote.on ? 'Твой голос' : 'Голос'}{#if work.votes !== undefined} · {work.votes}{/if}
        </button>
      {:else}
        <button class="lk fx" class:on={liked} disabled={work.mine} onclick={like} aria-pressed={liked} aria-label="{liked ? 'Убрать лайк' : 'Лайк'}, {likes}">
          <Icon name="heart" size={14} />{likes}
        </button>
      {/if}
    </div>
    {#if work.note}<p class="nt">«{work.note}» — команда VORDA</p>{/if}
    {#if note}<p class="rv"><Icon name="clock" size={12} />{note}</p>{/if}
  </div>
</article>

<style>
  .wc {
    display: grid;
    border-radius: var(--r2);
    overflow: hidden;
    background: var(--fill);
    border: 1px solid var(--line);
    min-width: 0;
  }
  .pic {
    position: relative;
    display: block;
    aspect-ratio: 16 / 10;
    width: 100%;
    padding: 0;
    border: 0;
    background: var(--bg-3);
    overflow: hidden;
    cursor: pointer;
  }
  .big .pic {
    aspect-ratio: 16 / 9;
  }
  .pic img,
  .pic > :global(*:not(.kind):not(.badge):not(.play)) {
    width: 100%;
    height: 100%;
    object-fit: cover;
    display: block;
  }
  .pic:hover img {
    filter: brightness(1.08);
  }
  .nopic {
    display: grid !important;
    place-items: center;
    color: var(--ink-4);
  }
  .kind,
  .badge {
    position: absolute;
    top: 8px;
    display: inline-flex;
    align-items: center;
    gap: 4px;
    padding: 3px 8px;
    border-radius: 999px;
    font-size: 11.5px;
    font-weight: 600;
    background: rgba(10, 11, 16, 0.72);
    color: #fff;
    backdrop-filter: blur(6px);
  }
  .kind {
    left: 8px;
  }
  .badge {
    right: 8px;
    background: var(--ac);
    color: var(--ac-ink);
  }
  .play {
    position: absolute;
    inset: 0;
    display: grid !important;
    place-items: center;
    color: #fff;
    filter: drop-shadow(0 2px 10px rgba(0, 0, 0, 0.6));
  }
  .meta {
    display: grid;
    gap: 6px;
    padding: 10px 12px 12px;
  }
  .t {
    font-size: 14px;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .big .t {
    font-family: var(--f-disp);
    font-size: 17px;
  }
  .row {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .au {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    min-width: 0;
    flex: 1;
    padding: 0;
    border: 0;
    background: none;
    color: var(--ink-2);
    font-size: 12.5px;
    cursor: pointer;
  }
  .au span {
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .au:disabled {
    cursor: default;
  }
  .au:hover:not(:disabled) span {
    color: var(--ink);
    text-decoration: underline;
  }
  .lk {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    height: 28px;
    padding: 0 10px;
    border-radius: 999px;
    border: 1px solid var(--line);
    background: var(--fill-2);
    color: var(--ink-2);
    font-size: 12.5px;
    font-weight: 600;
    cursor: pointer;
  }
  .lk.on {
    background: var(--ac-soft);
    border-color: var(--ac-line);
    color: var(--ac);
  }
  .lk:disabled {
    cursor: default;
    opacity: 0.7;
  }
  .nt {
    margin: 0;
    font-size: 12.5px;
    color: var(--ac);
  }
  .rv {
    margin: 0;
    display: flex;
    gap: 5px;
    align-items: center;
    font-size: 12px;
    color: var(--warn);
  }
</style>
