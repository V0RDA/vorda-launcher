<script lang="ts">
  // Предмет танца на суставе манекена (рука, голова, туловище) в CSS 3D: кубоиды модели из props.json, у каждой
  // грани свой свет (верх светлее, низ темнее), светящиеся детали — без тени, энергия — полупрозрачная оболочка.
  // Поворот кубоида — вокруг его опоры, порядок X → Y → Z, как в моде; z модели (−z — вперёд) здесь к зрителю,
  // поэтому повороты по x и y с обратным знаком. Живые детали (группы) крутятся, покачиваются и пульсируют
  // CSS-анимацией; призыв (--prop-r, --prop-s) и окно показа ставит Mannequin. Метки data-pa/pb (след) и
  // data-pe/pq (частицы) читает PropFx.svelte — следы и искры рисуются на холсте поверх манекена.
  import { faceTransform, faces, type Cuboid } from '../character/skin';
  import { faceColor, isEnergy, type PropModel, type PropsFile } from './props';

  let {
    model,
    file,
    px,
    offset = [0, 0, 0],
    mirror = false,
    grip = [0, 10, 0],
    hand = 'r',
  }: {
    model: PropModel;
    file: PropsFile;
    px: number;
    /** сдвиг от сустава до начала координат предмета, пиксели модели */
    offset?: [number, number, number];
    /** левая рука у парных предметов — зеркально по x */
    mirror?: boolean;
    /** точка, вокруг которой предмет вырастает и крутится при призыве (кисть) */
    grip?: [number, number, number];
    /** метка руки для следа и частиц */
    hand?: string;
  } = $props();

  const LIGHT: Record<string, number> = { top: 0.18, front: 0, back: -0.22, left: -0.12, right: -0.12, bottom: -0.35 };
  const P = (v: number[]) => `${v[0] * px}px,${v[1] * px}px,${-v[2] * px}px`;
  const cubeView = (q: number[], i: number) => {
    const w = q[3] - q[0], h = q[4] - q[1], d = q[5] - q[2];
    const cx = (q[0] + q[3]) / 2, cy = (q[1] + q[4]) / 2, cz = (q[2] + q[5]) / 2;
    const c: Cuboid = { u: 0, v: 0, w, h, d };
    const rot = q[10] || q[11] || q[12] ? `translate3d(${P([q[7], q[8], q[9]])}) rotateZ(${q[12]}deg) rotateY(${-q[11]}deg) rotateX(${-q[10]}deg) translate3d(${P([-q[7], -q[8], -q[9]])})` : '';
    return {
      i,
      rot,
      energy: isEnergy(file, q[6]),
      style: `width:${w * px}px;height:${h * px}px;transform:translate3d(${(cx - w / 2) * px}px,${(cy - h / 2) * px}px,${-cz * px}px)`,
      faces: faces(c).map((f) => ({
        name: f.name,
        style: `width:${f.fw * px}px;height:${f.fh * px}px;left:${((c.w - f.fw) * px) / 2}px;top:${((c.h - f.fh) * px) / 2}px;transform:${faceTransform(f.name, c, px)};background:${faceColor(file, q[6], LIGHT[f.name] ?? 0)}`,
      })),
    };
  };
  // кубоиды по группам: 0 — неподвижные, 1… — живые детали
  const groups = $derived.by(() => {
    const out: { cubes: ReturnType<typeof cubeView>[]; anim: string }[] = [{ cubes: [], anim: '' }];
    (model.g ?? []).forEach((g) => {
      const s = g.spin ?? [0, 0, 0], speed = Math.hypot(...s);
      const vars = [
        `transform-origin:${g.p[0] * px}px ${g.p[1] * px}px ${-g.p[2] * px}px`,
        speed ? `--ax:${-s[0]};--ay:${-s[1]};--az:${s[2]};--spin:${(360 / speed).toFixed(2)}s` : '',
        g.bob ? `--bx:${g.bob[0] * px}px;--by:${g.bob[1] * px}px;--bz:${-g.bob[2] * px}px;--bob:${(1 / g.bob[3]).toFixed(2)}s` : '',
        g.pulse ? `--pa:${1 + g.pulse[0]};--pulse:${(1 / g.pulse[1]).toFixed(2)}s` : '',
      ].filter(Boolean).join(';');
      out.push({ cubes: [], anim: vars });
    });
    model.c.forEach((q, i) => (out[q[13] ?? 0] ?? out[0]).cubes.push(cubeView(q, i)));
    return out;
  });
  const g0 = $derived(model.g ?? []);
  const axis = $derived(model.fx?.summon?.axis ?? 'x');
  const fx = $derived(model.fx);
