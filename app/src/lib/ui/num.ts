// Общие контролы Студии (lib/ui): числа для Stepper и Slider — разбор ввода, шаг, границы, протяжка мышью.

export interface NumLimits {
  min?: number;
  max?: number;
  step?: number;
  int?: boolean;
}

/** «12,5», « 7 », «-3» → число; пусто и мусор → null */
export function parseNum(s: string): number | null {
  const t = s.trim().replace(/\s+/g, '').replace(',', '.').replace(/^[−–]/, '-');
  if (!t || !/^[-+]?(\d+\.?\d*|\.\d+)(e[-+]?\d+)?$/i.test(t)) return null;
  const v = Number(t);
  return Number.isFinite(v) ? v : null;
}

/** В границы и без хвостов плавающей точки; целое — если int */
export function clampNum(v: number, l: NumLimits): number | null {
  if (!Number.isFinite(v)) return null;
  let x = l.int ? Math.round(v) : Number(v.toFixed(6));
  if (l.min !== undefined && x < l.min) x = l.min;
  if (l.max !== undefined && x > l.max) x = l.max;
  return Object.is(x, -0) ? 0 : x;
}

/** Множитель шага от клавиш: Shift ×10, Alt ×0,1 */
export const stepMul = (e?: { shiftKey?: boolean; altKey?: boolean } | null) => (e?.shiftKey ? 10 : e?.altKey ? 0.1 : 1);

/** Протяжка по числу: 6 px — один шаг */
export const dragSteps = (dx: number) => Math.trunc(dx / 6);

// min2: разряды только с 10 000 (у ru в CLDR группировка с 1000)
const RU = new Intl.NumberFormat('ru-RU', { maximumFractionDigits: 6, useGrouping: 'min2' } as unknown as Intl.NumberFormatOptions);

/** Показ по-русски: запятая, разряды — с 10 000 (1000 без пробела), без хвостов плавающей точки */
export function fmtNum(v: number): string {
  if (!Number.isFinite(v)) return '—';
  return RU.format(Number(v.toFixed(6))).replace('-', '−');
}

/** −10% / +10%: у маленьких целых (вес 1–9) 10% меньше единицы — тогда шаг ±1; у нуля — ±step */
export function pctNum(v: number, dir: 1 | -1, l: NumLimits): number {
  let d = Math.abs(v) * 0.1;
  if (v === 0) d = l.step ?? 1;
  else if (l.int && d < 1) d = 1;
  return v + dir * d;
}
