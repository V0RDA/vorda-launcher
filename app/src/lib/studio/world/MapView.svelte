<!-- Студия: world — карта сверху. Тянуть метку ◆ — двигать спавн, кружок на конце луча — поворачивать взгляд,
     прямоугольник — двигать постройку, пустое место — двигать карту, колесо — масштаб. Рисуем только по изменению. -->
<script lang="ts">
  import { lookVector, shade, yawFrom, type TopMap } from './map';

  let {
    map = null,
    build = null,
    foot = null,
    spawn,
    onspawn,
    onyaw,
    onplace,
  }: {
    map?: TopMap | null;
    build?: TopMap | null;
    foot?: { x: number; z: number; w: number; l: number } | null;
    spawn: { x: number; z: number; yaw: number };
    onspawn?: (x: number, z: number) => void;
    onyaw?: (yaw: number) => void;
    onplace?: (x: number, z: number) => void;
  } = $props();

  let canvas = $state<HTMLCanvasElement>();
  let box = $state<HTMLDivElement>();
  let size = $state({ w: 600, h: 400, dpr: 1 });
  // Центр вида и масштаб (пикселей на блок); первый раз — по спавну и постройке
  let view = $state({ cx: 0, cz: 0, scale: 3, ready: false });
  let hover = $state<'spawn' | 'yaw' | 'place' | null>(null);

  const layers = new Map<TopMap, HTMLCanvasElement>();
  function bitmap(m: TopMap): HTMLCanvasElement {
    let c = layers.get(m);
    if (!c) {
      c = document.createElement('canvas');
      c.width = m.w;
      c.height = m.h;
      const ctx = c.getContext('2d')!;
      const img = ctx.createImageData(m.w, m.h);
      img.data.set(shade(m));
      ctx.putImageData(img, 0, 0);
      layers.clear();
      layers.set(m, c);
    }
    return c;
  }
  const buildLayers = new Map<TopMap, HTMLCanvasElement>();
  function buildBitmap(m: TopMap): HTMLCanvasElement {
    let c = buildLayers.get(m);
    if (!c) {
      c = document.createElement('canvas');
      c.width = m.w;
      c.height = m.h;
      const ctx = c.getContext('2d')!;
      const img = ctx.createImageData(m.w, m.h);
      img.data.set(shade(m));
      ctx.putImageData(img, 0, 0);
      buildLayers.clear();
      buildLayers.set(m, c);
    }
    return c;
  }

  const sx = (x: number) => (x - view.cx) * view.scale + size.w / 2;
  const sz = (z: number) => (z - view.cz) * view.scale + size.h / 2;
  const wx = (px: number) => (px - size.w / 2) / view.scale + view.cx;
  const wz = (py: number) => (py - size.h / 2) / view.scale + view.cz;
  const RAY = 54;

  $effect(() => {
    if (!box) return;
    const ro = new ResizeObserver(() => {
      const r = box!.getBoundingClientRect();
      size = { w: Math.max(200, r.width), h: Math.max(200, r.height), dpr: Math.min(2, window.devicePixelRatio || 1) };
    });
    ro.observe(box);
    return () => ro.disconnect();
  });

  // Первое наведение: всё видно — постройка или карта целиком и спавн
  $effect(() => {
    // ждём карту мира (она приходит позже), иначе вид встанет по одному спавну
    if (view.ready || size.w <= 200 || (!foot && !map)) return;
    const xs = [spawn.x], zs = [spawn.z];
    if (foot) xs.push(foot.x, foot.x + foot.w), zs.push(foot.z, foot.z + foot.l);
    else if (map) xs.push(map.x0, map.x0 + map.w), zs.push(map.z0, map.z0 + map.h);
    const [x0, x1, z0, z1] = [Math.min(...xs), Math.max(...xs), Math.min(...zs), Math.max(...zs)];
    const span = Math.max(48, (x1 - x0) * 1.25, ((z1 - z0) * 1.25 * size.w) / size.h);
    view = { cx: (x0 + x1) / 2, cz: (z0 + z1) / 2, scale: Math.max(0.5, Math.min(16, size.w / span)), ready: true };
  });

  $effect(() => {
    const c = canvas;
    if (!c) return;
    // зависимости
    void [view.cx, view.cz, view.scale, size.w, size.h, spawn.x, spawn.z, spawn.yaw, foot?.x, foot?.z, foot?.w, foot?.l, map, build, hover];
    c.width = Math.round(size.w * size.dpr);
    c.height = Math.round(size.h * size.dpr);
    const g = c.getContext('2d')!;
    g.setTransform(size.dpr, 0, 0, size.dpr, 0, 0);
    g.fillStyle = '#0a0c0f';
    g.fillRect(0, 0, size.w, size.h);
    g.imageSmoothingEnabled = false;
    if (map) g.drawImage(bitmap(map), sx(map.x0), sz(map.z0), map.w * view.scale, map.h * view.scale);
    // сетка чанков
    const step = view.scale >= 2 ? 16 : 64;
    g.strokeStyle = map ? 'rgba(255,255,255,0.07)' : 'rgba(255,255,255,0.05)';
    g.lineWidth = 1;
    g.beginPath();
    for (let x = Math.floor(wx(0) / step) * step; x < wx(size.w); x += step) g.moveTo(Math.round(sx(x)) + 0.5, 0), g.lineTo(Math.round(sx(x)) + 0.5, size.h);
    for (let z = Math.floor(wz(0) / step) * step; z < wz(size.h); z += step) g.moveTo(0, Math.round(sz(z)) + 0.5), g.lineTo(size.w, Math.round(sz(z)) + 0.5);
    g.stroke();
    // оси 0/0
    g.strokeStyle = 'rgba(255,255,255,0.14)';
    g.beginPath();
    g.moveTo(Math.round(sx(0)) + 0.5, 0), g.lineTo(Math.round(sx(0)) + 0.5, size.h);
    g.moveTo(0, Math.round(sz(0)) + 0.5), g.lineTo(size.w, Math.round(sz(0)) + 0.5);
    g.stroke();
    if (foot) {
      if (build) g.drawImage(buildBitmap(build), sx(foot.x), sz(foot.z), foot.w * view.scale, foot.l * view.scale);
      g.save();
      g.setLineDash([6, 5]);
      g.strokeStyle = hover === 'place' ? '#a9dcff' : 'rgba(124,196,255,0.9)';
      g.lineWidth = 2;
      g.strokeRect(sx(foot.x), sz(foot.z), foot.w * view.scale, foot.l * view.scale);
      g.restore();
      g.fillStyle = 'rgba(124,196,255,0.95)';
      g.font = '600 12px Onest, system-ui, sans-serif';
      g.fillText(`постройка  ${foot.x} · ${foot.z}`, sx(foot.x) + 4, Math.max(14, sz(foot.z) - 7));
    }
    // спавн: луч взгляда, метка, ручка поворота
    const [px, pz] = [sx(spawn.x + 0.5), sz(spawn.z + 0.5)];
    const [dx, dz] = lookVector(spawn.yaw);
    const a = Math.atan2(dz, dx);
    const glow = g.createRadialGradient(px, pz, 0, px, pz, RAY + 14);
    glow.addColorStop(0, 'rgba(255,196,77,0.5)');
    glow.addColorStop(1, 'rgba(255,196,77,0)');
    g.fillStyle = glow;
    g.beginPath();
    g.moveTo(px, pz);
    g.arc(px, pz, RAY + 14, a - 0.42, a + 0.42);
    g.closePath();
    g.fill();
    const hx = px + dx * RAY, hz = pz + dz * RAY;
    g.strokeStyle = 'rgba(255,196,77,0.9)';
    g.lineWidth = 1.5;
    g.beginPath();
    g.moveTo(px, pz);
    g.lineTo(hx, hz);
    g.stroke();
    g.fillStyle = hover === 'yaw' ? '#fff' : '#ffc44d';
    g.beginPath();
    g.arc(hx, hz, 5.5, 0, Math.PI * 2);
    g.fill();
    g.fillStyle = '#ffc44d';
    g.strokeStyle = '#14110a';
    g.lineWidth = 2;
    const r = hover === 'spawn' ? 11 : 9;
    g.beginPath();
    g.moveTo(px, pz - r), g.lineTo(px + r * 0.9, pz), g.lineTo(px, pz + r), g.lineTo(px - r * 0.9, pz);
    g.closePath();
    g.fill();
    g.stroke();
    // компас
    g.fillStyle = 'rgba(6,7,10,0.72)';
    g.beginPath();
    g.arc(size.w - 28, 28, 17, 0, Math.PI * 2);
    g.fill();
    g.fillStyle = '#fff';
    g.font = '800 11px Onest, system-ui, sans-serif';
    g.textAlign = 'center';
    g.fillText('С', size.w - 28, 25);
    g.fillStyle = 'rgba(255,255,255,0.4)';
    g.fillText('Ю', size.w - 28, 40);
    g.textAlign = 'left';
  });

  let drag = $state<{ kind: 'spawn' | 'yaw' | 'place' | 'pan'; ox: number; oz: number; x: number; y: number } | null>(null);

  function hit(px: number, py: number): 'spawn' | 'yaw' | 'place' | null {
    const [sxp, szp] = [sx(spawn.x + 0.5), sz(spawn.z + 0.5)];
    const [dx, dz] = lookVector(spawn.yaw);
    if (onyaw && Math.hypot(px - (sxp + dx * RAY), py - (szp + dz * RAY)) < 11) return 'yaw';
    if (onspawn && Math.hypot(px - sxp, py - szp) < 13) return 'spawn';
    if (onplace && foot) {
      const [x, z] = [wx(px), wz(py)];
      if (x >= foot.x && x < foot.x + foot.w && z >= foot.z && z < foot.z + foot.l) return 'place';
    }
    return null;
  }
  function local(e: PointerEvent | WheelEvent) {
    const r = canvas!.getBoundingClientRect();
    return [e.clientX - r.left, e.clientY - r.top];
  }
  function down(e: PointerEvent) {
    const [x, y] = local(e);
    const h = hit(x, y);
    canvas!.setPointerCapture(e.pointerId);
    drag = { kind: h ?? 'pan', ox: foot ? wx(x) - foot.x : 0, oz: foot ? wz(y) - foot.z : 0, x, y };
  }
  function move(e: PointerEvent) {
    const [x, y] = local(e);
    if (!drag) {
      hover = hit(x, y);
      return;
    }
    if (drag.kind === 'pan') {
      view = { ...view, cx: view.cx - (x - drag.x) / view.scale, cz: view.cz - (y - drag.y) / view.scale };
      drag = { ...drag, x, y };
    } else if (drag.kind === 'spawn') onspawn?.(Math.floor(wx(x)), Math.floor(wz(y)));
    else if (drag.kind === 'yaw') onyaw?.(yawFrom(wx(x) - (spawn.x + 0.5), wz(y) - (spawn.z + 0.5)));
    else if (drag.kind === 'place') onplace?.(Math.round(wx(x) - drag.ox), Math.round(wz(y) - drag.oz));
  }
  function up() {
    drag = null;
  }
  function wheel(e: WheelEvent) {
    e.preventDefault();
    const [x, y] = local(e);
    const [bx, bz] = [wx(x), wz(y)];
    const scale = Math.max(0.35, Math.min(24, view.scale * Math.exp(-e.deltaY * 0.0015)));
    view = { ...view, scale, cx: bx - (x - size.w / 2) / scale, cz: bz - (y - size.h / 2) / scale };
  }
  export function zoom(k: number) {
    view = { ...view, scale: Math.max(0.35, Math.min(24, view.scale * k)) };
  }
  export function focus() {
    view = { ...view, cx: spawn.x, cz: spawn.z };
  }
</script>

<div class="mv" bind:this={box}>
  <canvas
    bind:this={canvas}
    style:width="{size.w}px"
    style:height="{size.h}px"
    style:cursor={drag?.kind === 'pan' ? 'grabbing' : hover === 'place' ? 'move' : hover ? 'pointer' : 'grab'}
    aria-label="Карта сверху: метка — точка появления, прямоугольник — постройка"
    onpointerdown={down}
    onpointermove={move}
    onpointerup={up}
    onpointercancel={up}
    onwheel={wheel}
  ></canvas>
</div>

<style>
  .mv {
    position: absolute;
    inset: 0;
    overflow: hidden;
  }
  canvas {
    display: block;
    touch-action: none;
  }
</style>
