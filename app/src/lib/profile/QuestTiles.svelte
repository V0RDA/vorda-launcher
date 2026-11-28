<script lang="ts">
  // «Задания недели» в профиле — плитки: значок по типу задания в кольце прогресса (до 10 шагов — сегменты), название
  // с правильным числом (logic/ruCount), награда монетой. Выполненное — с отметкой и сиянием и кнопкой «Забрать»,
  // почти готовое (от 75 %) — подсвечено, полученное — приглушено. Цвет полоски слева — редкость задания.
  import Icon from '../icons/Icon.svelte';
  import type { IconName } from '../icons/icons';
  import type { Quest } from '../bridge';
  import { countTitle } from '../logic/ruCount';

  let { quests, onclaim }: { quests: Quest[]; onclaim: (q: Quest) => void } = $props();

  const CAT: Record<string, IconName> = {
    start: 'star', combat: 'sword', nether: 'fire', magic: 'wand', village: 'home', end: 'cube', boss: 'skull', explore: 'map',
    build: 'cube', trial: 'trophy', farm: 'sun', mining: 'pickaxe', craft: 'wrench', life: 'heart', challenge: 'bolt', tech: 'cpu', cook: 'mug', friends: 'friends',
  };
  const TIER: Record<string, string> = { common: '#9aa3b5', rare: '#5ec8ff', epic: '#c59bff', legendary: '#ffcf5a', mythic: '#ff7a59' };
  const R = 19, C = 2 * Math.PI * R;
  // кольцо: до 10 шагов — сегменты с зазором, иначе сплошная дуга
  function ring(q: Quest) {
    const p = Math.min(1, q.goal ? q.progress / q.goal : 0);
    if (q.goal > 1 && q.goal <= 10) {
      const seg = C / q.goal, gap = Math.min(4, seg * 0.25);
      return { p, segs: Array.from({ length: q.goal }, (_, i) => ({ dash: `${seg - gap} ${C}`, off: -i * seg, on: i < q.progress })) };
    }
    return { p, segs: null };
  }
  const sorted = $derived(
    [...quests].sort((a, b) => {
      const rank = (q: Quest) => (q.claimed ? 3 : q.progress >= q.goal ? 0 : q.progress / q.goal >= 0.75 ? 1 : 2);
      return rank(a) - rank(b);
    }),
  );
</script>

