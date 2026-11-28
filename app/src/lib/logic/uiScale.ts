// «Размер интерфейса» (28.11: владелец плохо видит мелкие буквы на своём мониторе): 90–150 %, шаг 5 %.
// Применяется CSS-зумом всего #app (base.css, --ui-zoom), хранится у лаунчера (localStorage), а не в ядре.
export const UI_SCALE_MIN = 90;
export const UI_SCALE_MAX = 150;
export const UI_SCALE_STEP = 5;
/** Быстрые варианты в настройках */
export const UI_SCALE_PRESETS = [90, 100, 110, 125, 150] as const;

/** Любое значение (старое 115/130, мусор из хранилища) → целое в границах, кратное шагу. */
export function clampUiScale(v: unknown): number {
  const n = typeof v === 'number' ? v : typeof v === 'string' ? Number(v) : NaN;
  if (!Number.isFinite(n)) return 100;
  const s = Math.round(n / UI_SCALE_STEP) * UI_SCALE_STEP;
  return Math.min(UI_SCALE_MAX, Math.max(UI_SCALE_MIN, s));
}

/** Ctrl + «+» / «−» / «0»: следующий размер или 100 %. */
export function stepUiScale(cur: number, dir: 1 | -1 | 0): number {
  return dir === 0 ? 100 : clampUiScale(clampUiScale(cur) + dir * UI_SCALE_STEP);
}
