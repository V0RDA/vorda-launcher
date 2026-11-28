<script lang="ts">
  // Куб VORDA (контурный, из branding-archive/cube-2026-11). assemble — сборка граней на заставке.
  // winter — снежная шапка на верхней грани (зимняя тема, docs/ideas/winter-2026.md).
  let { size = 26, assemble = false, winter = false }: { size?: number; assemble?: boolean; winter?: boolean } = $props();
</script>

<svg class="logo" class:assemble width={size} height={size} viewBox="0 0 64 64" fill="none" aria-hidden="true">
  <g stroke="var(--brand)" stroke-width="4" stroke-linecap="round" stroke-linejoin="round">
    <path class="f t" d="M32 7 55 20.25 32 33.75 9 20.25Z" />
    <path class="f l" d="M9 20.25 32 33.75V60L9 46.75Z" />
    <path class="f r" d="M55 20.25 32 33.75V60l23-13.25Z" />
  </g>
  {#if winter}
    <path class="cap" d="M5.5 20.6 32 4.6l26.5 16q1.6 2.5-1.2 3.2-1.4 3.6-4.5 1.6L36.2 34.6q-2 4.2-4.6 1L12.4 24.6q-3.6 2.1-4.3-1.4-3.9-.5-2.6-2.6Z" />
  {/if}
</svg>

<style>
  .logo {
    display: block;
    flex: none;
    overflow: visible;
  }
  .cap {
    fill: #f4f9ff;
    stroke: rgba(150, 200, 240, 0.7);
    stroke-width: 1.2;
    stroke-linejoin: round;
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
