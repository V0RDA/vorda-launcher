<script lang="ts">
  // Существо Genesis в 3D на CSS: кости — вложенные слои с preserve-3d, кубы — 6 граней с пиксельной «фактурой».
  // Геометрия и анимации — ровно те, что уходят в мод (model.mjs), поэтому превью = игра. Мышью/пальцем — вращать.
  import { onMount } from 'svelte';
  import { poseAt, type Geometry, type Anim, type Bone, type Cube } from './model.mjs';
  import { perf } from '../state/perf.svelte';

  let {
    geometry,
    animations,
    anim = 'idle',
    size = 320,
    yaw = -28,
    spin = true,
    shadow = true,
    onend,
  }: { geometry: Geometry; animations: Record<string, Anim>; anim?: string; size?: number; yaw?: number; spin?: boolean; shadow?: boolean; onend?: () => void } = $props();

  // единица модели в пикселях: модель занимает ~70 % кадра
  const span = $derived(Math.max(geometry.height * 1.25, geometry.width * 0.95, 24));
  const u = $derived((size * 0.72) / span);

  const children = $derived.by(() => {
    const m = new Map<string | null, Bone[]>();
    for (const b of geometry.bones) {
      const k = b.parent && geometry.bones.some((x) => x.name === b.parent) ? b.parent : null;
      m.set(k, [...(m.get(k) ?? []), b]);
    }
    return m;
  });
  const pivotOf = (name: string | null) => geometry.bones.find((b) => b.name === name)?.pivot ?? [0, 0, 0];

  // пиксельная фактура: 4×4 шум вокруг цвета (кэш на цвет)
  const tex = new Map<string, string>();
  function noise(hex: string): string {
    const hit = tex.get(hex);
    if (hit) return hit;
    const c = document.createElement('canvas');
    c.width = c.height = 4;
    const g = c.getContext('2d')!;
    const n = parseInt(hex.slice(1), 16), r = (n >> 16) & 255, gg = (n >> 8) & 255, b = n & 255;
    let s = n || 7;
    for (let i = 0; i < 16; i++) {
      s = (s * 1103515245 + 12345) & 0x7fffffff;
      const k = 0.88 + ((s >> 8) % 25) / 100;
      g.fillStyle = `rgb(${Math.min(255, r * k) | 0},${Math.min(255, gg * k) | 0},${Math.min(255, b * k) | 0})`;
      g.fillRect(i % 4, (i / 4) | 0, 1, 1);
    }
    const url = c.toDataURL();
    tex.set(hex, url);
    return url;
  }

  function shade(hex: string, k: number) {
    const n = parseInt(hex.slice(1), 16), f = (v: number) => Math.max(0, Math.min(255, Math.round(v * k))).toString(16).padStart(2, '0');
    return '#' + f((n >> 16) & 255) + f((n >> 8) & 255) + f(n & 255);
  }
  const FACES = [
    ['front', 'w', 'h', (_w: number, _h: number, d: number) => `translateZ(${d / 2}px)`, 1],
    ['back', 'w', 'h', (_w: number, _h: number, d: number) => `rotateY(180deg) translateZ(${d / 2}px)`, 0.68],
    ['right', 'd', 'h', (w: number) => `rotateY(90deg) translateZ(${w / 2}px)`, 0.8],
    ['left', 'd', 'h', (w: number) => `rotateY(-90deg) translateZ(${w / 2}px)`, 0.86],
    ['top', 'w', 'd', (_w: number, h: number) => `rotateX(90deg) translateZ(${h / 2}px)`, 1.16],
    ['bottom', 'w', 'd', (_w: number, h: number) => `rotateX(-90deg) translateZ(${h / 2}px)`, 0.55],
  ] as const;

  function cubeStyle(c: Cube, p: number[]) {
    const [x, y, z] = c.from, [w, h, d] = c.size;
    const cx = (x + w / 2 - p[0]) * u, cy = -(y + h / 2 - p[1]) * u, cz = (z + d / 2 - p[2]) * u;
    return `transform: translate3d(${cx}px, ${cy}px, ${cz}px)`;
  }
  function faceStyle(c: Cube, f: (typeof FACES)[number]) {
    const W = c.size[0] * u, H = c.size[1] * u, D = c.size[2] * u;
    const dim = { w: W, h: H, d: D };
    const fw = dim[f[1]], fh = dim[f[2]];
    const col = c.glow ? c.color : shade(c.color, f[4]);
    return `width:${fw + 0.5}px;height:${fh + 0.5}px;margin:${-fh / 2}px 0 0 ${-fw / 2}px;transform:${f[3](W, H, D)};background-color:${col};background-image:url(${noise(col)});background-size:${u * 4}px ${u * 4}px${c.glow ? `;box-shadow:0 0 ${u * 2.5}px ${c.color}` : ''}${c.translucent ? ';opacity:.55' : ''}`;
  }

  // ---- анимация: прямой доступ к слоям костей, без перерисовки Svelte
  const els = new Map<string, HTMLElement>();
  function boneEl(node: HTMLElement, name: string) {
    els.set(name, node);
    return { destroy: () => els.delete(name) };
  }
  let rotY = $state(0);
  let dragging = false, lastX = 0, idleFor = 0;
  let started = 0, current = '';

  onMount(() => {
    let raf = 0, prev = performance.now();
    rotY = yaw;
    const frame = (now: number) => {
      const dt = Math.min(0.05, (now - prev) / 1000);
      prev = now;
      if (current !== anim) { current = anim; started = now; }
      const a = animations[anim] ?? animations.idle;
      const k = perf.motion ? 1 : 0.6;
      let t = ((now - started) / 1000) * k;
      if (a && !a.loop && t > a.len + 0.35) {
        onend?.();
        t = a.len;
      }
      const pose = poseAt(a, t);
      for (const b of geometry.bones) {
        const el = els.get(b.name);
        if (!el) continue;
        const pp = pivotOf(b.parent && geometry.bones.some((x) => x.name === b.parent) ? b.parent : null);
        const ap = pose[b.name];
        const rr = b.rot ?? [0, 0, 0];
        const rx = rr[0] + (ap?.rot[0] ?? 0), ry = rr[1] + (ap?.rot[1] ?? 0), rz = rr[2] + (ap?.rot[2] ?? 0);
        const dx = (b.pivot[0] - (b.parent ? pp[0] : 0) + (ap?.pos[0] ?? 0)) * u;
        const dy = -(b.pivot[1] - (b.parent ? pp[1] : 0) + (ap?.pos[1] ?? 0)) * u;
        const dz = (b.pivot[2] - (b.parent ? pp[2] : 0) + (ap?.pos[2] ?? 0)) * u;
        el.style.transform = `translate3d(${dx}px,${dy}px,${dz}px) rotateZ(${-rz}deg) rotateY(${ry}deg) rotateX(${-rx}deg)`;
      }
      if (!dragging && spin) {
        idleFor += dt;
        if (idleFor > 1.5) rotY += dt * 14 * k;
      }
      raf = requestAnimationFrame(frame);
    };
    raf = requestAnimationFrame(frame);
    return () => cancelAnimationFrame(raf);
  });

  function down(e: PointerEvent) {
    dragging = true;
    lastX = e.clientX;
    (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
  }
  function move(e: PointerEvent) {
    if (!dragging) return;
    rotY += (e.clientX - lastX) * 0.6;
    lastX = e.clientX;
    idleFor = 0;
  }
  const up = () => {
    dragging = false;
    idleFor = 0;
  };
</script>

{#snippet bone(b: Bone)}
  <div class="bone" use:boneEl={b.name}>
    {#each b.cubes as c, i (i)}
      <div class="cube" style={cubeStyle(c, b.pivot)}>
        {#each FACES as f (f[0])}
          <div class="face" style={faceStyle(c, f)}></div>
        {/each}
      </div>
    {/each}
    {#each children.get(b.name) ?? [] as ch (ch.name)}
      {@render bone(ch)}
    {/each}
  </div>
{/snippet}

<div class="stage" style:width="{size}px" style:height="{size}px" onpointerdown={down} onpointermove={move} onpointerup={up} onpointercancel={up} role="img" aria-label="3D-модель существа — потяни, чтобы повернуть">
  {#if shadow}<div class="shadow" style:width="{Math.max(geometry.width, 12) * u * 1.1}px" style:top="calc(50% + {geometry.height * u * 0.5 - 13}px)" class:float={geometry.floats}></div>{/if}
  <div class="world" style:transform="translate3d(0, {geometry.height * u * 0.5}px, 0) rotateX(-14deg) rotateY({rotY}deg)">
    {#each children.get(null) ?? [] as b (b.name)}
      {@render bone(b)}
    {/each}
  </div>
</div>

<style>
  .stage {
    position: relative;
    perspective: 1100px;
    perspective-origin: 50% 35%;
    cursor: grab;
    touch-action: none;
    user-select: none;
  }
  .stage:active {
    cursor: grabbing;
  }
  .world {
    position: absolute;
    left: 50%;
    top: 50%;
    transform-style: preserve-3d;
  }
  .world :global(.bone),
  .world :global(.cube) {
    position: absolute;
    left: 0;
    top: 0;
    transform-style: preserve-3d;
  }
  .world :global(.face) {
    position: absolute;
    left: 0;
    top: 0;
    backface-visibility: hidden;
    image-rendering: pixelated;
    outline: 1px solid rgba(0, 0, 0, 0.18);
    outline-offset: -1px;
  }
  .shadow {
    position: absolute;
    left: 50%;
    top: 50%;
    height: 26px;
    transform: translateX(-50%);
    border-radius: 50%;
    background: radial-gradient(closest-side, rgba(0, 0, 0, 0.55), transparent);
    pointer-events: none;
  }
  .shadow.float {
    opacity: 0.5;
    animation: breathe 2.4s ease-in-out infinite;
  }
  @keyframes breathe {
    50% {
      transform: translate(-50%, 0) scale(0.85);
      opacity: 0.35;
    }
  }
</style>
