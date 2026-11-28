<script lang="ts">
  // Обложка для своей сборки без картинки: пиксельная сцена Patina, цвета — по загрузчику,
  // рельеф и солнце — по названию, плюс монограмма. Детерминированно и без сети.
  import { land, paletteForCustom, ridge } from '../scene/palettes';

  // icon — официальная иконка проекта (packs/covers.json use-official): показываем вместо монограммы
  let { name, loader, version = '', modCount = null, compact = false, icon = null, credit = null }: { name: string; loader: string; version?: string; modCount?: number | null; compact?: boolean; icon?: string | null; credit?: string | null } = $props();
  let iconBroken = $state(false);

  const pal = $derived(paletteForCustom(name, loader, modCount));
  const L = $derived(land(pal, 44, 10, 9));
  const far = $derived(ridge(pal.seed, 440, 220, 12, 70, 190, 3));
  // Монограмма: первые буквы двух первых слов («Create Мастерская» → «CM», «кайфы 2.0» → «К2»)
  const mono = $derived(
    name
      .replace(/[^\p{L}\p{N}\s]/gu, ' ')
      .split(/\s+/)
      .filter(Boolean)
      .slice(0, 2)
      .map((w) => w[0].toUpperCase())
      .join('') || 'V',
  );
</script>

<div class="gc" class:compact aria-hidden="true">
  <div class="sky" style:background={pal.sky}></div>
  {#if pal.sunR}<span class="sun" style:left="{pal.sunX}%" style:top="{pal.sunY * 0.8}%" style:background={pal.sun} style:box-shadow="0 0 28px 10px {pal.sun}66"></span>{/if}
  <svg class="far" viewBox="0 0 440 220" preserveAspectRatio="xMidYMax slice"><path d={far} fill={pal.far} /></svg>
  <svg class="land" viewBox={L.vb} preserveAspectRatio="xMidYMax slice" shape-rendering="crispEdges">
    {#each L.paths as p (p.fill + p.d.length)}<path d={p.d} fill={p.fill} />{/each}
  </svg>
  {#if icon && !iconBroken}<img class="pi" src={icon} alt="" width="96" height="96" loading="lazy" onerror={() => (iconBroken = true)} />{#if credit && !compact}<span class="cr">{credit}</span>{/if}{:else}<span class="mono disp">{mono}</span>{/if}
  {#if !compact}<span class="ld">{loader}{version && version !== '—' ? ` ${version}` : ''}</span>{/if}
</div>

<style>
  .gc {
    position: relative;
    width: 100%;
    height: 100%;
    overflow: hidden;
    background: var(--bg-3);
  }
  .sky,
  .far,
  .land {
    position: absolute;
    left: 0;
    width: 100%;
  }
  .sky {
    inset: 0;
    height: 100%;
  }
  .sun {
    position: absolute;
    width: 34px;
    height: 34px;
    border-radius: 50%;
    transform: translate(-50%, -50%);
  }
  .far {
    bottom: 0;
    height: 72%;
    opacity: 0.85;
  }
  .land {
    bottom: 0;
    height: 42%;
  }
  .mono {
    position: absolute;
    left: 14px;
    top: 10px;
    font-size: 34px;
    font-weight: 800;
    letter-spacing: -0.02em;
    color: rgba(255, 255, 255, 0.92);
    text-shadow: 0 3px 18px rgba(0, 0, 0, 0.45);
  }
  .pi {
    position: absolute;
    left: 50%;
    top: 42%;
    width: 30%;
    aspect-ratio: 1;
    transform: translate(-50%, -50%);
    border-radius: 18%;
    object-fit: cover;
    box-shadow: 0 12px 32px rgba(0, 0, 0, 0.5);
  }
  /* автор официальной иконки — правило показа обложек CurseForge/Modrinth */
  .cr {
    position: absolute;
    left: 8px;
    bottom: 6px;
    max-width: 70%;
    padding: 2px 6px;
    border-radius: 5px;
    background: rgba(0, 0, 0, 0.5);
    font-size: 10px;
    color: rgba(255, 255, 255, 0.75);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .compact .mono {
    font-size: 22px;
    left: 10px;
    top: 6px;
  }
  .ld {
    position: absolute;
    right: 10px;
    top: 12px;
    padding: 3px 8px;
    border-radius: 6px;
    background: rgba(0, 0, 0, 0.45);
    font: 700 11px var(--f-mono);
    color: rgba(255, 255, 255, 0.85);
  }
</style>
