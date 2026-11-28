// Листание зажатием мыши (27.11, просьба владельца): по ленте разделов Мастерской и по спискам вещей. Зажал и
// потянул — лента едет за мышью (с инерцией после отпускания); клик без сдвига — обычный клик. Пальцем на тач-экране
// листает сам браузер — действие работает только для мыши. Логика порога и инерции — чистые функции (тест рядом).

/** Сдвиг, после которого нажатие считается перетаскиванием, а не кликом (px). */
export const DRAG_PX = 6;
export const isDrag = (dx: number, dy: number) => Math.hypot(dx, dy) >= DRAG_PX;
/** Скорость инерции после отпускания (px/мс) по последним движениям; затухание — множитель за кадр 16 мс. */
export function flingStep(v: number, dt: number): number {
  return v * Math.pow(0.92, dt / 16);
}

/** Svelte-действие: use:dragScroll. Ось — та, по которой контейнер переполнен (обе — тоже можно). */
export function dragScroll(el: HTMLElement) {
  let id: number | null = null, sx = 0, sy = 0, left = 0, top = 0, dragging = false;
  let lx = 0, ly = 0, lt = 0, vx = 0, vy = 0, raf = 0;
  const reduce = typeof matchMedia !== 'undefined' && matchMedia('(prefers-reduced-motion: reduce)').matches;

  const down = (e: PointerEvent) => {
    if (e.pointerType !== 'mouse' || e.button !== 0) return;
    if ((e.target as HTMLElement).closest('input, textarea, select, [contenteditable], [data-no-drag]')) return;
    cancelAnimationFrame(raf);
    id = e.pointerId;
    sx = lx = e.clientX;
    sy = ly = e.clientY;
    lt = performance.now();
    left = el.scrollLeft;
    top = el.scrollTop;
    dragging = false;
    vx = vy = 0;
  };
  const move = (e: PointerEvent) => {
    if (e.pointerId !== id) return;
    const dx = e.clientX - sx, dy = e.clientY - sy;
    if (!dragging) {
      if (!isDrag(dx, dy)) return;
      dragging = true;
      el.setPointerCapture(e.pointerId);
      el.classList.add('dragging');
    }
    const now = performance.now(), dt = Math.max(1, now - lt);
    vx = (lx - e.clientX) / dt;
    vy = (ly - e.clientY) / dt;
    lx = e.clientX;
    ly = e.clientY;
    lt = now;
    el.scrollLeft = left - dx;
    el.scrollTop = top - dy;
  };
  const up = (e: PointerEvent) => {
    if (e.pointerId !== id) return;
    id = null;
    if (!dragging) return;
    el.classList.remove('dragging');
    // клик после перетаскивания не должен выбрать вещь под курсором
    const eat = (c: Event) => {
      c.stopPropagation();
      c.preventDefault();
    };
    el.addEventListener('click', eat, { capture: true, once: true });
    setTimeout(() => el.removeEventListener('click', eat, { capture: true }), 0);
    if (reduce) return;
    let last = performance.now();
    const fling = (now: number) => {
      const dt = now - last;
      last = now;
      vx = flingStep(vx, dt);
      vy = flingStep(vy, dt);
      el.scrollLeft += vx * dt;
      el.scrollTop += vy * dt;
      if (Math.abs(vx) + Math.abs(vy) > 0.02) raf = requestAnimationFrame(fling);
    };
    raf = requestAnimationFrame(fling);
  };
  // колесо мыши по горизонтальной ленте — тоже листает её (вертикальную прокрутку превращает в горизонтальную)
  const wheel = (e: WheelEvent) => {
    if (el.scrollWidth <= el.clientWidth || el.scrollHeight > el.clientHeight || Math.abs(e.deltaX) > Math.abs(e.deltaY)) return;
    el.scrollLeft += e.deltaY;
    e.preventDefault();
  };
  el.addEventListener('pointerdown', down);
  el.addEventListener('pointermove', move);
  el.addEventListener('pointerup', up);
  el.addEventListener('pointercancel', up);
  el.addEventListener('wheel', wheel, { passive: false });
  // перетаскивание картинок браузера мешает листанию
  el.addEventListener('dragstart', (e) => e.preventDefault());
  return {
    destroy() {
      cancelAnimationFrame(raf);
      el.removeEventListener('pointerdown', down);
      el.removeEventListener('pointermove', move);
      el.removeEventListener('pointerup', up);
      el.removeEventListener('pointercancel', up);
      el.removeEventListener('wheel', wheel);
    },
  };
}
