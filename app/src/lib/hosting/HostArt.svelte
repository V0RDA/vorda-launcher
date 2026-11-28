<script lang="ts">
  // L15. Пиксельный «серверный блок» (рисунок, а не картинка из сети): корпус, решётка, лампочки.
  // В сети — лампочки перемигиваются, запускается — бегут по очереди, спит — тусклые и «z», ошибка — красная.
  // Только CSS (opacity/transform, steps), на data-gfx='low' и «меньше движения» стоит.
  import type { Tone } from './logic';
  let { tone = 'ok', size = 96 }: { tone?: Tone; size?: number } = $props();
</script>

<span class="art t-{tone}" style:--s="{size}px" aria-hidden="true">
  <svg viewBox="0 0 32 32" width={size} height={size} shape-rendering="crispEdges">
    <!-- тень -->
    <rect x="5" y="28" width="22" height="2" fill="rgba(0,0,0,.35)" />
    <!-- корпус: светлая грань сверху, тёмная справа -->
    <rect x="5" y="4" width="22" height="24" fill="#2a303b" />
    <rect x="5" y="4" width="22" height="2" fill="#3b4352" />
    <rect x="25" y="6" width="2" height="22" fill="#1b2029" />
    <!-- три модуля -->
    {#each [8, 15, 22] as y, i (y)}
      <rect x="7" {y} width="17" height="5" fill="#161a22" />
      <rect x="8" y={y + 1} width="9" height="1" fill="#252b36" />
      <rect x="8" y={y + 3} width="9" height="1" fill="#252b36" />
      <rect class="led l{i}" x="19" y={y + 2} width="2" height="1" />
      <rect class="led l{i} b" x="22" y={y + 2} width="1" height="1" />
    {/each}
  </svg>
  {#if tone === 'idle'}<span class="z">z</span>{/if}
</span>

<style>
  .art {
    position: relative;
    display: inline-grid;
    place-items: center;
    width: var(--s);
    height: var(--s);
    flex: none;
  }
  svg {
    display: block;
    image-rendering: pixelated;
  }
  .led {
    fill: var(--c, #3dd68c);
  }
  .t-ok {
    --c: #3dd68c;
  }
  .t-warn {
    --c: #f5b84a;
  }
  .t-bad {
    --c: #ff6b6b;
  }
  .t-idle {
    --c: #4a5263;
  }
  .t-ok .led {
    animation: blink 1.6s steps(1) infinite;
  }
  .t-ok .l1 {
    animation-delay: 0.5s;
  }
  .t-ok .l2 {
    animation-delay: 1.1s;
  }
  .t-ok .led.b {
    animation-duration: 0.9s;
  }
  /* запускается: огоньки бегут сверху вниз */
  .t-warn .led {
    animation: run 1.2s steps(1) infinite;
  }
  .t-warn .l1 {
    animation-delay: 0.4s;
  }
  .t-warn .l2 {
    animation-delay: 0.8s;
  }
  .t-bad .led {
    animation: blink 0.8s steps(1) infinite;
  }
  .z {
    position: absolute;
    right: 4%;
    top: 0;
    font: 800 calc(var(--s) * 0.2) var(--f-game, monospace);
    color: var(--ink-3);
    animation: zz 3s ease-in-out infinite;
  }
  @keyframes blink {
    0%,
    100% {
      opacity: 1;
    }
    50% {
      opacity: 0.35;
    }
  }
  @keyframes run {
    0% {
      opacity: 1;
    }
    33% {
      opacity: 0.25;
    }
  }
  @keyframes zz {
    0% {
      transform: translateY(4px);
      opacity: 0;
    }
    40% {
      opacity: 1;
    }
    100% {
      transform: translateY(-8px);
      opacity: 0;
    }
  }
  :global(:root[data-gfx='low']) .led,
  :global(:root[data-gfx='low']) .z {
    animation: none;
  }
</style>
