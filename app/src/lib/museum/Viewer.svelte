<script lang="ts">
  // 3D-просмотр постройки: мышь — вращение, колесо — зум, правая кнопка или Shift — сдвиг; стрелки и +/− с клавиатуры.
  // «Время суток» меняет небо, солнце и свечение факелов. Нет WebGL — изометрия на canvas 2D.
  import { onDestroy } from 'svelte';
  import Icon from '../icons/Icon.svelte';
  import { BuildRenderer, daylight, drawIsometric } from './renderer';
  import type { Build } from './vmus';
  import type { Look } from './api';

  let { build, look, height = 420 }: { build: Build; look: Look; height?: number } = $props();

  let canvas: HTMLCanvasElement;
  let r: BuildRenderer | null = null;
  let tried = false;
  let flat = $state(false);
  let ready = $state(false);
  let hour = $state(13);
  let spin = $state(!matchMedia('(prefers-reduced-motion: reduce)').matches);
  let lod = $state(false);
  let frame = 0;
  const sky = $derived(daylight(hour).sky);
  const PRESETS: [string, number, 'sun' | 'moon'][] = [['Рассвет', 6.3, 'sun'], ['День', 13, 'sun'], ['Закат', 17.7, 'sun'], ['Ночь', 23.5, 'moon']];

  function redraw() {
    if (!r || frame) return;
    frame = requestAnimationFrame(() => {
      frame = 0;
      if (!r) return;
      r.hour = hour;
      r.draw();
      lod = r.stats.lod;
    });
  }

  $effect(() => {
    const b = build,
      l = look;
    let alive = true;
    ready = false;
    // Один WebGL-контекст на холст: новая постройка грузится в тот же рендер.
    if (!tried) {
      tried = true;
      r = BuildRenderer.create(canvas);
    }
    flat = !r;
    if (!r) {
      drawIsometric(canvas, b, l);
      ready = true;
      return;
    }
    const lost = (e: Event) => {
      e.preventDefault();
      flat = true;
      r = null;
      drawIsometric(canvas, b, l);
    };
    canvas.addEventListener('webglcontextlost', lost);
    void r.load(b, l).then(() => {
      if (!alive) return;
      ready = true;
      redraw();
    });
    return () => {
      alive = false;
      canvas.removeEventListener('webglcontextlost', lost);
    };
  });

  $effect(() => {
    void hour;
    redraw();
  });

  // Медленный «поворотный стол», пока игрок не взял постройку в руки.
  $effect(() => {
    if (!spin || flat) return;
    let id = 0,
      last = performance.now();
    const tick = (t: number) => {
      if (r && ready && document.visibilityState === 'visible') {
        r.cam.yaw += ((t - last) / 1000) * 0.25;
        redraw();
      }
      last = t;
      id = requestAnimationFrame(tick);
    };
    id = requestAnimationFrame(tick);
    return () => cancelAnimationFrame(id);
  });

  $effect(() => {
    if (!canvas) return;
    const ro = new ResizeObserver(() => (flat ? drawIsometric(canvas, build, look) : redraw()));
    ro.observe(canvas);
    return () => ro.disconnect();
  });

  onDestroy(() => {
    cancelAnimationFrame(frame);
    r?.dispose();
    r = null;
  });

  let drag: { x: number; y: number; pan: boolean } | null = null;
  function down(e: PointerEvent) {
    if (!r) return;
    spin = false;
    drag = { x: e.clientX, y: e.clientY, pan: e.button === 2 || e.shiftKey };
    canvas.setPointerCapture(e.pointerId);
  }
  function move(e: PointerEvent) {
    if (!drag || !r) return;
    const dx = e.clientX - drag.x,
      dy = e.clientY - drag.y;
    drag.x = e.clientX;
    drag.y = e.clientY;
    if (drag.pan) {
      const k = r.cam.dist / 600;
      r.cam.pan[0] += (Math.sin(r.cam.yaw) * dx) * k;
      r.cam.pan[2] -= (Math.cos(r.cam.yaw) * dx) * k;
      r.cam.pan[1] += dy * k;
    } else {
      r.cam.yaw += dx * 0.008;
      r.cam.pitch = Math.max(-0.2, Math.min(1.45, r.cam.pitch + dy * 0.006));
    }
    redraw();
  }
  function zoom(f: number) {
    if (!r) return;
    spin = false;
    r.cam.dist = Math.max(3, Math.min(r.maxDist, r.cam.dist * f));
    redraw();
  }
  function wheel(e: WheelEvent) {
    e.preventDefault();
    zoom(Math.exp(Math.sign(e.deltaY) * 0.12));
  }
  function key(e: KeyboardEvent) {
    if (!r) return;
    const step: Record<string, () => void> = {
      ArrowLeft: () => (r!.cam.yaw -= 0.15),
      ArrowRight: () => (r!.cam.yaw += 0.15),
      ArrowUp: () => (r!.cam.pitch = Math.min(1.45, r!.cam.pitch + 0.1)),
      ArrowDown: () => (r!.cam.pitch = Math.max(-0.2, r!.cam.pitch - 0.1)),
      '+': () => zoom(0.85),
      '=': () => zoom(0.85),
      '-': () => zoom(1.18),
    };
    const f = step[e.key];
    if (!f) return;
    e.preventDefault();
    spin = false;
    f();
    redraw();
  }
  function reset() {
    r?.reset();
    redraw();
  }
