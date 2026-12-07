<script lang="ts">
  // Курсоры друзей на холсте. Родитель — position: relative; `place` переводит координаты холста (клетки) в пиксели
  // с учётом сдвига и масштаба холста, null — курсор за краем. Вставка в холст модуля — одна строка:
  //   <DuoCursors {slug} m="quests" scope={'chapter:' + chapter.id} place={(c) => toScreen(c)} />
  import { duo } from './store.svelte';
  import { colorOf } from './logic';
  import type { ModuleId } from './types';

  let { slug, m, scope, place }: { slug: string; m: ModuleId; scope: string; place: (cur: [number, number]) => { x: number; y: number } | null } = $props();

  const s = $derived(duo.sessions[slug] ?? null);
  const others = $derived(
    (s?.status === 'live' ? s.members : [])
      .filter((x) => x.nick !== s?.me.nick && x.m === m && x.scope === scope && x.cur)
      .map((x) => ({ nick: x.nick, color: colorOf(x.nick), at: place(x.cur!) }))
      .filter((x) => x.at),
  );
</script>

<div class="cursors" aria-hidden="true">
  {#each others as c (c.nick)}
    <div class="cur" style:transform="translate({c.at!.x}px, {c.at!.y}px)" style:--c={c.color}>
      <svg width="18" height="20" viewBox="0 0 18 20"><path d="M1 1 L1 16 L5.2 12.2 L8.2 19 L11 17.8 L8.1 11.2 L14 11 Z" /></svg>
      <span>{c.nick}</span>
    </div>
  {/each}
</div>

<style>
  .cursors {
    position: absolute;
    inset: 0;
    pointer-events: none;
    overflow: hidden;
    z-index: 5;
  }
  .cur {
    position: absolute;
    left: 0;
    top: 0;
    transition: transform 110ms linear;
    will-change: transform;
  }
  @media (prefers-reduced-motion: reduce) {
    .cur {
      transition: none;
    }
  }
  svg {
    display: block;
    filter: drop-shadow(0 1px 2px rgba(0, 0, 0, 0.6));
  }
  path {
    fill: var(--c);
    stroke: #0b0b0e;
    stroke-width: 1.2;
    stroke-linejoin: round;
  }
  span {
    position: absolute;
    left: 14px;
    top: 16px;
    background: var(--c);
    color: #0b0b0e;
    font: 600 11.5px/1 var(--f-text);
    padding: 3px 6px;
    border-radius: 6px;
    white-space: nowrap;
  }
</style>
