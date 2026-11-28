<script lang="ts">
  // Значок ворда — фирменная V VORDA: тёмная скруглённая плитка, V из двух граней (голубой → бирюза, бирюза → зелёный).
  // Нарисован по значку владельца; редкий блик — только если shine (и без «меньше движения»).
  let { size = 28, shine = false, label }: { size?: number; shine?: boolean; label?: string } = $props();
  const uid = 'vm' + Math.random().toString(36).slice(2, 8);
</script>

<span class="vm" class:shine style:width="{size}px" style:height="{size}px" style:border-radius="{Math.round(size * 0.26)}px" role={label ? 'img' : undefined} aria-label={label} aria-hidden={label ? undefined : 'true'}>
  <svg viewBox="0 0 64 64" width={size} height={size}>
    <defs>
      <linearGradient id="{uid}bg" x1="0" y1="0" x2="0" y2="1">
        <stop offset="0" stop-color="#1f2836" />
        <stop offset="1" stop-color="#0e131b" />
      </linearGradient>
      <linearGradient id="{uid}l" x1="0" y1="0" x2="0.6" y2="1">
        <stop offset="0" stop-color="#5cc8ff" />
        <stop offset="1" stop-color="#1fb39c" />
      </linearGradient>
      <linearGradient id="{uid}r" x1="1" y1="0" x2="0.4" y2="1">
        <stop offset="0" stop-color="#8be86c" />
        <stop offset="1" stop-color="#22c39a" />
      </linearGradient>
    </defs>
    <rect width="64" height="64" rx="16" fill="url(#{uid}bg)" />
    <rect x="0.75" y="0.75" width="62.5" height="62.5" rx="15.5" fill="none" stroke="#ffffff" stroke-opacity="0.08" stroke-width="1.5" />
    <!-- левая грань V -->
    <path d="M14 18h11.5L32 38.5 29.4 47h-0.2z" fill="url(#{uid}l)" />
    <path d="M14 18h11.5L32 38.5l-3.2-0.4z" fill="#ffffff" opacity="0.18" />
    <!-- правая грань V -->
    <path d="M50 18H38.5L29.4 47h5.2z" fill="url(#{uid}r)" />
    <path d="M50 18H38.5l-2.2 7z" fill="#ffffff" opacity="0.22" />
  </svg>
  {#if shine}<i class="gl" aria-hidden="true"></i>{/if}
</span>

<style>
  .vm {
    position: relative;
    display: inline-block;
    flex: none;
    overflow: hidden;
    box-shadow:
      0 4px 14px rgba(31, 179, 156, 0.25),
      inset 0 1px 0 rgba(255, 255, 255, 0.06);
  }
  .vm svg {
    display: block;
  }
  .gl {
    position: absolute;
    top: -30%;
    bottom: -30%;
    left: 0;
    width: 38%;
    background: linear-gradient(100deg, transparent, rgba(255, 255, 255, 0.35), transparent);
    transform: translateX(-180%) skewX(-18deg);
    animation: vmShine 7s 1.5s ease-in-out infinite;
  }
  @keyframes vmShine {
    0%,
    84% {
      transform: translateX(-180%) skewX(-18deg);
    }
    94%,
    100% {
      transform: translateX(340%) skewX(-18deg);
    }
  }
  @media (prefers-reduced-motion: reduce) {
    .gl {
      display: none;
    }
  }
</style>