</script>

<div class="viewer" style:height="{height}px" style:--sky-a={sky[0]} style:--sky-b={sky[1]}>
  <canvas
    bind:this={canvas}
    tabindex="0"
    aria-label="Постройка «{build.title || 'без названия'}» в 3D. Стрелки — вращать, плюс и минус — приблизить."
    onpointerdown={down}
    onpointermove={move}
    onpointerup={() => (drag = null)}
    onpointercancel={() => (drag = null)}
    onwheel={wheel}
    onkeydown={key}
    oncontextmenu={(e) => e.preventDefault()}
  ></canvas>
  {#if !ready}<div class="wait"><Icon name="loader" size={22} /><span>Собираем постройку…</span></div>{/if}
  {#if flat}<div class="note">3D недоступно на этом ПК — показана упрощённая картинка.</div>{/if}
  <div class="tools glass">
    {#each PRESETS as [label, h, icon] (label)}
      <button class="tb" class:on={Math.abs(hour - h) < 1.2} onclick={() => (hour = h)} title={label} aria-label={label}><Icon name={icon} size={16} /><span>{label}</span></button>
    {/each}
    <input class="hr" type="range" min="0" max="24" step="0.25" bind:value={hour} aria-label="Время суток" title="Время суток: {Math.floor(hour)}:{String(Math.round((hour % 1) * 60)).padStart(2, '0')}" />
    {#if !flat}
      <span class="sep"></span>
      <button class="tb" onclick={() => zoom(0.8)} aria-label="Приблизить" title="Приблизить (+)"><Icon name="zoomIn" size={16} /></button>
      <button class="tb" onclick={() => zoom(1.25)} aria-label="Отдалить" title="Отдалить (−)"><Icon name="zoomOut" size={16} /></button>
      <button class="tb" onclick={reset} aria-label="Вернуть вид" title="Вернуть вид"><Icon name="refresh" size={16} /></button>
      <button class="tb" class:on={spin} onclick={() => (spin = !spin)} aria-label="Вращать сама" title="Вращать сама"><Icon name={spin ? 'pause' : 'play'} size={16} /></button>
    {/if}
  </div>
  {#if lod}<span class="lod mono">LOD</span>{/if}
</div>

<style>
  .viewer {
    position: relative;
    border-radius: var(--r2);
    overflow: hidden;
    background: linear-gradient(180deg, var(--sky-a), var(--sky-b));
    transition: background 0.6s var(--ease);
  }
  canvas {
    display: block;
    width: 100%;
    height: 100%;
    cursor: grab;
    touch-action: none;
    outline: none;
  }
  canvas:active {
    cursor: grabbing;
  }
  canvas:focus-visible {
    box-shadow: inset 0 0 0 2px var(--ac);
  }
  .wait,
  .note {
    position: absolute;
    left: 50%;
    transform: translateX(-50%);
    display: flex;
    gap: 8px;
    align-items: center;
    padding: 8px 14px;
    border-radius: 999px;
    background: rgba(0, 0, 0, 0.45);
    color: #fff;
    font-size: 13px;
  }
  .wait {
    top: 45%;
  }
  .note {
    top: 12px;
  }
  .tools {
    position: absolute;
    left: 12px;
    right: 12px;
    bottom: 12px;
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 4px;
    padding: 6px;
    border-radius: 14px;
  }
  .tb {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    height: 32px;
    padding: 0 10px;
    border-radius: 10px;
    color: var(--ink-2);
    font-size: 13px;
    font-weight: 600;
  }
  .tb:hover {
    background: var(--fill);
    color: var(--ink);
  }
  .tb.on {
    background: var(--ac-soft);
    color: var(--ink);
  }
  .hr {
    flex: 1;
    min-width: 90px;
    accent-color: var(--ac);
  }
  .sep {
    width: 1px;
    height: 20px;
    background: var(--line);
    margin: 0 4px;
  }
  .lod {
    position: absolute;
    top: 10px;
    right: 12px;
    font-size: 10px;
    color: rgba(255, 255, 255, 0.6);
  }
  @media (max-width: 720px) {
    .tb span {
      display: none;
    }
  }
</style>
