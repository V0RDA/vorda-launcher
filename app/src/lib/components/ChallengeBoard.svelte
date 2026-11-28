<script lang="ts">
  // Таблица лидеров испытания за неделю (сайт: GET challenges/leaderboard): топ-10 и твоё место, если ты ниже.
  import Icon from '../icons/Icon.svelte';
  import { call } from '../bridge';
  import { mmss } from '../state/challenges.svelte';

  let { id, me = null }: { id: string; me?: string | null } = $props();
  type Row = { place: number; nickname: string; timeMs?: number; score?: number };
  let data = $state<{ top: Row[]; me: { place: number; timeMs?: number; score?: number } | null } | null>(null);
  $effect(() => {
    const cur = id;
    data = null;
    void call('challenge_leaderboard', { id: cur }).then((r) => cur === id && (data = r)).catch(() => (data = { top: [], me: null }));
  });
  const val = (r: { timeMs?: number; score?: number }) => (r.timeMs != null ? mmss(r.timeMs) : r.score != null ? `${r.score} очк.` : '—');
  const meInTop = $derived(!!data?.me && data.top.some((r) => r.place === data!.me!.place));
</script>

<div class="lb" aria-label="Таблица недели">
  {#if !data}
    <div class="sk" aria-busy="true"><span></span><span></span><span></span></div>
  {:else if !data.top.length}
    <p class="muted">На этой неделе ещё никто не прошёл</p>
  {:else}
    <ol>
      {#each data.top as r (r.place)}
        <li class:mine={data.me?.place === r.place} class:gold={r.place === 1}>
          <span class="pl mono">{#if r.place === 1}<Icon name="crown" size={14} />{:else}{r.place}{/if}</span>
          <span class="nk">{r.nickname}{#if data.me?.place === r.place} <small>это ты</small>{/if}</span>
          <span class="v mono">{val(r)}</span>
        </li>
      {/each}
      {#if data.me && !meInTop}
        <li class="gap" aria-hidden="true">…</li>
        <li class="mine">
          <span class="pl mono">{data.me.place}</span>
          <span class="nk">{me ?? 'Ты'} <small>это ты</small></span>
          <span class="v mono">{val(data.me)}</span>
        </li>
      {/if}
    </ol>
  {/if}
</div>

<style>
  .lb {
    display: grid;
  }
  ol {
    list-style: none;
    margin: 0;
    padding: 0;
    display: grid;
    gap: 2px;
  }
  li {
    display: grid;
    grid-template-columns: 30px 1fr auto;
    gap: 10px;
    align-items: center;
    padding: 7px 10px;
    border-radius: 9px;
    font-size: 14px;
  }
  li:nth-child(odd):not(.mine) {
    background: var(--bg-3);
  }
  li.mine {
    background: var(--ac-soft);
    box-shadow: inset 0 0 0 1px var(--ac-line);
  }
  li.gold .pl {
    color: var(--warn);
  }
  li.gap {
    display: block;
    padding: 0 10px;
    color: var(--ink-4);
    background: none !important;
  }
  .pl {
    display: grid;
    place-items: center;
    color: var(--ink-3);
    font-weight: 700;
  }
  .nk {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .nk small {
    margin-left: 6px;
    color: var(--ac);
    font-size: 12px;
  }
  .v {
    font-weight: 600;
  }
  .muted {
    margin: 0;
    color: var(--ink-3);
    font-size: 14px;
  }
  .sk {
    display: grid;
    gap: 6px;
  }
  .sk span {
    height: 30px;
    border-radius: 9px;
    background: var(--line);
    animation: sk 1.4s ease-in-out infinite;
  }
  @keyframes sk {
    50% {
      opacity: 0.4;
    }
  }
  @media (prefers-reduced-motion: reduce) {
    .sk span {
      animation: none;
    }
  }
</style>
