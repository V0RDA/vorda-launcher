// Просмотр мира Витрины: на сайте (/m/<id>, site/lib/museum-page.mjs) и в окне работы Музея (WorldView.svelte) —
// один и тот же WebGL-рендер. Для сайта собирается в один файл скриптом app/scripts/build-museum-viewer.mjs →
// site/public/museum/world-viewer.js. Рисуем только по движению, без постоянного цикла: слабым ноутбукам и телефонам
// это важнее красоты простоя.
import { BuildRenderer } from './renderer';
import { decodeVmuw, unify, type WorldPreview } from './world';
import { colorLook } from './demo';

const clamp = (v: number, a: number, b: number) => Math.min(b, Math.max(a, v));

/** Мир на canvas с вращением (тянуть), приближением (колесо, щипок). null — WebGL недоступен. */
export async function attach(canvas: HTMLCanvasElement, w: WorldPreview, opts: { keep?: boolean; hour?: number } = {}) {
  const r = BuildRenderer.create(canvas, { keep: opts.keep });
  if (!r) return null;
  await r.loadWorld(w, colorLook(unify(w).palette));
  r.hour = opts.hour ?? 16;
  let queued = false;
  const draw = () => {
    if (queued) return;
    queued = true;
    requestAnimationFrame(() => {
      queued = false;
      r.draw();
    });
  };
  const pts = new Map<number, [number, number]>();
  let pinch = 0;
  canvas.style.touchAction = 'none';
  const down = (e: PointerEvent) => {
    canvas.setPointerCapture(e.pointerId);
    pts.set(e.pointerId, [e.clientX, e.clientY]);
  };
  const up = (e: PointerEvent) => {
    pts.delete(e.pointerId);
    pinch = 0;
  };
  const move = (e: PointerEvent) => {
    const p = pts.get(e.pointerId);
    if (!p) return;
    pts.set(e.pointerId, [e.clientX, e.clientY]);
    if (pts.size === 2) {
      const [c, d] = [...pts.values()];
      const now = Math.hypot(c[0] - d[0], c[1] - d[1]);
      if (pinch && now) r.cam.dist = clamp(r.cam.dist * (pinch / now), 8, r.maxDist);
      pinch = now;
    } else {
      r.cam.yaw -= (e.clientX - p[0]) * 0.008;
      r.cam.pitch = clamp(r.cam.pitch + (e.clientY - p[1]) * 0.006, 0.08, 1.45);
    }
    draw();
  };
  const wheel = (e: WheelEvent) => {
    e.preventDefault();
    r.cam.dist = clamp(r.cam.dist * Math.exp(e.deltaY * 0.0012), 8, r.maxDist);
    draw();
  };
  canvas.addEventListener('pointerdown', down);
  canvas.addEventListener('pointerup', up);
  canvas.addEventListener('pointercancel', up);
  canvas.addEventListener('pointermove', move);
  canvas.addEventListener('wheel', wheel, { passive: false });
  const ro = new ResizeObserver(draw);
  ro.observe(canvas);
  draw();
  return {
    renderer: r,
    draw,
    dispose() {
      ro.disconnect();
      canvas.removeEventListener('pointerdown', down);
      canvas.removeEventListener('pointerup', up);
      canvas.removeEventListener('pointercancel', up);
      canvas.removeEventListener('pointermove', move);
      canvas.removeEventListener('wheel', wheel);
      r.dispose();
    },
  };
}

/** Сайт: превью по ссылке. */
export async function mount(canvas: HTMLCanvasElement, url: string): Promise<boolean> {
  const res = await fetch(url, { credentials: 'omit' });
  if (!res.ok) return false;
  return !!(await attach(canvas, await decodeVmuw(new Uint8Array(await res.arrayBuffer()))));
}

/** Сайт: <canvas data-vmuw="/api/museum/w/<id>/preview">; при успехе — класс .live у .stage (обложка уходит). */
export function boot() {
  for (const c of document.querySelectorAll<HTMLCanvasElement>('canvas[data-vmuw]')) {
    mount(c, c.dataset.vmuw!)
      .then((ok) => ok && c.closest('.stage')?.classList.add('live'))
      .catch(() => {});
  }
}
