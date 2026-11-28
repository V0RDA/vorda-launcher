<script lang="ts">
  // Набор кубоидов одного цвета на грань (вещи Мастерской). Перед — к зрителю: z из accessories.ts
  // (перед = −z) переворачивается здесь.
  import { faceTransform, faces, type Cuboid } from '../character/skin';
  import { shade } from './palettes';
  import type { Box } from './accessories';

  let { boxes, px, fx = true }: { boxes: Box[]; px: number; fx?: boolean } = $props();

  const LIGHT: Record<string, number> = { top: 0.18, front: 0, back: -0.22, left: -0.12, right: -0.12, bottom: -0.35 };
  const list = $derived(
    boxes.map((b, i) => {
      const c: Cuboid = { u: 0, v: 0, w: b.w, h: b.h, d: b.d };
      return {
        i,
        glow: !!b.glow,
        cls: b.cls ?? '',
        style: `width:${b.w * px}px;height:${b.h * px}px;transform:translate3d(${(b.x - b.w / 2) * px}px,${(b.y - b.h / 2) * px}px,${-b.z * px}px)`,
        faces: faces(c).map((f) => ({
          name: f.name,
          style: `width:${f.fw * px}px;height:${f.fh * px}px;left:${((c.w - f.fw) * px) / 2}px;top:${((c.h - f.fh) * px) / 2}px;transform:${faceTransform(f.name, c, px)};background:${shade(b.c, LIGHT[f.name] + (b.glow && fx ? 0.2 : 0))}`,
        })),
      };
    }),
  );
</script>

{#each list as b (b.i)}
  <span class="vx {b.cls}" class:glow={b.glow && fx} style={b.style}>
    {#each b.faces as f (f.name)}<span class="vf" style={f.style}></span>{/each}
  </span>
{/each}

<style>
  .vx {
    position: absolute;
    left: 0;
    top: 0;
    transform-style: preserve-3d;
  }
  .vf {
    position: absolute;
    backface-visibility: hidden;
  }
  .glow .vf {
    /* свечение — светлее цвет грани (в list) и мягкая тень; filter на гранях в 3D заставлял перерисовывать их каждый кадр */
    box-shadow: 0 0 6px currentColor;
  }
</style>
