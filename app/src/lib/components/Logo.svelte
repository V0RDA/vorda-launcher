<script lang="ts">
  // Куб VORDA (контурный, из branding-archive/cube-2026-11). assemble — сборка граней на заставке.
  // winter — снег на верхней грани (зимняя тема, docs/ideas/winter-2026.md). 03.12 владелец: снег «нереалистичный» —
  // была одна плоская плашка. Теперь объёмный сугроб: подушка сверху с бликом, видимая толщина снега по передним
  // рёбрам с голубой тенью, неровный нависающий край, сосульки и тень снега на гранях; сбоку набок — новогодняя
  // шапка с помпоном. Всё крупными формами, чтобы читалось на 20–26 px.
  let { size = 26, assemble = false, winter = false }: { size?: number; assemble?: boolean; winter?: boolean } = $props();
  const uid = $props.id();
</script>

<svg class="logo" class:assemble width={size} height={size} viewBox="0 0 64 64" fill="none" aria-hidden="true">
  {#if winter}
    <defs>
      <linearGradient id="{uid}-top" x1="20" y1="4" x2="40" y2="32" gradientUnits="userSpaceOnUse">
        <stop offset="0" stop-color="#ffffff" />
        <stop offset="0.65" stop-color="#eef6fd" />
        <stop offset="1" stop-color="#d9eaf8" />
      </linearGradient>
      <linearGradient id="{uid}-side" x1="0" y1="18" x2="0" y2="38" gradientUnits="userSpaceOnUse">
        <stop offset="0" stop-color="#e3f0fb" />
        <stop offset="1" stop-color="#a9cbe8" />
      </linearGradient>
      <linearGradient id="{uid}-ice" x1="0" y1="0" x2="0" y2="1">
        <stop offset="0" stop-color="#f2f9ff" />
        <stop offset="1" stop-color="#9fd3f7" stop-opacity="0.55" />
      </linearGradient>
      <linearGradient id="{uid}-hat" x1="0" y1="0" x2="1" y2="1">
        <stop offset="0" stop-color="#ff5a5f" />
        <stop offset="1" stop-color="#c81d2f" />
      </linearGradient>
    </defs>
  {/if}
  <g stroke="var(--brand)" stroke-width="4" stroke-linecap="round" stroke-linejoin="round">
    <path class="f t" d="M32 7 55 20.25 32 33.75 9 20.25Z" />
    <path class="f l" d="M9 20.25 32 33.75V60L9 46.75Z" />
    <path class="f r" d="M55 20.25 32 33.75V60l23-13.25Z" />
  </g>
  {#if winter}
    <g class="snow">
      <!-- тень снега на боковых гранях: голубая полоса под нависающим краем -->
      <path class="shade" d="M8.6 23.6 32 37.4 55.4 23.6V27L32 40.6 8.6 27Z" />
      <!-- толщина сугроба по передним рёбрам: неровный низ, капли наплыва -->
      <path
        fill="url(#{uid}-side)"
        d="M5.6 18.4 32 33.4 58.4 18.4 58.6 22.4Q58 24.8 55.6 24.6 54.6 25.8 53 25.6 51.4 28.6 48.6 27.6 47.4 28.8 45.6 29.2 44.2 31.6 41.6 31 39.4 31.6 37.8 33.2 35.6 37.8 32 37.8 29.2 37.4 28.4 35.2 26.6 33.4 24.4 33.4 22.8 34.6 21.4 32.2 19.6 30.4 17.4 30 15.6 29.6 14.6 28 12.4 28.4 11.2 26 9.4 24.4 7.6 24.2 5.4 23.4 5.4 21.4Z"
      />
      <!-- верх сугроба: пышная подушка выше рёбер куба, неровный край с буграми -->
      <path
        fill="url(#{uid}-top)"
        d="M5.4 18.6Q4.6 16.4 7.4 15.4 10.5 12.4 13.2 12.1 16.2 9.6 19.6 8.6 23 6 26 5.1 28.6 2.6 32 2.6 35.8 2.4 37.8 4.6 41.6 5.4 44 7.6 48.6 9 51 11.4 55.4 12.6 56.6 15.4 59.4 16.4 58.6 18.6 58.2 20 56 20.4 46 25.4 42.4 28 38.6 29.6 35.4 32.4 32 34.6 28.6 32.4 25.4 30.6 21.6 28.8 15.4 24.4 8 20.4 5.8 20 5.4 18.6Z"
      />
      <!-- мягкие бугры и блик на свету -->
      <path class="hl" d="M13.6 16.2Q18.4 12.6 24.6 10.2" />
      <path class="hl soft" d="M36.4 8.2Q41.6 10.2 45.6 13" />
      <!-- сосульки с передних рёбер -->
      <path fill="url(#{uid}-ice)" d="M14 28.2 16.8 29.2 15.4 34.6Z M23.6 33 26.4 33.8 24.9 40Z M39.6 32.2 42.2 31 41 37Z M48.6 28 51.2 27.2 50 31.8Z" />
    </g>
    <!-- новогодняя шапка набок на дальнем углу: кончик свисает вправо, помпон -->
    <g class="hat" transform="rotate(-12 38 7)">
      <path fill="url(#{uid}-hat)" d="M30.4 8.4Q32.4-1 42-2.4 48.6-3 51.6 1.6 46.4.6 44.4 4.6 43.6 6.4 45 8.4Z" />
      <rect class="fur" x="28.8" y="6.4" width="17.6" height="5" rx="2.5" />
      <circle class="fur" cx="52.4" cy="2.6" r="3.2" />
    </g>
  {/if}
</svg>

<style>
  .logo {
    display: block;
    flex: none;
    overflow: visible;
  }
  .shade {
    fill: rgba(120, 170, 215, 0.38);
  }
  .hl {
    stroke: #fff;
    stroke-width: 2.4;
    stroke-linecap: round;
    opacity: 0.95;
  }
  .hl.soft {
    stroke-width: 1.8;
    opacity: 0.7;
  }
  .fur {
    fill: #f6fbff;
    stroke: rgba(160, 195, 225, 0.8);
    stroke-width: 0.8;
  }
  .snow {
    filter: drop-shadow(0 1px 0.6px rgba(20, 50, 90, 0.35));
  }
  .hat {
    filter: drop-shadow(0 1px 0.8px rgba(60, 0, 10, 0.4));
  }
  .f.t {
    fill: rgba(91, 198, 250, 0.16);
  }
  .f.l {
    fill: rgba(91, 198, 250, 0.06);
  }
  .f.r {
    fill: rgba(91, 198, 250, 0.1);
  }
  .assemble .f {
    transform-box: fill-box;
    transform-origin: center;
    animation: face 0.9s var(--ease) both;
  }
  .assemble .t {
    --from: translate(0, -14px);
    animation-delay: 0.15s;
  }
  .assemble .l {
    --from: translate(-12px, 8px);
    animation-delay: 0.32s;
  }
  .assemble .r {
    --from: translate(12px, 8px);
    animation-delay: 0.49s;
  }
  @keyframes face {
    from {
      opacity: 0;
      transform: var(--from);
    }
    to {
      opacity: 1;
      transform: none;
    }
  }
</style>
