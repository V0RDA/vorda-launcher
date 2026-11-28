import { describe, expect, it } from 'vitest';
import { UI_SCALE_PRESETS, clampUiScale, stepUiScale } from './uiScale';

describe('размер интерфейса 90–150 % (28.11)', () => {
  it('границы, шаг 5 %, старые значения и мусор', () => {
    expect([clampUiScale(100), clampUiScale(115), clampUiScale(130)]).toEqual([100, 115, 130]);
    expect([clampUiScale(50), clampUiScale(400), clampUiScale(123), clampUiScale('125')]).toEqual([90, 150, 125, 125]);
    expect([clampUiScale(null), clampUiScale(undefined), clampUiScale('x'), clampUiScale(NaN)]).toEqual([100, 100, 100, 100]);
    expect(UI_SCALE_PRESETS.every((p) => clampUiScale(p) === p)).toBe(true);
  });
  it('Ctrl +/−/0', () => {
    expect(stepUiScale(100, 1)).toBe(105);
    expect(stepUiScale(150, 1)).toBe(150);
    expect(stepUiScale(90, -1)).toBe(90);
    expect(stepUiScale(137, -1)).toBe(130);
    expect(stepUiScale(125, 0)).toBe(100);
  });
});