</script>

{#snippet cubeList(list: ReturnType<typeof cubeView>[])}
  {#each list as b (b.i)}
    <span class="pr" style:transform={b.rot || null}>
      <span class="pc" class:en={b.energy} style={b.style}>
        {#each b.faces as f (f.name)}<span class="pf" style={f.style}></span>{/each}
      </span>
    </span>
  {/each}
{/snippet}

<span class="pp" style:transform="translate3d({P(offset)}){mirror ? ' scale3d(-1,1,1)' : ''}" aria-hidden="true">
  <!-- призыв и окно показа: --prop-r (оборот) и --prop-s (масштаб) ставит Mannequin в кадре клипа -->
  <span class="pg ax-{axis}" style:transform-origin="{grip[0] * px}px {grip[1] * px}px {-grip[2] * px}px">
    {@render cubeList(groups[0].cubes)}
    {#each groups.slice(1) as g, gi (gi)}
      <span class="pa" class:spin={!!g0[gi]?.spin} style={g.anim}>
        <span class="pa" class:bob={!!g0[gi]?.bob} style={g.anim}>
          <span class="pa" class:pulse={!!g0[gi]?.pulse} style={g.anim}>{@render cubeList(g.cubes)}</span>
        </span>
      </span>
    {/each}
    <i class="pm" data-pg={hand} style:transform="translate3d({P(grip)})"></i>
    {#if fx?.trail}
      <i class="pm" data-pa={hand} style:transform="translate3d({P(fx.trail.a)})"></i>
      <i class="pm" data-pb={hand} style:transform="translate3d({P(fx.trail.b)})"></i>
    {/if}
    {#each fx?.emit ?? [] as e, ei (ei)}
      <i class="pm" data-pe="{hand}:{ei}" style:transform="translate3d({P(e.p)})"></i>
      {#if e.q}<i class="pm" data-pq="{hand}:{ei}" style:transform="translate3d({P(e.q)})"></i>{/if}
    {/each}
  </span>
</span>

<style>
  .pp,
  .pg,
  .pa,
  .pr,
  .pc {
    position: absolute;
    left: 0;
    top: 0;
    transform-style: preserve-3d;
  }
  .pg.ax-x {
    transform: rotateX(var(--prop-r, 0deg)) scale3d(var(--prop-s, 1), var(--prop-s, 1), var(--prop-s, 1));
  }
  .pg.ax-y {
    transform: rotateY(var(--prop-r, 0deg)) scale3d(var(--prop-s, 1), var(--prop-s, 1), var(--prop-s, 1));
  }
  .pg.ax-z {
    transform: rotateZ(var(--prop-r, 0deg)) scale3d(var(--prop-s, 1), var(--prop-s, 1), var(--prop-s, 1));
  }
  .pa.spin {
    animation: prop-spin var(--spin) linear infinite;
  }
  .pa.bob {
    animation: prop-bob var(--bob) ease-in-out infinite alternate;
  }
  .pa.pulse {
    animation: prop-pulse var(--pulse) ease-in-out infinite alternate;
  }
  @keyframes prop-spin {
    to {
      transform: rotate3d(var(--ax), var(--ay), var(--az), 360deg);
    }
  }
  @keyframes prop-bob {
    to {
      transform: translate3d(var(--bx), var(--by), var(--bz));
    }
  }
  @keyframes prop-pulse {
    to {
      transform: scale3d(var(--pa), var(--pa), var(--pa));
    }
  }
  .pf {
    position: absolute;
    backface-visibility: hidden;
  }
  /* энергия видна с обеих сторон — светящаяся оболочка вокруг клинка, щит-барьер */
  .en .pf {
    backface-visibility: visible;
  }
  .pm {
    position: absolute;
    left: 0;
    top: 0;
    width: 0;
    height: 0;
  }
</style>
