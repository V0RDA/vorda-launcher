<script lang="ts" module>
  import { faceRGBA, meshChunkLod, worldOf, type VChunk, type VPart } from './vox';
  import { planeStyles, SheetCache, sheetOf, sheetUrl, type Sheet } from './planes';

  // Атлас куска модели — по куску и детализации; модели мода живут всё время, кэш не растёт без предела
  const sheets = new SheetCache<VChunk>(3);
  export function chunkSheet(ch: VChunk, lod: number): Sheet {
    return sheets.get(ch, String(lod), () => sheetOf(meshChunkLod(ch.vox, lod), (c, f) => faceRGBA(ch.pal[c] ?? [200, 200, 200, 255], f)));
  }
</script>

<script lang="ts">
  // Часть воксельной модели мода (одна кость) на манекене в CSS 3D. Грани одной плоскости сетки — один слой с
  // кусочком атласа (planes.ts): крылья и тяжёлые вещи дают десятки 3D-слоёв, а не тысячи.
  // Модель в пикселях скина, Y вверх; здесь — переворот в экранные оси и сдвиг от сустава манекена.

  // sx — сжатие по ширине (рукав на узкой руке); lod — укрупнение вокселей, когда надето много тяжёлых вещей (vox.ts lodFor)
  // anim — проигрывать анимацию узлов мода (взмах крыльев, вращение, покачивание — vox.ts at), как в игре
  let { part, px, offset = [0, 0, 0], mirror = false, sx = 1, lod = 1, anim = false }: { part: VPart; px: number; offset?: [number, number, number]; mirror?: boolean; sx?: number; lod?: number; anim?: boolean } = $props();

  const matCss = (m: number[]) => `matrix3d(${m.map((v, k) => +(k >= 12 && k <= 14 ? v * px : v).toFixed(4)).join(',')})`;
  const chunks = $derived(
    part.chunks.map((ch, i) => {
      const sheet = chunkSheet(ch, lod);
      return {
        i,
        mat: matCss(worldOf(part, ch.node, 0)),
        url: `url(${sheetUrl(sheet)})`,
        planes: planeStyles(sheet, ch.s * px * lod),
      };
    }),
  );
  // анимация узлов: каждый кадр — только матрицы кусков (их единицы), сами плоскости не пересчитываются
  let host = $state<HTMLElement>();
  const moving = $derived(part.nodes.some((n) => n.a));
  $effect(() => {
    const el = host;
    void chunks; // куски перестроились (масштаб, детализация) — взять новые элементы
    if (!anim || !moving || !el) return;
    const els = [...el.children] as HTMLElement[];
    const t0 = performance.now();
    let raf = 0;
    const tick = (now: number) => {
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
</style>
