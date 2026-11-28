<script lang="ts" module>
  import { faceFrame, type Catalog, type FaceDef, type Role, type Selection } from './skinplus';
  /** Что надето из Skin+ на манекене: каталог, выбор, цвета, текстура формы тела (склейка слоёв), тон кожи. */
  export interface SkinPlusView {
    cat: Catalog;
    sel: Selection;
    colors: Partial<Record<Role, string>>;
    /** склейка слоёв скина (dataURL) — фон для коробок формы тела */
    tex: string;
    slim: boolean;
    skinTone: number | null;
    /** танец идёт — пряди и хвосты качаются сильнее, воксели крупнее (lod 2) */
    moving: boolean;
    seed: number;
  }

  const faceCache = new WeakMap<FaceDef, Map<string, string[]>>();
  /** Кадры лица картинками; ключ — лицо, выражение, цвета и тон кожи. Не больше 12 наборов на лицо. */
  export function faceFrames(face: FaceDef, expr: string, colors: Partial<Record<Role, string>>, tone: number | null): string[] {
    if (typeof document === 'undefined') return [];
    let per = faceCache.get(face);
    if (!per) faceCache.set(face, (per = new Map()));
    const key = `${expr}|${colors.eyes ?? ''}|${colors.hair ?? ''}|${colors.accent ?? ''}|${colors.skin ?? ''}|${tone ?? ''}`;
    const hit = per.get(key);
    if (hit) return hit;
    const out = [0, 1, 2].map((ph) => {
      const c = document.createElement('canvas');
      c.width = c.height = face.size;
      const x = c.getContext('2d', { willReadFrequently: true });
      if (!x) return '';
      x.putImageData(new ImageData(faceFrame(face, expr, ph, colors, tone) as Uint8ClampedArray<ArrayBuffer>, face.size, face.size), 0, 0);
      return c.toDataURL();
    });
    if (per.size >= 12) per.delete(per.keys().next().value!);
    per.set(key, out);
    return out;
  }
</script>

<script lang="ts">
  // Слой VORDA Skin+ в одной точке крепления манекена (Mannequin: headAcc / chestAcc / limbAcc): причёски и
  // аксессуары вокселями, коробки формы тела, на голове — лицо 16×16 с морганием по таймеру.
  import { layerTree, shapeBoxes, type Attach, type LayerNode } from './layer';
  import { sheetUrl } from '../workshop/planes';
  import { blink } from './skinplus';

  let { view, at, px }: { view: SkinPlusView; at: Attach; px: number } = $props();
  // лицо — перед гранью головы на 0,15 px скина (раньше 0,03: браузер при 3D-сортировке прятал его за гранью, и выражения
  // не было видно — 27.11), но под вторым слоем скина (0,5)
  const FACE_Z = 4.15;

  const tree = $derived(layerTree(view.cat, view.sel, at, px, view.colors, view.moving ? 2 : 1));
  const boxes = $derived(shapeBoxes(view.cat, view.sel, at, px, view.slim));
  const face = $derived(at === 'head' && view.sel.face ? (view.cat.faces[view.sel.face] ?? null) : null);

  // три кадра лица (открыто, полуприкрыто, закрыто) — картинками 16×16; кэш: смена причёски или аксессуара
  // не перерисовывает лицо (раньше — 3 canvas.toDataURL на каждый клик в витрине)
  const frames = $derived(face ? faceFrames(face, view.sel.expr, view.colors, view.skinTone) : []);
  let phase = $state(0);
  $effect(() => {
    if (!face) return;
    const seed = view.seed;
    // моргание: следующий кадр — когда фаза сменится (опрос раз в 50 мс только в окне моргания, иначе — реже)
    let id = 0;
    const tick = () => {
      const now = performance.now();
      phase = blink(seed, now);
      id = window.setTimeout(tick, phase ? 40 : 160);
    };
    tick();
    return () => clearTimeout(id);
  });
</script>

{#snippet node(n: LayerNode)}
  <span class="sp-n" style:transform={n.place}>
    <span class="sp-s" class:sway={!!n.sway} class:moving={view.moving} style:--amp="{n.sway?.amp ?? 0}deg" style:--dl="{n.sway?.delay ?? 0}s">
      <span class="sp-n" style:transform={n.flip} style:--sheet="url({sheetUrl(n.sheet)})">
        {#each n.planes as q, i (i)}<span class="sp-q" style={q}></span>{/each}
      </span>
      {#each n.kids as k (k.key)}{@render node(k)}{/each}
    </span>
  </span>
{/snippet}

{#if boxes.length}<span class="sp-n" style:--sp-tex="url({view.tex})">{#each boxes as b, i (i)}<span class="sp-f" style={b.style}></span>{/each}</span>{/if}
{#each tree as n (n.key)}{@render node(n)}{/each}
{#if face && frames.length}
  <img class="sp-face" src={frames[phase]} alt="" style:width="{8 * px}px" style:height="{8 * px}px" style:transform="translate3d({-4 * px}px,{-8 * px}px,{FACE_Z * px}px)" />
{/if}

<style>
  .sp-n,
  .sp-s {
    position: absolute;
    left: 0;
    top: 0;
    transform-style: preserve-3d;
  }
  .sp-q,
  .sp-f {
    position: absolute;
    left: 0;
    top: 0;
    transform-origin: 0 0;
    pointer-events: none;
  }
  .sp-q {
    background-image: var(--sheet);
    background-repeat: no-repeat;
    image-rendering: pixelated;
    backface-visibility: hidden;
  }
  .sp-f {
    image-rendering: pixelated;
    background-repeat: no-repeat;
  }
  .sp-face {
    /* глобальное img { max-width: 100% } сжимало лицо до ширины сустава (0) — лица и выражений не было видно (27.11) */
    max-width: none;
    max-height: none;
    position: absolute;
    left: 0;
    top: 0;
    transform-origin: 0 0;
    image-rendering: pixelated;
    pointer-events: none;
  }
  /* инерция прядей: в покое — едва заметное дыхание, в танце — раскачка с запаздыванием по цепочке */
  .sway {
    animation: sp-sway 3.2s ease-in-out var(--dl) infinite;
  }
  .sway.moving {
    animation: sp-swing 0.62s ease-in-out var(--dl) infinite alternate;
  }
  @keyframes sp-sway {
    0%,
    100% {
      transform: rotateX(0deg) rotateZ(0deg);
    }
    50% {
      transform: rotateX(calc(var(--amp) * 0.12)) rotateZ(calc(var(--amp) * -0.08));
    }
  }
  @keyframes sp-swing {
    from {
      transform: rotateX(calc(var(--amp) * -0.6)) rotateZ(calc(var(--amp) * 0.45));
    }
    to {
      transform: rotateX(calc(var(--amp) * 0.6)) rotateZ(calc(var(--amp) * -0.45));
    }
  }
  @media (prefers-reduced-motion: reduce) {
    .sway,
    .sway.moving {
      animation: none;
    }
  }
</style>
