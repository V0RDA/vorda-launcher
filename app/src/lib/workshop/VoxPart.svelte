<script lang="ts" module>
  import { bytes, coarsen, faceRGBA, meshChunkLod, worldOf, type VChunk, type VPart } from './vox';
  import { halos, hdShader, HALO_ALPHA, type Halo } from './voxShade';
  import { planeStyles, SheetCache, sheetOf, sheetUrl, type Sheet } from './planes';

  // Атлас куска модели — по куску и детализации; модели мода живут всё время, кэш не растёт без предела.
  // HD (cosmetics-hd): тени в складках, фаска, материал и зерно запечены в атлас 4×4 текселя на воксель — как цвета
  // вершин в моде (core/VoxMesh.java).
  const sheets = new SheetCache<VChunk>(3);
  export function chunkSheet(ch: VChunk, lod: number): Sheet {
    return sheets.get(ch, String(lod), () =>
      sheetOf(meshChunkLod(ch.vox, lod), (c, f) => faceRGBA(ch.pal[c] ?? [200, 200, 200, 255], f), hdShader(coarsen(bytes(ch.vox), lod), ch.pal)),
    );
  }
  // Ореолы светящихся частей — те же, что VoxMesh добавляет в моде (по куску и детализации)
  const haloCache = new WeakMap<VChunk, Map<number, Halo[]>>();
  export function chunkHalos(ch: VChunk, lod: number): Halo[] {
    let m = haloCache.get(ch);
    if (!m) haloCache.set(ch, (m = new Map()));
    let h = m.get(lod);
    if (!h) m.set(lod, (h = halos(coarsen(bytes(ch.vox), lod), ch.pal, ch.s * lod)));
    return h;
  }
  /** Три скрещённые плоскости ореола (как в игре) — стили в единицах манекена */
  export function haloStyles(h: Halo, px: number): string[] {
    const d = +(h.r * 2 * px).toFixed(2), x = +((h.x - h.r) * px).toFixed(2), y = +((h.y - h.r) * px).toFixed(2), z = +(h.z * px).toFixed(2);
    const c = h.rgb.join(',');
    const bg = `background:radial-gradient(closest-side,rgba(${c},${(HALO_ALPHA / 255).toFixed(2)}),rgba(${c},0))`;
    const base = `width:${d}px;height:${d}px;${bg};transform:translate3d(${x}px,${y}px,${z}px)`;
    return [base, base + ' rotateY(90deg)', base + ' rotateX(90deg)'];
  }
</script>

<script lang="ts">
  import { watchVisible } from './inView';
  import { sleep } from '../state/sleep.svelte';
  // Часть воксельной модели мода (одна кость) на манекене в CSS 3D. Грани одной плоскости сетки — один слой с
  // кусочком атласа (planes.ts): крылья и тяжёлые вещи дают десятки 3D-слоёв, а не тысячи.
  // Модель в пикселях скина, Y вверх; здесь — переворот в экранные оси и сдвиг от сустава манекена.

  // sx — сжатие по ширине (рукав на узкой руке); lod — укрупнение вокселей, когда надето много тяжёлых вещей (vox.ts lodFor)
  // anim — проигрывать анимацию узлов мода (взмах крыльев, вращение, покачивание — vox.ts at), как в игре
  // fx — ореолы светящихся частей (как в игре); без эффектов — выключены
  let { part, px, offset = [0, 0, 0], mirror = false, sx = 1, lod = 1, anim = false, fx = true }: { part: VPart; px: number; offset?: [number, number, number]; mirror?: boolean; sx?: number; lod?: number; anim?: boolean; fx?: boolean } = $props();

  const matCss = (m: number[]) => `matrix3d(${m.map((v, k) => +(k >= 12 && k <= 14 ? v * px : v).toFixed(4)).join(',')})`;
  const chunks = $derived(
    part.chunks.map((ch, i) => {
      const sheet = chunkSheet(ch, lod);
      return {
        i,
        mat: matCss(worldOf(part, ch.node, 0)),
        url: `url(${sheetUrl(sheet)})`,
        planes: planeStyles(sheet, ch.s * px * lod),
        halos: fx ? chunkHalos(ch, lod).flatMap((h) => haloStyles(h, px)) : [],
      };
    }),
  );
  // анимация узлов: каждый кадр — только матрицы кусков (их единицы), сами плоскости не пересчитываются
  let host = $state<HTMLElement>();
  const moving = $derived(part.nodes.some((n) => n.a));
  // вне экрана, в фоне и во сне лаунчера анимация стоит (cosmetics-hd: «не грузить 3D вне экрана»)
  let visible = $state(true);
  $effect(() => {
    const el = host;
    if (!el || !anim || !moving) return;
    return watchVisible(el, (v) => (visible = v));
  });
  $effect(() => {
    const el = host;
    void chunks; // куски перестроились (масштаб, детализация) — взять новые элементы
    if (!anim || !moving || !el || !visible || sleep.asleep) return;
    const els = [...el.children] as HTMLElement[];
    const t0 = performance.now();
    let raf = 0;
    const tick = (now: number) => {
      if (document.hidden) {
        raf = requestAnimationFrame(tick);
        return;
      }
      const t = (now - t0) / 1000;
      part.chunks.forEach((ch, i) => {
        if (els[i]) els[i].style.transform = matCss(worldOf(part, ch.node, t));
      });
      raf = requestAnimationFrame(tick);
    };
    raf = requestAnimationFrame(tick);
    return () => cancelAnimationFrame(raf);
  });
</script>

<span class="vp" bind:this={host} style:transform="translate3d({offset[0] * px}px,{offset[1] * px}px,{offset[2] * px}px) scale3d({(mirror ? -1 : 1) * sx},-1,1)">
  {#each chunks as c (c.i)}
    <span class="vc" style:transform={c.mat} style:--sheet={c.url}>
      {#each c.planes as q, j (j)}<span class="vq" style={q}></span>{/each}
      {#each c.halos as h, j (j)}<span class="vh" style={h}></span>{/each}
    </span>
  {/each}
</span>

<style>
  .vp,
  .vc {
    position: absolute;
    left: 0;
    top: 0;
    transform-style: preserve-3d;
  }
  .vq {
    position: absolute;
    left: 0;
    top: 0;
    transform-origin: 0 0;
    pointer-events: none;
    background-image: var(--sheet);
    background-repeat: no-repeat;
    image-rendering: pixelated;
    backface-visibility: hidden;
  }
  .vh {
    position: absolute;
    left: 0;
    top: 0;
    transform-origin: 50% 50%;
    pointer-events: none;
    border-radius: 50%;
  }
</style>
