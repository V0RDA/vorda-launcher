<script lang="ts">
  // «Костёр» в профиле: живой костёр по состоянию (CampfireArt: горит, ждёт, тлеет, погас), поленья-страховка,
  // неделя по дням, лестница наград за рекорд с ближайшей целью и правила — коротко и без мелкого шрифта.
  import Icon from '../icons/Icon.svelte';
  import type { IconName } from '../icons/icons';
  import type { StreakInfo } from '../bridge';
  import { FIRE_TEXT, MAX_LOGS, fireOf, ladder, type Reward } from './campfire';
  import { plural } from '../workshop/catalog';
  import { go } from '../state/router.svelte';
  import CampfireArt from './CampfireArt.svelte';

  let { s, rewards, still = false }: { s: StreakInfo; rewards: Reward[]; still?: boolean } = $props();

  const f = $derived(fireOf(s));
  const lad = $derived(ladder(s.best, rewards));
  const KIND: Record<string, IconName> = { frame: 'user', cape: 'cape', emote: 'dance', wings: 'wings', theme: 'palette', aura: 'aura' };
  let rules = $state(false);
</script>

<section class="fire card panel st-{f.state}" class:still aria-labelledby="fire-h">
  <header class="ch">
    <h2 class="lbl" id="fire-h">Костёр</h2>
    <button class="rules-btn" aria-expanded={rules} onclick={() => (rules = !rules)}><Icon name="info" size={14} />Как это работает</button>
  </header>

  <div class="top">
    <div class="pit"><CampfireArt state={f.state} {still} size={124} /></div>
    <div class="now">
      <div class="big"><b class="mono">{s.days}</b><span>{plural(s.days, ['день', 'дня', 'дней'])} подряд</span></div>
      <div class="state"><span class="dot"></span>{FIRE_TEXT[f.state].title}</div>
      <p class="muted">{FIRE_TEXT[f.state].text(f, s)}</p>
      <div class="meta">
        <span title="Лучшая серия"><Icon name="trophy" size={14} />Рекорд {s.best}</span>
        <span class="logs" title="Поленья спасают серию в пропущенный день">
          {#each Array(MAX_LOGS) as _, k (k)}<i class:has={k < s.logs} class:burn={k >= s.logs - f.burn && k < s.logs}></i>{/each}
          {s.logs} из {MAX_LOGS} полен
        </span>
      </div>
    </div>
  </div>

  <ol class="week" aria-label="Последние 7 дней">
    {#each f.week as d (d.day)}
      <li class="m-{d.mark}" title={d.mark === 'lit' ? 'Засчитано' : d.mark === 'today' ? 'Сегодня — ещё не засчитано' : d.mark === 'burn' ? 'Пропуск — закроет полено' : ''}>
        <span class="cell">{#if d.mark === 'lit'}<Icon name="fire" size={14} tone="mono" />{:else if d.mark === 'burn'}<Icon name="clock" size={12} />{/if}</span>
        <small>{d.label}</small>
      </li>
    {/each}
  </ol>

  <div class="ladder">
    <div class="track" aria-hidden="true">
      <span class="fillbar" style:width="{Math.min(100, (lad.got / Math.max(1, rewards.length)) * 100 + (lad.next ? lad.progress * (100 / Math.max(1, rewards.length)) : 0))}%"></span>
    </div>
    <ol class="steps">
      {#each [...rewards].sort((a, b) => a.days - b.days) as r (r.id)}
        {@const got = s.best >= r.days}
        <li class:got class:next={lad.next?.id === r.id} title="{r.title} — {r.text}">
          <span class="ic"><Icon name={got ? (KIND[r.kind] ?? 'gift') : 'lock'} size={16} /></span>
          <b class="mono">{r.days}</b>
        </li>
      {/each}
    </ol>
    {#if lad.next}
      <div class="goal">
        <span class="gi"><Icon name={KIND[lad.next.kind] ?? 'gift'} size={18} /></span>
        <span><b>{lad.next.title}</b><span class="muted">{lad.next.text}. Ещё {lad.left} {plural(lad.left, ['день', 'дня', 'дней'])} рекорда.</span></span>
      </div>
    {:else}
      <div class="goal done"><span class="gi"><Icon name="crown" size={18} /></span><span><b>Все награды «Костра» твои</b><span class="muted">Рекорд {s.best} — легенда.</span></span></div>
    {/if}
    {#if lad.got}
      <button class="btn sm ghost fx" onclick={() => go({ name: 'workshop' })}><Icon name="shirt" size={14} />Надеть награды в Мастерской</button>
    {/if}
  </div>

  {#if rules}
    <ul class="rules">
      <li><Icon name="clock" size={14} />День засчитывается после 15 минут в любой сборке. Сутки — по Москве.</li>
      <li><Icon name="fire" size={14} />Каждый день подряд — +1 к серии. Рекорд и награды за него остаются навсегда.</li>
      <li><Icon name="shield" size={14} />Пропустил день — сгорает полено, серия живёт. Поленьев — до трёх.</li>
      <li><Icon name="friends" size={14} />Друзья (кто дружит с тобой от 3 дней) могут подкинуть полено — до двух за неделю от всех вместе. Ты им — тоже, кнопкой в списке друзей.</li>
    </ul>
  {/if}
</section>

<style>
  .fire {
    padding: 18px;
    display: grid;
    gap: 14px;
    animation: up var(--t-panel) var(--ease-in) both;
    background:
      radial-gradient(120% 70% at 12% 0%, rgba(255, 138, 60, 0.13), transparent 60%),
      var(--glass);
  }
  .st-out,
  .st-new {
    background: var(--glass);
  }
  .fire {
    position: relative;
    overflow: hidden;
  }
  .fire::before {
    content: '';
    position: absolute;
    left: -40px;
    top: -30px;
    width: 260px;
    height: 220px;
    background: radial-gradient(closest-side, rgba(255, 130, 50, 0.16), transparent);
    pointer-events: none;
    animation: warm 2.4s ease-in-out infinite;
  }
  .fire > * {
    position: relative;
  }
  .st-out::before,
  .st-new::before {
    display: none;
  }
  .st-smolder::before {
    opacity: 0.5;
  }
  .still::before {
    animation: none;
  }
  @keyframes warm {
    50% {
      transform: scale(0.94);
      opacity: 0.7;
    }
  }
  .ch {
    display: flex;
    justify-content: space-between;
    align-items: center;
  }
  .rules-btn {
    display: inline-flex;
    gap: 6px;
    align-items: center;
    font-size: 12px;
    color: var(--ink-3);
  }
  .top {
    display: flex;
    gap: 18px;
    align-items: center;
  }
  /* ----- костёр ----- */
  .pit {
    flex: none;
    margin: -14px -6px -10px -8px;
  }
  /* ----- текущее ----- */
  .now {
    flex: 1;
    display: grid;
    gap: 6px;
    min-width: 0;
  }
  .big {
    display: flex;
    align-items: baseline;
    gap: 8px;
  }
  .big b {
    font-size: 34px;
    line-height: 1;
    color: #ffb36b;
  }
  .st-out .big b,
  .st-new .big b {
    color: var(--ink-3);
  }
  .state {
    display: inline-flex;
    gap: 6px;
    align-items: center;
    font-weight: 800;
    font-size: 13px;
  }
  .dot {
    width: 8px;
    height: 8px;
    border-radius: 50%;
    background: #ff8a3c;
    box-shadow: 0 0 8px #ff8a3c;
  }
  .st-waiting .dot {
    background: var(--warn);
    box-shadow: 0 0 8px var(--warn);
  }
  .st-smolder .dot {
    background: #ff5d3c;
  }
  .st-out .dot,
  .st-new .dot {
    background: var(--ink-4);
    box-shadow: none;
  }
  .now p {
    font-size: 13px;
  }
  .meta {
    display: flex;
    flex-wrap: wrap;
    gap: 6px 16px;
    font-size: 12px;
    color: var(--ink-2);
  }
  .meta span {
    display: inline-flex;
    gap: 6px;
    align-items: center;
  }
  .logs i {
    width: 16px;
    height: 7px;
    border-radius: 2px;
    background: var(--fill-2);
  }
  .logs i.has {
    background: linear-gradient(90deg, #7a5234, #a5793f);
  }
  .logs i.burn {
    background: linear-gradient(90deg, #ff5d3c, #ffb84d);
    animation: pulse 1.2s ease-in-out infinite;
  }
  /* ----- неделя ----- */
  .week {
    display: grid;
    grid-template-columns: repeat(7, 1fr);
    gap: 6px;
    list-style: none;
  }
  .week li {
    display: grid;
    justify-items: center;
    gap: 4px;
  }
  .cell {
    display: grid;
    place-items: center;
    width: 100%;
    height: 30px;
    border-radius: 8px;
    background: var(--fill);
    color: var(--ink-4);
  }
  .m-lit .cell {
    background: linear-gradient(180deg, rgba(255, 179, 107, 0.35), rgba(255, 90, 40, 0.25));
    color: #ffd36b;
  }
  .m-today .cell {
    border: 1px dashed rgba(255, 179, 107, 0.6);
    background: none;
  }
  .m-burn .cell {
    background: rgba(255, 93, 60, 0.12);
    color: #ff8a6b;
  }
  .week small {
    font-size: 10.5px;
    color: var(--ink-3);
  }
  /* ----- награды ----- */
  .ladder {
    display: grid;
    gap: 10px;
  }
  .track {
    height: 4px;
    border-radius: 2px;
    background: var(--fill-2);
    margin: 0 14px;
  }
  .fillbar {
    display: block;
    height: 100%;
    border-radius: 2px;
    background: linear-gradient(90deg, #ff8a3c, #ffd36b);
  }
  .steps {
    display: flex;
    justify-content: space-between;
    list-style: none;
    margin-top: -24px;
  }
  .steps li {
    display: grid;
    justify-items: center;
    gap: 4px;
    font-size: 11px;
    color: var(--ink-4);
  }
  .steps .ic {
    display: grid;
    place-items: center;
    width: 30px;
    height: 30px;
    border-radius: 50%;
    background: var(--bg-3);
    border: 1px solid var(--line-2);
  }
  .steps .got {
    color: #ffb36b;
  }
  .steps .got .ic {
    background: rgba(255, 138, 60, 0.18);
    border-color: rgba(255, 138, 60, 0.6);
    color: #ffb36b;
  }
  .steps .next .ic {
    border-color: var(--ac);
    color: var(--ac);
    box-shadow: 0 0 0 3px var(--ac-soft);
  }
  .goal {
    display: flex;
    gap: 10px;
    align-items: center;
    padding: 10px 12px;
    border-radius: var(--r2);
    background: var(--fill);
    font-size: 13px;
  }
  .goal > span:last-child {
    display: grid;
  }
  .gi {
    display: grid;
    place-items: center;
    width: 36px;
    height: 36px;
    border-radius: 10px;
    background: var(--ac-soft);
    color: var(--ac);
    flex: none;
  }
  .goal.done .gi {
    background: rgba(255, 211, 107, 0.16);
    color: #ffd36b;
  }
  .rules {
    display: grid;
    gap: 8px;
    list-style: none;
    padding: 12px;
    border-radius: var(--r2);
    background: rgba(255, 255, 255, 0.03);
    font-size: 12.5px;
    color: var(--ink-2);
  }
  .rules li {
    display: flex;
    gap: 8px;
  }
  .rules :global(svg) {
    flex: none;
    margin-top: 2px;
    color: #ffb36b;
  }
  @media (prefers-reduced-motion: reduce) {
    .logs i.burn {
      animation-duration: 2.4s;
    }
  }
</style>
