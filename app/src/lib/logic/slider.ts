// Математика ползунка: одна для мыши, колеса и клавиш (ТЗ §4.8).

export interface Range {
  min: number;
  max: number;
  step: number;
}

export function clamp(v: number, min: number, max: number): number {
  return Math.min(max, Math.max(min, v));
}

/** Привязка к шагу от min с защитой от ошибок плавающей точки. */
export function snap(v: number, r: Range): number {
  const n = Math.round((v - r.min) / r.step);
  const out = r.min + n * r.step;
  const dec = (String(r.step).split('.')[1] || '').length;
  return clamp(Number(out.toFixed(dec)), r.min, r.max);
}

/** Шаг PageUp/PageDown — 10 % диапазона, но не меньше одного шага. */
export function bigStep(r: Range): number {
  return Math.max(r.step, Math.round(((r.max - r.min) * 0.1) / r.step) * r.step);
}

/** Новое значение по клавише или null, если клавиша не наша. */
export function keyValue(key: string, v: number, r: Range): number | null {
  switch (key) {
    case 'ArrowRight':
    case 'ArrowUp':
      return snap(v + r.step, r);
    case 'ArrowLeft':
    case 'ArrowDown':
      return snap(v - r.step, r);
    case 'PageUp':
      return snap(v + bigStep(r), r);
    case 'PageDown':
      return snap(v - bigStep(r), r);
    case 'Home':
      return r.min;
    case 'End':
      return r.max;
    default:
      return null;
  }
}

/** Колесо: вверх — больше. deltaY < 0 означает прокрутку вверх. */
export function wheelValue(deltaY: number, v: number, r: Range): number {
  if (deltaY === 0) return v;
  return snap(v + (deltaY < 0 ? r.step : -r.step), r);
}

/** Значение по позиции указателя внутри дорожки. */
export function pointerValue(clientX: number, left: number, width: number, r: Range): number {
  if (width <= 0) return r.min;
  const t = clamp((clientX - left) / width, 0, 1);
  return snap(r.min + t * (r.max - r.min), r);
}

export function fraction(v: number, r: Range): number {
  if (r.max === r.min) return 0;
  return clamp((v - r.min) / (r.max - r.min), 0, 1);
}
