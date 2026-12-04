// Вписывание манекена в сцену Мастерской (27.11, «аксессуары не влезают»). Раньше размер манекена считался только
// от высоты окна: высокие шляпы (Шляпа ведьмы, Звездочёт) и крылья «Феникс» вылезали за рамку уже на 1366×800,
// а в окне поменьше — треть вещей. Теперь после смены вещей меряется то, что реально нарисовано, и фигура
// уменьшается и сдвигается по вертикали, чтобы всё влезло с полями. Чистый шаг — fitStep (тест — fit.test.ts).

export interface Rect {
  left: number;
  top: number;
  right: number;
  bottom: number;
}
export interface Fit {
  /** множитель размера манекена (1 — исходный, не больше) */
  scale: number;
  /** сдвиг фигуры по вертикали, px (вниз — плюс) */
  dy: number;
}
/** Поля сцены: сверху — место под чипы «Надето». */
export const PAD = { x: 18, top: 54, bottom: 14 };
const MIN = 0.45;

/**
 * Один шаг: по габаритам нарисованного (b) и рамке сцены (s) — новый масштаб и сдвиг. Габариты пропорциональны
 * масштабу, поэтому масштаб считается сразу; сдвиг — по тому, что вылезает сверху или снизу, и возвращается к нулю,
 * когда есть запас. Повторять, пока done.
 */
export function fitStep(b: Rect, s: Rect, cur: Fit, pad = PAD): Fit & { done: boolean } {
  const bw = Math.max(1, b.right - b.left), bh = Math.max(1, b.bottom - b.top);
  const W = s.right - s.left - 2 * pad.x, H = s.bottom - s.top - pad.top - pad.bottom;
  // по горизонтали фигура стоит по центру сцены и масштабируется от него: важен дальний край (питомец справа)
  const cx = (s.left + s.right) / 2, half = Math.max(1, cx - b.left, b.right - cx);
  const k = Math.min(1 / cur.scale, W / 2 / half, W / bw, H / bh);
  const scale = Math.max(MIN, Math.min(1, cur.scale * k));
  if (Math.abs(scale - cur.scale) > 0.01) return { scale: +scale.toFixed(3), dy: cur.dy, done: false };
  const over = { top: s.top + pad.top - b.top, bottom: b.bottom - (s.bottom - pad.bottom) };
  let dy = cur.dy;
  if (over.top > 0.5 && over.bottom <= 0) dy += Math.min(over.top, -over.bottom);
  else if (over.bottom > 0.5 && over.top <= 0) dy -= Math.min(over.bottom, -over.top);
  else if (dy > 0 && over.top < 0) dy -= Math.min(dy, -over.top); // запас сверху — вернуть вверх
  else if (dy < 0 && over.bottom < 0) dy += Math.min(-dy, -over.bottom);
  dy = Math.round(dy);
  return { scale: cur.scale, dy, done: Math.abs(dy - cur.dy) < 1 };
}

/** Габариты всего, что рисует пиксели внутри манекена (листья), без невидимых контейнеров ауры и тени. */
export function drawnRect(root: Element): Rect | null {
  let left = Infinity, top = Infinity, right = -Infinity, bottom = -Infinity;
  for (const e of root.querySelectorAll('*')) {
    if (e.childElementCount && e.tagName !== 'svg') continue;
    // холст WebGL2-манекена больше фигуры (место под крылья и ауру) — габарит фигуры даёт его рамка .gl-bounds
    if (e.closest('.aura, .mq-shadow, svg *, canvas.gl')) continue;
    const r = e.getBoundingClientRect();
    if (r.width < 0.5 || r.height < 0.5) continue;
    left = Math.min(left, r.left);
    top = Math.min(top, r.top);
    right = Math.max(right, r.right);
    bottom = Math.max(bottom, r.bottom);
  }
  return left < right ? { left, top, right, bottom } : null;
}
