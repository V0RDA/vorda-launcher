<script lang="ts">
  // Открытие вещи по редкости (cosmetics-hd; концепт «Язык редкости → Открытие»): обычное — мягкое появление имени,
  // необычное — короткая вспышка, редкое — кольцо света, эпическое — встряска и веер искр, легендарное — лучи и имя
  // золотом, мифическое — темнота, вспышка, вихрь и имя по буквам. Огибающие — rarityFx.reveal (те же числа, что
  // Rarity.reveal в гардеробе мода). Один rAF на время открытия (≤ 2,8 с), потом компонент ничего не делает.
  // «Меньше движения» — не выключаем, а смягчаем: без тряски, медленнее.
  import { untrack } from 'svelte';
  import { COLORS, REVEAL, SPARKS, TITLES, hex, reveal } from './rarityFx';

  let { tier, name, ondone }: { tier: number; name: string; ondone?: () => void } = $props();

  const calm = typeof matchMedia !== 'undefined' && matchMedia('(prefers-reduced-motion: reduce)').matches;
  const slow = calm ? 1.5 : 1;
  // первый кадр — уже по уровню (дальше его пересчитывает rAF)
  let e = $state(untrack(() => reveal(tier, 0)));
  let done = $state(false);
  const color = $derived(hex(COLORS[Math.max(0, Math.min(5, tier))]));
  const letters = $derived([...name]);
  const sparks = $derived(Array.from({ length: SPARKS[tier] ?? 0 }, (_, i) => (i / Math.max(1, SPARKS[tier])) * 360 + (i % 2) * 9));

  $effect(() => {
    const t0 = performance.now();
    const end = REVEAL[tier] * slow + 0.9; // имя ещё немного держится
    let raf = 0;
    const tick = (now: number) => {
      const s = (now - t0) / 1000;
      e = reveal(tier, s / slow);
      if (calm) e[4] = 0;
      if (s < end) raf = requestAnimationFrame(tick);
      else {
        done = true;
        ondone?.();
      }
    };
    raf = requestAnimationFrame(tick);
    return () => cancelAnimationFrame(raf);
  });
</script>

{#if !done}
  <div class="rv t{tier}" style:--c={color} aria-live="polite">
    <span class="dark" style:opacity={e[6]}></span>
    {#if tier >= 4}<span class="rays" style:opacity={e[3] * 0.9}></span>{/if}
    <span class="flash" style:opacity={e[0]}></span>
    {#if tier >= 2}<span class="ring" style:opacity={e[2]} style:transform="translate(-50%,-50%) scale({0.2 + e[1] * 1.6})"></span>{/if}
    {#each sparks as a, i (i)}<i class="sp" style:--a="{a}deg" style:--d="{REVEAL[tier] * slow * 0.7}s"></i>{/each}
    <div class="lbl" style:transform="translate(calc(-50% + {e[4]}px), 0)">
      <small>{TITLES[tier]}</small>
      <b>{#each letters as ch, i (i)}<span style:opacity={i < Math.ceil(letters.length * e[5]) ? 1 : 0}>{ch}</span>{/each}</b>
    </div>
  </div>
{/if}

<style>
  .rv {
    position: absolute;
    inset: 0;
    pointer-events: none;
    overflow: hidden;
    z-index: 5;
  }
  .dark {
    position: absolute;
    inset: 0;
    background: radial-gradient(ellipse at 50% 45%, rgba(8, 4, 16, 0.65), rgba(4, 2, 8, 0.92));
  }
  .flash {
    position: absolute;
    inset: 0;
    background: radial-gradient(circle at 50% 45%, color-mix(in srgb, var(--c) 70%, #fff) 0, color-mix(in srgb, var(--c) 30%, transparent) 30%, transparent 62%);
  }
  .ring {
    position: absolute;
    left: 50%;
    top: 45%;
    width: 240px;
    height: 240px;
    border-radius: 50%;
    box-shadow:
      0 0 0 3px color-mix(in srgb, var(--c) 85%, #fff),
      0 0 26px 6px color-mix(in srgb, var(--c) 60%, transparent);
  }
  .rays {
    position: absolute;
    left: 50%;
    top: 45%;
    width: 900px;
    height: 900px;
    margin: -450px 0 0 -450px;
    background: repeating-conic-gradient(from 0deg, color-mix(in srgb, var(--c) 32%, transparent) 0 5deg, transparent 5deg 18deg);
    -webkit-mask: radial-gradient(closest-side, #000 10%, transparent 70%);
    mask: radial-gradient(closest-side, #000 10%, transparent 70%);
    animation: spin 9s linear infinite;
  }
  .t5 .rays {
    background: repeating-conic-gradient(from 0deg, rgba(255, 107, 154, 0.3) 0 5deg, rgba(91, 208, 255, 0.22) 5deg 10deg, transparent 10deg 18deg);
    animation-duration: 4s;
  }
  .sp {
    position: absolute;
    left: 50%;
    top: 45%;
    width: 5px;
    height: 5px;
    border-radius: 50%;
    background: color-mix(in srgb, var(--c) 60%, #fff);
    box-shadow: 0 0 8px var(--c);
    animation: burst var(--d) cubic-bezier(0.2, 0.7, 0.3, 1) both;
  }
  .lbl {
    position: absolute;
    left: 50%;
    bottom: 14%;
    width: 92%;
    text-align: center;
    overflow-wrap: anywhere;
  }
  .lbl small {
    display: block;
    font: 700 12px/1 var(--font, system-ui);
    letter-spacing: 0.16em;
    text-transform: uppercase;
    color: var(--c);
  }
  .lbl b {
    display: block;
    margin-top: 6px;
    font: 800 clamp(17px, 6vmin, 26px)/1.1 var(--font, system-ui);
    color: #fff;
    text-shadow: 0 0 18px color-mix(in srgb, var(--c) 70%, transparent);
  }
  .t4 .lbl b {
    color: #ffe2a3;
  }
  @keyframes spin {
    to {
      transform: rotate(1turn);
    }
  }
  @keyframes burst {
    from {
      transform: rotate(var(--a)) translateX(0) scale(1.4);
      opacity: 1;
    }
    to {
      transform: rotate(var(--a)) translateX(170px) scale(0.3);
      opacity: 0;
    }
  }
  @media (prefers-reduced-motion: reduce) {
    .rays {
      animation-duration: 30s;
    }
  }
</style>