<div class="qt-grid">
  {#each sorted as q (q.id)}
    {@const r = ring(q)}
    {@const done = !q.claimed && q.progress >= q.goal}
    {@const near = !q.claimed && !done && r.p >= 0.75}
    <div class="tile" class:done class:near class:claimed={q.claimed} style:--tier={TIER[q.tier ?? 'common'] ?? TIER.common} title={q.text ?? undefined}>
      <span class="ring">
        <svg viewBox="0 0 46 46" aria-hidden="true">
          {#if r.segs}
            {#each r.segs as s, i (i)}<circle cx="23" cy="23" r={R} class={s.on ? 'val' : 'trk'} stroke-dasharray={s.dash} stroke-dashoffset={s.off} />{/each}
          {:else}
            <circle cx="23" cy="23" r={R} class="trk" />
            {#if r.p > 0}<circle cx="23" cy="23" r={R} class="val" stroke-dasharray="{C * r.p} {C}" />{/if}
          {/if}
        </svg>
        <span class="ic">{#if q.claimed || done}<Icon name="check" size={18} />{:else}<Icon name={CAT[q.category ?? ''] ?? 'quest'} size={18} />{/if}</span>
      </span>
      <span class="body">
        <b class="name">{countTitle(q.title)}</b>
        <span class="mono prog">{q.claimed ? 'Получено' : done ? 'Готово' : `${q.progress.toLocaleString('ru-RU')} / ${q.goal.toLocaleString('ru-RU')}`}</span>
      </span>
      {#if done}
        <button class="coin-btn fx" onclick={() => onclaim(q)} aria-label="Забрать {q.reward} вордов"><span class="c"><Icon name="vord" size={12} /></span>+{q.reward}</button>
      {:else}
        <span class="coin" class:dim={q.claimed}><span class="c"><Icon name="vord" size={11} /></span>+{q.reward}</span>
      {/if}
    </div>
  {/each}
</div>

<style>
  .qt-grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(220px, 1fr));
    gap: 8px;
  }
  .tile {
    position: relative;
    display: flex;
    gap: 10px;
    align-items: center;
    padding: 10px 12px 10px 14px;
    border-radius: var(--r2);
    background: rgba(255, 255, 255, 0.035);
    border: 1px solid transparent;
    overflow: hidden;
    transition: transform var(--t-el) var(--ease), border-color var(--t-el);
  }
  .tile::before {
    content: '';
    position: absolute;
    left: 0;
    top: 10px;
    bottom: 10px;
    width: 3px;
    border-radius: 0 3px 3px 0;
    background: var(--tier);
    opacity: 0.8;
  }
  .tile:hover {
    transform: translateY(-1px);
  }
  .tile.near {
    border-color: color-mix(in srgb, var(--ac) 45%, transparent);
    background: linear-gradient(120deg, color-mix(in srgb, var(--ac) 10%, transparent), rgba(255, 255, 255, 0.03));
  }
  .tile.done {
    border-color: rgba(255, 207, 90, 0.55);
    background: linear-gradient(120deg, rgba(255, 207, 90, 0.14), rgba(255, 138, 60, 0.06));
    box-shadow: 0 0 18px rgba(255, 190, 80, 0.18);
  }
  /* выполненное — мягкий блик по плитке */
  .tile.done::after {
    content: '';
    position: absolute;
    inset: 0;
    background: linear-gradient(105deg, transparent 35%, rgba(255, 240, 200, 0.16) 50%, transparent 65%);
    transform: translateX(-100%);
    animation: sheen 3.6s ease-in-out infinite;
    pointer-events: none;
  }
  .tile.claimed {
    opacity: 0.55;
  }
  .ring {
    position: relative;
    width: 46px;
    height: 46px;
    flex: none;
  }
  .ring svg {
    width: 46px;
    height: 46px;
    transform: rotate(-90deg);
  }
  .ring circle {
    fill: none;
    stroke-width: 4;
  }
  .trk {
    stroke: rgba(255, 255, 255, 0.09);
  }
  .val {
    stroke: var(--ac);
    stroke-linecap: round;
    transition: stroke-dasharray var(--t-panel) var(--ease);
  }
  .done .val,
  .claimed .val {
    stroke: #ffcf5a;
  }
  .ic {
    position: absolute;
    inset: 0;
    display: grid;
    place-items: center;
    color: var(--ink-2);
  }
  .done .ic {
    color: #ffcf5a;
  }
  .body {
    flex: 1;
    min-width: 0;
    display: grid;
    gap: 2px;
  }
  .name {
    font-size: 13px;
    line-height: 1.25;
    overflow: hidden;
    display: -webkit-box;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    -webkit-box-orient: vertical;
  }
  .prog {
    font-size: 11px;
    color: var(--ink-3);
  }
  .done .prog {
    color: #ffcf5a;
  }
  .coin,
  .coin-btn {
    display: inline-flex;
    gap: 5px;
    align-items: center;
    flex: none;
    padding: 4px 9px 4px 4px;
    border-radius: 99px;
    font-family: var(--f-mono);
    font-size: 12px;
    font-weight: 800;
    color: #ffd98a;
    background: rgba(255, 190, 80, 0.1);
  }
  .coin.dim {
    color: var(--ink-3);
    background: var(--fill);
  }
  .c {
    display: grid;
    place-items: center;
    width: 20px;
    height: 20px;
    border-radius: 50%;
    color: #1b1206;
    background: radial-gradient(circle at 35% 30%, #fff2c2, #ffcf5a 45%, #d98a2b);
    box-shadow: inset 0 -1px 0 rgba(0, 0, 0, 0.25);
  }
  .coin-btn {
    color: #1b1206;
    background: linear-gradient(140deg, #ffe08a, #ffb84d);
    box-shadow: 0 4px 14px rgba(255, 170, 60, 0.35);
  }
  .coin-btn .c {
    background: radial-gradient(circle at 35% 30%, #fffbe8, #fff2c2 50%, #ffcf5a);
  }
  .coin-btn:hover {
    filter: brightness(1.06);
  }
  @keyframes sheen {
    0%,
    55% {
      transform: translateX(-100%);
    }
    100% {
      transform: translateX(100%);
    }
  }
  @media (prefers-reduced-motion: reduce) {
    .tile.done::after {
      animation-duration: 8s;
    }
  }
  :global(:root[data-gfx='low']) .tile.done::after {
    animation: none;
    display: none;
  }
</style>
