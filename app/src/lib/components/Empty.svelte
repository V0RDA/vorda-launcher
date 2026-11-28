<script lang="ts" module>
  import type { IconName } from '../icons/icons';
  /** Сцена пустого состояния — своя для каждого места (OWNER-22-11, L16: вместо «значка на земляном блоке»). */
  export type EmptyArt = 'portal' | 'chest' | 'spyglass' | 'campfire' | 'pals' | 'banner' | 'moon' | 'done' | 'cable' | 'hourglass' | 'slots';
  const BY_ICON: Partial<Record<IconName, EmptyArt>> = {
    worlds: 'portal',
    globe: 'portal',
    library: 'chest',
    packs: 'chest',
    search: 'spyglass',
    friends: 'pals',
    userPlus: 'pals',
    gamepad: 'banner',
    party: 'banner',
    bell: 'moon',
    check: 'done',
    alert: 'cable',
    history: 'hourglass',
    puzzle: 'slots',
  };
  export const artFor = (icon: IconName): EmptyArt => BY_ICON[icon] ?? 'slots';
</script>

<script lang="ts">
  // Пустое состояние: всегда объясняет, что случилось, и даёт действие.
  // Сцена — маленький пиксельный рисунок по смыслу места (портал без огня — «миров нет», сундук — «библиотека пустая»,
  // персонаж машет рядом с пустым местом для друга — «друзей нет»…). Живёт на CSS: 1–2 лёгких анимации transform/opacity;
  // на «Для слабых ПК» и при «Меньше движения» — статичный кадр.
  import Icon from '../icons/Icon.svelte';

  let {
    icon,
    title,
    text,
    action,
    second,
    art = undefined,
  }: {
    icon: IconName;
    title: string;
    text?: string;
    action?: { label: string; icon?: IconName; run: () => void };
    second?: { label: string; run: () => void };
    /** Своя сцена; по умолчанию — по значку */
    art?: EmptyArt;
  } = $props();

  const scene = $derived(art ?? artFor(icon));
</script>

