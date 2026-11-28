// Горизонтальные ленты: математика перетаскивания с инерцией и плавного колеса (без DOM — проверяется тестом).

/** Сдвиг, после которого нажатие считается перетаскиванием (а не кликом) */
export const DRAG_THRESHOLD = 6;
/** Затухание инерции: скорость умножается на exp(-FRICTION·мс) */
export const FRICTION = 0.004;
/** Ниже этой скорости (px/мс) инерция останавливается */
export const MIN_SPEED = 0.02;

export interface Sample {
  t: number;
  x: number;
}

/** Скорость пальца/мыши (px/мс) по последним ~100 мс движения; + — движение вправо */
export function velocity(samples: Sample[], windowMs = 100): number {
  if (samples.length < 2) return 0;
  const last = samples[samples.length - 1];
  let first = samples[samples.length - 2];
  for (let i = samples.length - 2; i >= 0; i--) {
    if (last.t - samples[i].t > windowMs) break;
    first = samples[i];
  }
  const dt = last.t - first.t;
  return dt > 0 ? (last.x - first.x) / dt : 0;
}

/** Один кадр инерции: на сколько сдвинуть и какая скорость дальше */
export function inertiaStep(v: number, dt: number): { dx: number; v: number } {
  const k = Math.exp(-FRICTION * dt);
  // интеграл v·e^(−f·t) за dt
  const dx = (v * (1 - k)) / FRICTION;
  const nv = v * k;
  return { dx, v: Math.abs(nv) < MIN_SPEED ? 0 : nv };
}

/** Полный путь инерции от скорости v (для тестов и предсказания) */
export function inertiaDistance(v: number): number {
  return v / FRICTION;
}

/**
 * Колесо → горизонтальная прокрутка. Возвращает новую цель или null, если ленту крутить некуда
 * (тогда колесо прокручивает страницу как обычно).
 */
export function wheelTarget(target: number, delta: number, max: number): number | null {
  if (max <= 0) return null;
  if ((delta < 0 && target <= 0) || (delta > 0 && target >= max)) return null;
  return Math.max(0, Math.min(max, target + delta));
}

/** Плавное приближение к цели за кадр (экспоненциально, не зависит от частоты кадров) */
export function approach(cur: number, target: number, dt: number, speed = 0.018): number {
  const k = 1 - Math.exp(-speed * dt);
  const next = cur + (target - cur) * k;
  return Math.abs(target - next) < 0.5 ? target : next;
}
