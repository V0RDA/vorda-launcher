// Горизонтальная лента: листать зажатой мышью (с инерцией, без случайного клика после перетаскивания,
// курсор grab/grabbing) и колесом (вертикальное колесо → плавная горизонтальная прокрутка).
// Стрелки и затухание краёв — в компоненте Ribbon.svelte. Математика — logic/dragScroll.ts.
import { approach, DRAG_THRESHOLD, inertiaStep, velocity, wheelTarget, type Sample } from '../logic/dragScroll';

export interface HScrollOpts {
  /** Сообщать, можно ли листать влево/вправо (для стрелок и затухания) */
  onedges?: (e: { left: boolean; right: boolean }) => void;
  /** Меньше движения: без инерции и плавного колеса */
  reduced?: boolean;
}

export function hscroll(el: HTMLElement, opts: HScrollOpts = {}) {
  let o = opts;
  let raf = 0;
  let mode: 'idle' | 'inertia' | 'wheel' = 'idle';
  let v = 0;
  let target = 0;
  let last = 0;

  const max = () => el.scrollWidth - el.clientWidth;
  const edges = () => o.onedges?.({ left: el.scrollLeft > 2, right: el.scrollLeft < max() - 2 });
  const stop = () => {
    cancelAnimationFrame(raf);
    mode = 'idle';
  };

  function frame(now: number) {
    const dt = Math.min(40, now - last);
    last = now;
    if (mode === 'inertia') {
      const s = inertiaStep(v, dt);
      el.scrollLeft -= s.dx;
      v = s.v;
      const atEdge = el.scrollLeft <= 0 || el.scrollLeft >= max();
      if (v === 0 || atEdge) return stop();
    } else if (mode === 'wheel') {
      const next = approach(el.scrollLeft, target, dt);
      el.scrollLeft = next;
      if (next === target || Math.abs(el.scrollLeft - target) < 1) return stop();
    } else return;
    raf = requestAnimationFrame(frame);
  }
  const run = (m: 'inertia' | 'wheel') => {
    if (mode !== m) {
      cancelAnimationFrame(raf);
      mode = m;
      last = performance.now();
      raf = requestAnimationFrame(frame);
    }
  };

  /* ---------- перетаскивание мышью ---------- */
  let down: { x: number; left: number; id: number } | null = null;
  let dragging = false;
  let samples: Sample[] = [];

  function onDown(e: PointerEvent) {
    // только мышь и левая кнопка: на сенсоре — родная прокрутка пальцем
    if (e.pointerType !== 'mouse' || e.button !== 0) return;
    stop();
    down = { x: e.clientX, left: el.scrollLeft, id: e.pointerId };
    dragging = false;
    samples = [{ t: e.timeStamp, x: e.clientX }];
  }
  function onMove(e: PointerEvent) {
    if (!down || e.pointerId !== down.id) return;
    const dx = e.clientX - down.x;
    if (!dragging) {
      if (Math.abs(dx) < DRAG_THRESHOLD || max() <= 0) return;
      dragging = true;
      el.setPointerCapture(e.pointerId);
      el.classList.add('grabbing');
    }
    el.scrollLeft = down.left - dx;
    samples.push({ t: e.timeStamp, x: e.clientX });
    if (samples.length > 12) samples.shift();
  }
  function onUp(e: PointerEvent) {
    if (!down || e.pointerId !== down.id) return;
    down = null;
    if (!dragging) return;
    el.classList.remove('grabbing');
    if (el.hasPointerCapture(e.pointerId)) el.releasePointerCapture(e.pointerId);
    // после перетаскивания клик не срабатывает: ловим один ближайший click
    const block = (ev: Event) => {
      ev.preventDefault();
      ev.stopPropagation();
    };
    el.addEventListener('click', block, { capture: true, once: true });
    setTimeout(() => el.removeEventListener('click', block, { capture: true }), 0);
    v = o.reduced ? 0 : velocity(samples);
    if (Math.abs(v) > 0.05) run('inertia');
    dragging = false;
  }
  // картинки и ссылки внутри ленты не «утаскиваются» браузером
  const noNativeDrag = (e: DragEvent) => e.preventDefault();

  /* ---------- колесо ---------- */
  function onWheel(e: WheelEvent) {
    if (e.ctrlKey) return;
    // тачпад с горизонтальным жестом — родная прокрутка
    if (Math.abs(e.deltaX) > Math.abs(e.deltaY)) return;
    const delta = e.deltaY * (e.deltaMode === 1 ? 40 : 1);
    const base = mode === 'wheel' ? target : el.scrollLeft;
    const t = wheelTarget(base, delta, max());
    if (t === null) return; // у края — пусть крутится страница
    e.preventDefault();
    if (o.reduced) {
      el.scrollLeft = t;
      return;
    }
    target = t;
    run('wheel');
  }

  const onScroll = () => edges();
  const ro = new ResizeObserver(() => edges());
  ro.observe(el);
  el.addEventListener('pointerdown', onDown);
  el.addEventListener('pointermove', onMove);
  el.addEventListener('pointerup', onUp);
  el.addEventListener('pointercancel', onUp);
  el.addEventListener('dragstart', noNativeDrag);
  el.addEventListener('wheel', onWheel, { passive: false });
  el.addEventListener('scroll', onScroll, { passive: true });
  el.classList.add('hscroll');
  queueMicrotask(edges);

  return {
    update(next: HScrollOpts) {
      o = next;
      edges();
    },
    destroy() {
      stop();
      ro.disconnect();
      el.removeEventListener('pointerdown', onDown);
      el.removeEventListener('pointermove', onMove);
      el.removeEventListener('pointerup', onUp);
      el.removeEventListener('pointercancel', onUp);
      el.removeEventListener('dragstart', noNativeDrag);
      el.removeEventListener('wheel', onWheel);
      el.removeEventListener('scroll', onScroll);
    },
  };
}