<div class="empty">
  <span class="ill" aria-hidden="true">
    <svg viewBox="0 0 56 36" width="168" height="108" shape-rendering="crispEdges">
      {#if scene === 'portal'}
        <!-- Портал без огня: миров сейчас нет, но рамка стоит -->
        <g class="stars"><rect x="5" y="4" width="1" height="1" /><rect x="13" y="10" width="1" height="1" /><rect x="47" y="5" width="1" height="1" /><rect x="42" y="13" width="1" height="1" /><rect x="51" y="19" width="1" height="1" /><rect x="7" y="18" width="1" height="1" /></g>
        <rect x="8" y="30" width="40" height="1" fill="#3a3d4a" /><rect x="8" y="31" width="40" height="3" fill="#25272f" />
        <g fill="#1b1d24"><rect x="16" y="31" width="1" height="3" /><rect x="24" y="31" width="1" height="3" /><rect x="32" y="31" width="1" height="3" /><rect x="40" y="31" width="1" height="3" /></g>
        <rect x="23" y="10" width="10" height="16" fill="#0c0a13" />
        <rect class="glow" x="23" y="10" width="10" height="16" />
        <g fill="#261d3b"><rect x="19" y="6" width="4" height="24" /><rect x="33" y="6" width="4" height="24" /><rect x="23" y="6" width="10" height="4" /><rect x="23" y="26" width="10" height="4" /></g>
        <g fill="#3d3061"><rect x="19" y="6" width="18" height="1" /><rect x="19" y="6" width="1" height="24" /><rect x="33" y="10" width="1" height="16" /><rect x="23" y="26" width="10" height="1" /></g>
        <g fill="#140f21"><rect x="19" y="14" width="4" height="1" /><rect x="19" y="22" width="4" height="1" /><rect x="33" y="14" width="4" height="1" /><rect x="33" y="22" width="4" height="1" /><rect x="28" y="6" width="1" height="4" /><rect x="28" y="26" width="1" height="4" /></g>
        <g class="motes"><rect x="25" y="24" width="1" height="1" /><rect x="29" y="25" width="1" height="1" /><rect x="31" y="23" width="1" height="1" /></g>
      {:else if scene === 'chest'}
        <!-- Сундук: сюда лягут сборки -->
        <rect x="14" y="32" width="28" height="1" fill="rgba(0,0,0,.45)" />
        <rect x="16" y="18" width="24" height="14" fill="#7a4f27" />
        <g fill="#5c3a1b"><rect x="17" y="23" width="22" height="1" /><rect x="17" y="27" width="22" height="1" /><rect x="16" y="30" width="24" height="2" /></g>
        <g fill="#3b2410"><rect x="16" y="18" width="1" height="14" /><rect x="39" y="18" width="1" height="14" /></g>
        <rect class="inner" x="17" y="17" width="22" height="2" />
        <g class="lid">
          <rect x="16" y="11" width="24" height="7" fill="#8d5d2f" />
          <rect x="16" y="11" width="24" height="1" fill="#a8743f" />
          <rect x="16" y="17" width="24" height="1" fill="#3b2410" />
          <g fill="#3b2410"><rect x="16" y="11" width="1" height="7" /><rect x="39" y="11" width="1" height="7" /></g>
          <rect x="26" y="15" width="4" height="5" fill="#cfc9bd" /><rect x="27" y="17" width="2" height="2" fill="#8d877c" />
        </g>
        <g class="sparks"><rect x="22" y="16" width="1" height="1" /><rect x="28" y="16" width="1" height="1" /><rect x="34" y="16" width="1" height="1" /></g>
      {:else if scene === 'spyglass'}
        <!-- Лупа ищет и не находит -->
        <g fill="rgba(255,255,255,.14)">{#each [6, 10, 14, 18, 22, 26, 30, 34, 38, 42, 46] as x (x)}<rect {x} y="32" width="2" height="1" />{/each}</g>
        <rect x="8" y="28" width="4" height="4" fill="#3b3e4b" /><rect x="8" y="28" width="4" height="1" fill="#4d5160" />
        <rect x="44" y="26" width="5" height="6" fill="#33363f" /><rect x="44" y="26" width="5" height="1" fill="#4d5160" />
        <g class="scan">
          <g fill="#8a5a33"><rect x="33" y="19" width="2" height="2" /><rect x="35" y="21" width="2" height="2" /><rect x="37" y="23" width="2" height="2" /><rect x="39" y="25" width="2" height="2" /></g>
          <rect x="22" y="8" width="12" height="12" fill="rgba(91,198,250,.12)" />
          <g fill="#c9ced8"><rect x="24" y="6" width="8" height="2" /><rect x="24" y="20" width="8" height="2" /><rect x="20" y="10" width="2" height="8" /><rect x="34" y="10" width="2" height="8" /><rect x="22" y="8" width="2" height="2" /><rect x="32" y="8" width="2" height="2" /><rect x="22" y="18" width="2" height="2" /><rect x="32" y="18" width="2" height="2" /></g>
          <g class="q"><rect x="27" y="10" width="2" height="1" /><rect x="26" y="11" width="1" height="1" /><rect x="29" y="11" width="1" height="2" /><rect x="28" y="13" width="1" height="1" /><rect x="27" y="14" width="1" height="2" /><rect x="27" y="17" width="1" height="1" /></g>
          <rect x="24" y="10" width="1" height="2" fill="rgba(255,255,255,.55)" />
        </g>
      {:else if scene === 'campfire'}
        <!-- Костёр и пустые брёвна: позови друзей -->
        <rect class="heat" x="12" y="30" width="32" height="3" />
        <g fill="#5a3a22"><rect x="2" y="28" width="11" height="4" /><rect x="43" y="28" width="11" height="4" /></g>
        <g fill="#7a5030"><rect x="2" y="28" width="11" height="1" /><rect x="43" y="28" width="11" height="1" /></g>
        <g fill="#a0754a"><rect x="2" y="29" width="1" height="2" /><rect x="53" y="29" width="1" height="2" /></g>
        <g class="flame">
          <g fill="#ef7f36"><rect x="27" y="11" width="2" height="2" /><rect x="26" y="13" width="4" height="2" /><rect x="25" y="15" width="6" height="2" /><rect x="24" y="17" width="8" height="3" /><rect x="23" y="20" width="10" height="6" /><rect x="31" y="14" width="1" height="2" /></g>
          <g fill="#ffd36b"><rect x="27" y="16" width="2" height="2" /><rect x="26" y="18" width="4" height="3" /><rect x="25" y="21" width="6" height="5" /></g>
          <rect x="27" y="22" width="2" height="4" fill="#fff4cc" />
        </g>
        <rect x="20" y="27" width="16" height="3" fill="#6b4426" /><rect x="22" y="26" width="12" height="2" fill="#7d5230" />
        <g fill="#a0754a"><rect x="20" y="28" width="1" height="2" /><rect x="35" y="28" width="1" height="2" /></g>
        <g class="embers"><rect x="25" y="10" width="1" height="1" /><rect x="30" y="9" width="1" height="1" /><rect x="28" y="7" width="1" height="1" /></g>
      {:else if scene === 'pals'}
        <!-- Друзья: твой персонаж машет, рядом — пунктирное место для друга с плюсом, между ними всплывает сердечко -->
        <rect x="6" y="32" width="44" height="1" fill="#2f323d" />
        <rect x="12" y="32" width="13" height="1" fill="rgba(0,0,0,.45)" />
        <g fill="#2f3a5c"><rect x="15" y="25" width="3" height="7" /><rect x="19" y="25" width="3" height="7" /></g>
        <g fill="#1c2233"><rect x="15" y="31" width="3" height="1" /><rect x="19" y="31" width="3" height="1" /></g>
        <rect class="shirt" x="15" y="15" width="7" height="10" />
        <rect x="15" y="23" width="7" height="2" fill="rgba(0,0,0,.22)" />
        <rect x="18" y="16" width="1" height="6" fill="rgba(255,255,255,.18)" />
        <rect class="shirt" x="22" y="15" width="2" height="9" /><rect x="22" y="24" width="2" height="1" fill="#d9a27a" />
        <g class="wave"><rect class="shirt" x="12" y="9" width="2" height="7" /><rect x="12" y="7" width="2" height="2" fill="#d9a27a" /></g>
        <rect x="14" y="6" width="9" height="9" fill="#d9a27a" />
        <rect x="14" y="6" width="9" height="3" fill="#4a2f1d" /><rect x="14" y="9" width="1" height="2" fill="#4a2f1d" /><rect x="22" y="9" width="1" height="1" fill="#4a2f1d" />
        <g fill="#20242e"><rect x="16" y="11" width="2" height="1" /><rect x="20" y="11" width="2" height="1" /></g>
        <rect x="18" y="13" width="2" height="1" fill="#8a4b35" />
        <g class="ghost" fill="none" stroke="currentColor" stroke-width="1" stroke-dasharray="1 1">
          <rect x="33.5" y="6.5" width="8" height="8" /><rect x="34.5" y="15.5" width="6" height="9" /><rect x="34.5" y="25.5" width="6" height="6" />
        </g>
        <g class="plus"><rect x="37" y="8" width="1" height="5" /><rect x="35" y="10" width="5" height="1" /></g>
        <rect x="32" y="32" width="11" height="1" fill="rgba(0,0,0,.3)" />
        <g class="heart" fill="#ff6b8a"><rect x="26" y="12" width="2" height="1" /><rect x="29" y="12" width="2" height="1" /><rect x="25" y="13" width="7" height="2" /><rect x="26" y="15" width="5" height="1" /><rect x="27" y="16" width="3" height="1" /><rect x="28" y="17" width="1" height="1" /></g>
        <rect x="26" y="13" width="1" height="1" fill="rgba(255,255,255,.7)" class="heart" />
      {:else if scene === 'banner'}
        <!-- Флаг на холме: собери свою компанию -->
        <rect x="4" y="30" width="48" height="6" fill="#22242c" /><rect x="4" y="30" width="48" height="1" fill="#2f323d" />
        <rect x="18" y="28" width="20" height="2" fill="#22242c" /><rect x="18" y="28" width="20" height="1" fill="#2f323d" />
        <rect x="26" y="6" width="2" height="22" fill="#9a9aa6" /><rect x="25" y="4" width="4" height="2" fill="#d6d3cb" />
        <g class="flag">
          <rect x="28" y="7" width="15" height="10" />
          <rect x="28" y="15" width="15" height="2" fill="rgba(0,0,0,.22)" />
          <g fill="rgba(11,11,14,.6)"><rect x="34" y="9" width="2" height="5" /><rect x="32" y="10" width="6" height="2" /></g>
        </g>
        <g class="stars"><rect x="8" y="8" width="1" height="1" /><rect x="47" y="21" width="1" height="1" /><rect x="12" y="20" width="1" height="1" /></g>
      {:else if scene === 'moon'}
        <!-- Луна и «z-z-z»: всё спокойно -->
        <g class="stars"><rect x="8" y="6" width="1" height="1" /><rect x="16" y="20" width="1" height="1" /><rect x="45" y="26" width="1" height="1" /><rect x="50" y="9" width="1" height="1" /><rect x="6" y="27" width="1" height="1" /></g>
        <g fill="#f2e6c2"><rect x="24" y="5" width="3" height="1" /><rect x="22" y="6" width="4" height="1" /><rect x="21" y="7" width="4" height="1" /><rect x="20" y="8" width="4" height="2" /><rect x="19" y="10" width="5" height="4" /><rect x="19" y="14" width="6" height="1" /><rect x="19" y="15" width="7" height="1" /><rect x="20" y="16" width="7" height="1" /><rect x="20" y="17" width="8" height="1" /><rect x="21" y="18" width="12" height="1" /><rect x="22" y="19" width="10" height="1" /><rect x="24" y="20" width="6" height="1" /></g>
        <g fill="#c9bc95"><rect x="21" y="12" width="1" height="2" /><rect x="23" y="18" width="1" height="1" /></g>
        <g class="zz">
          <g class="z z1"><rect x="31" y="14" width="4" height="1" /><rect x="33" y="15" width="1" height="1" /><rect x="32" y="16" width="1" height="1" /><rect x="31" y="17" width="4" height="1" /></g>
          <g class="z z2"><rect x="37" y="8" width="5" height="1" /><rect x="40" y="9" width="1" height="1" /><rect x="39" y="10" width="1" height="1" /><rect x="38" y="11" width="1" height="1" /><rect x="37" y="12" width="5" height="1" /></g>
        </g>
      {:else if scene === 'done'}
        <!-- Галочка с искрами: всё в порядке -->
        <rect class="ring" x="17" y="5" width="22" height="22" />
        <rect x="20" y="6" width="16" height="20" fill="#143029" /><rect x="18" y="8" width="20" height="16" fill="#143029" />
        <rect x="20" y="6" width="16" height="1" fill="#1f4a3f" /><rect x="18" y="8" width="1" height="16" fill="#1f4a3f" />
        <g class="tick"><rect x="22" y="15" width="2" height="2" /><rect x="24" y="17" width="2" height="2" /><rect x="26" y="19" width="2" height="2" /><rect x="28" y="17" width="2" height="2" /><rect x="30" y="15" width="2" height="2" /><rect x="32" y="13" width="2" height="2" /><rect x="34" y="11" width="2" height="2" /></g>
        <rect x="20" y="31" width="16" height="1" fill="rgba(0,0,0,.4)" />
        <g class="spark s1"><rect x="10" y="8" width="1" height="3" /><rect x="9" y="9" width="3" height="1" /></g>
        <g class="spark s2"><rect x="46" y="6" width="1" height="3" /><rect x="45" y="7" width="3" height="1" /></g>
        <g class="spark s3"><rect x="45" y="22" width="1" height="3" /><rect x="44" y="23" width="3" height="1" /></g>
        <g class="spark s4"><rect x="11" y="22" width="1" height="3" /><rect x="10" y="23" width="3" height="1" /></g>
      {:else if scene === 'cable'}
        <!-- Выдернутый кабель: не загрузилось -->
        <rect x="0" y="20" width="18" height="2" fill="#474b58" /><rect x="40" y="20" width="16" height="2" fill="#474b58" />
        <g class="plug"><rect x="14" y="15" width="8" height="12" fill="#8b8f9c" /><rect x="14" y="15" width="8" height="1" fill="#aeb2bd" /><g fill="#cdd0d8"><rect x="22" y="17" width="4" height="2" /><rect x="22" y="23" width="4" height="2" /></g></g>
        <rect x="33" y="14" width="8" height="14" fill="#5d6170" /><rect x="33" y="14" width="8" height="1" fill="#777b8a" />
        <g fill="#16171c"><rect x="33" y="17" width="2" height="2" /><rect x="33" y="23" width="2" height="2" /></g>
        <g class="zap"><rect x="28" y="16" width="1" height="2" /><rect x="29" y="18" width="1" height="1" /><rect x="28" y="19" width="1" height="2" /><rect x="30" y="23" width="1" height="1" /><rect x="29" y="25" width="1" height="1" /></g>
        <rect x="12" y="31" width="32" height="1" fill="rgba(0,0,0,.35)" />
      {:else if scene === 'hourglass'}
        <!-- Песочные часы: снимков ещё нет -->
        <g fill="#8a5a33"><rect x="17" y="3" width="22" height="2" /><rect x="17" y="29" width="22" height="2" /></g>
        <g fill="#6b4426"><rect x="18" y="5" width="2" height="24" /><rect x="36" y="5" width="2" height="24" /></g>
        <g fill="rgba(160,200,255,.1)"><rect x="22" y="5" width="12" height="4" /><rect x="24" y="9" width="8" height="3" /><rect x="26" y="12" width="4" height="3" /><rect x="27" y="15" width="2" height="4" /><rect x="26" y="19" width="4" height="3" /><rect x="24" y="22" width="8" height="3" /><rect x="22" y="25" width="12" height="4" /></g>
        <g fill="#e6bf72"><rect x="23" y="7" width="10" height="2" /><rect x="25" y="9" width="6" height="2" /><rect x="27" y="11" width="2" height="2" /><rect x="25" y="25" width="6" height="2" /><rect x="23" y="27" width="10" height="2" /></g>
        <g class="sand" fill="#e6bf72"><rect x="28" y="13" width="1" height="1" /><rect x="28" y="16" width="1" height="1" /><rect x="28" y="19" width="1" height="1" /><rect x="28" y="22" width="1" height="1" /></g>
        <rect x="16" y="32" width="24" height="1" fill="rgba(0,0,0,.4)" />
      {:else}
        <!-- Пустые ячейки инвентаря и рамка выбора -->
        {#each [3, 13, 23, 33, 43] as x (x)}
          <rect {x} y="13" width="10" height="10" fill="#14151b" />
          <rect x={x + 1} y="14" width="8" height="8" fill="#272932" />
          <rect x={x + 1} y="14" width="8" height="1" fill="#1b1c23" /><rect x={x + 1} y="14" width="1" height="8" fill="#1b1c23" />
          <rect x={x + 1} y="21" width="8" height="1" fill="#383b47" /><rect x={x + 8} y="14" width="1" height="8" fill="#383b47" />
        {/each}
        <g class="sel"><rect x="2" y="12" width="12" height="1" /><rect x="2" y="23" width="12" height="1" /><rect x="2" y="12" width="1" height="12" /><rect x="13" y="12" width="1" height="12" /></g>
      {/if}
    </svg>
    {#if scene === 'slots'}<span class="ic"><Icon name={icon} size={20} /></span>{/if}
  </span>
  <h3 class="disp">{title}</h3>
  {#if text}<p>{text}</p>{/if}
  {#if action || second}
    <div class="acts">
      {#if action}<button class="btn primary fx" onclick={action.run}>{#if action.icon}<Icon name={action.icon} size={18} />{/if}{action.label}</button>{/if}
      {#if second}<button class="btn glass fx" onclick={second.run}>{second.label}</button>{/if}
    </div>
  {/if}
</div>

<style>
  .empty {
    display: grid;
    justify-items: center;
    text-align: center;
    gap: 10px;
    padding: 40px 24px;
    animation: up var(--t-panel) var(--ease-in) both;
  }
  .ill {
    position: relative;
    display: block;
    width: 168px;
    height: 108px;
    margin-bottom: 2px;
  }
  svg {
    display: block;
    overflow: visible;
  }
  svg :global(*) {
    transform-box: fill-box;
  }
  h3 {
    font-size: 20px;
    font-weight: 700;
  }
  p {
    max-width: 420px;
    color: var(--ink-3);
  }
  .acts {
    display: flex;
    flex-wrap: wrap;
    justify-content: center;
    gap: 10px;
    margin-top: 10px;
  }

  /* --- общие --- */
  .stars rect {
    fill: var(--ink-3);
    animation: tw 3.4s ease-in-out infinite;
  }
  .stars rect:nth-child(2n) {
    animation-delay: -1.2s;
  }
  .stars rect:nth-child(3n) {
    animation-delay: -2.3s;
  }
  @keyframes tw {
    0%,
    100% {
      opacity: 0.9;
    }
    50% {
      opacity: 0.2;
    }
  }

  /* --- портал --- */
  .glow {
    fill: var(--ac);
    opacity: 0.06;
    animation: glow 4s ease-in-out infinite;
  }
  @keyframes glow {
    0%,
    100% {
      opacity: 0.06;
    }
    50% {
      opacity: 0.2;
    }
  }
  .motes rect {
    fill: var(--ac);
    animation: rise 3.2s ease-out infinite;
  }
  .motes rect:nth-child(2) {
    animation-delay: -1.1s;
  }
  .motes rect:nth-child(3) {
    animation-delay: -2.2s;
  }
  @keyframes rise {
    0% {
      transform: translateY(0);
      opacity: 0;
    }
    20% {
      opacity: 1;
    }
    100% {
      transform: translateY(-12px);
      opacity: 0;
    }
  }

  /* --- сундук: крышка приоткрывается, из щели — искры --- */
  .lid {
    transform-origin: left bottom;
    animation: lid 4.8s var(--ease) infinite;
  }
  @keyframes lid {
    0%,
    62%,
    100% {
      transform: none;
    }
    72% {
      transform: translateY(-1px) rotate(-9deg);
    }
    84% {
      transform: translateY(-1px) rotate(-6deg);
    }
  }
  .inner {
    fill: var(--ac);
    opacity: 0;
    animation: inner 4.8s ease-in-out infinite;
  }
  @keyframes inner {
    0%,
    62%,
    94%,
    100% {
      opacity: 0;
    }
    72%,
    84% {
      opacity: 0.7;
    }
  }
  .sparks rect {
    fill: var(--ac);
    opacity: 0;
    animation: chest-spark 4.8s ease-out infinite;
  }
  .sparks rect:nth-child(2) {
    animation-delay: 0.15s;
  }
  .sparks rect:nth-child(3) {
    animation-delay: 0.3s;
  }
  @keyframes chest-spark {
    0%,
    66% {
      opacity: 0;
      transform: none;
    }
    74% {
      opacity: 1;
    }
    96%,
    100% {
      opacity: 0;
      transform: translateY(-9px);
    }
  }

  /* --- лупа --- */
  .scan {
    animation: scan 4.2s ease-in-out infinite;
  }
  @keyframes scan {
    0%,
    100% {
      transform: none;
    }
    30% {
      transform: translate(-9px, 2px) rotate(-4deg);
    }
    65% {
      transform: translate(8px, 1px) rotate(3deg);
    }
  }
  .q rect {
    fill: var(--ac);
  }

  /* --- костёр --- */
  .flame {
    transform-origin: center bottom;
    animation: flame 0.9s ease-in-out infinite alternate;
  }
  @keyframes flame {
    0% {
      transform: none;
    }
    50% {
      transform: scale(0.96, 1.07) skewX(-2deg);
    }
    100% {
      transform: scale(1.03, 0.94) skewX(2deg);
    }
  }
  .heat {
    fill: #ef7f36;
    opacity: 0.12;
    animation: glow-heat 1.8s ease-in-out infinite alternate;
  }
  @keyframes glow-heat {
    to {
      opacity: 0.22;
    }
  }
  .embers rect {
    fill: #ffb36b;
    animation: rise 2.4s ease-out infinite;
  }
  .embers rect:nth-child(2) {
    animation-delay: -0.8s;
  }
  .embers rect:nth-child(3) {
    animation-delay: -1.6s;
  }

  /* --- друзья: машет рукой, место для друга мигает, сердечко всплывает --- */
  .shirt {
    fill: var(--ac);
  }
  .wave {
    transform-origin: center bottom;
    animation: hello 2.4s ease-in-out infinite;
  }
  @keyframes hello {
    0%,
    40%,
    100% {
      transform: none;
    }
    50% {
      transform: rotate(-18deg);
    }
    60% {
      transform: rotate(10deg);
    }
    70% {
      transform: rotate(-14deg);
    }
    80% {
      transform: rotate(4deg);
    }
  }
  .ghost {
    color: var(--ink-3);
    animation: ghost 2.4s ease-in-out infinite;
  }
  @keyframes ghost {
    0%,
    100% {
      opacity: 0.35;
    }
    50% {
      opacity: 0.85;
    }
  }
  .plus {
    fill: var(--ac);
    transform-origin: center;
    animation: twinkle 2.4s ease-in-out infinite;
  }
  .heart {
    animation: heart 2.4s ease-out infinite;
  }
  @keyframes heart {
    0%,
    45% {
      transform: translateY(3px) scale(0.6);
      opacity: 0;
    }
    60% {
      transform: none;
      opacity: 1;
    }
    100% {
      transform: translateY(-6px);
      opacity: 0;
    }
  }

  /* --- флаг --- */
  .flag rect:first-child {
    fill: var(--ac);
  }
  .flag {
    transform-origin: left center;
    animation: wave 2.6s ease-in-out infinite;
  }
  @keyframes wave {
    0%,
    100% {
      transform: none;
    }
    35% {
      transform: skewY(5deg) scaleX(0.95);
    }
    70% {
      transform: skewY(-3deg) scaleX(0.98);
    }
  }

  /* --- луна --- */
  .z {
    fill: var(--ink-2);
    animation: zz 3.6s ease-in-out infinite;
  }
  .z2 {
    animation-delay: -1.8s;
  }
  @keyframes zz {
    0%,
    100% {
      transform: none;
      opacity: 0.9;
    }
    50% {
      transform: translate(2px, -3px);
      opacity: 0.35;
    }
  }

  /* --- галочка --- */
  .tick rect {
    fill: var(--ok);
  }
  .ring {
    fill: none;
    stroke: var(--ok);
    stroke-width: 1;
    transform-origin: center;
    opacity: 0;
    animation: ring 3s ease-out infinite;
  }
  @keyframes ring {
    0% {
      transform: scale(0.9);
      opacity: 0.5;
    }
    70%,
    100% {
      transform: scale(1.35);
      opacity: 0;
    }
  }
  .spark rect {
    fill: var(--ok);
  }
  .spark {
    transform-origin: center;
    animation: twinkle 2.4s ease-in-out infinite;
  }
  .s2 {
    animation-delay: -0.6s;
  }
  .s3 {
    animation-delay: -1.2s;
  }
  .s4 {
    animation-delay: -1.8s;
  }
  @keyframes twinkle {
    0%,
    100% {
      transform: scale(1);
      opacity: 0.9;
    }
    50% {
      transform: scale(0.4);
      opacity: 0.3;
    }
  }

  /* --- кабель --- */
  .plug {
    animation: plug 2.8s ease-in-out infinite;
  }
  @keyframes plug {
    0%,
    100% {
      transform: none;
    }
    50% {
      transform: translateX(-1px);
    }
  }
  .zap rect {
    fill: var(--warn);
  }
  .zap {
    animation: zap 2.8s steps(1) infinite;
  }
  @keyframes zap {
    0%,
    100% {
      opacity: 1;
    }
    10%,
    55% {
      opacity: 0;
    }
    60% {
      opacity: 1;
    }
    66% {
      opacity: 0;
    }
  }

  /* --- песочные часы --- */
  .sand {
    animation: sand 0.9s linear infinite;
  }
  @keyframes sand {
    from {
      transform: translateY(-1px);
    }
    to {
      transform: translateY(2px);
    }
  }

  /* --- ячейки --- */
  .sel rect {
    fill: var(--ac);
  }
  .sel {
    animation: sel 5s steps(1) infinite;
  }
  @keyframes sel {
    0%,
    100% {
      transform: translateX(20px);
    }
    20% {
      transform: translateX(30px);
    }
    40% {
      transform: translateX(10px);
    }
    60% {
      transform: translateX(0);
    }
    80% {
      transform: translateX(40px);
    }
  }
  .ic {
    position: absolute;
    left: 50%;
    top: 50%;
    transform: translate(-50%, -50%);
    color: var(--ac);
    opacity: 0.9;
  }

  /* Слабый ПК — статичный кадр */
  :global(:root[data-gfx='low']) .ill :global(*) {
    animation: none !important;
  }
</style>
