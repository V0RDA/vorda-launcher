// Баннер профиля 4:1: геометрия обрезки прямоугольником (как avatar.ts для круга). Чистые функции — profile.test.ts.
export const BANNER = { ratio: 4, widths: [1024, 960, 800, 640], maxOutBytes: 800_000, minWidth: 640 } as const;

export interface RectView {
  scale: number;
  x: number;
  y: number;
}

/** Наименьший масштаб: картинка закрывает окно bw×bh целиком. */
export const minScaleRect = (w: number, h: number, bw: number, bh: number) => Math.max(bw / w, bh / h);
export const BANNER_ZOOM = 5;

/** Не дать увести картинку так, чтобы в окне появилась пустота. */
export function clampRect(v: RectView, w: number, h: number, bw: number, bh: number): RectView {
  const min = minScaleRect(w, h, bw, bh);
  const scale = Math.max(min, Math.min(min * BANNER_ZOOM, v.scale));
  const mx = Math.max(0, (w * scale - bw) / 2);
  const my = Math.max(0, (h * scale - bh) / 2);
  return { scale, x: Math.max(-mx, Math.min(mx, v.x)), y: Math.max(-my, Math.min(my, v.y)) };
}

/** Приблизить вокруг точки (px от центра окна): точка под курсором остаётся на месте. */
export function zoomRect(v: RectView, factor: number, px: number, py: number, w: number, h: number, bw: number, bh: number): RectView {
  const next = clampRect({ ...v, scale: v.scale * factor }, w, h, bw, bh);
  const k = next.scale / v.scale;
  return clampRect({ scale: next.scale, x: px - (px - v.x) * k, y: py - (py - v.y) * k }, w, h, bw, bh);
}

/** Какой прямоугольник исходной картинки попадёт в баннер: {sx, sy, sw, sh} в пикселях картинки. */
export function cropBanner(v: RectView, w: number, h: number, bw: number, bh: number) {
  const sw = bw / v.scale, sh = bh / v.scale;
  return { sx: w / 2 - v.x / v.scale - sw / 2, sy: h / 2 - v.y / v.scale - sh / 2, sw, sh };
}
