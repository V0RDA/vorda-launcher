// Листание зажатием мыши (27.11): порог клика и затухание инерции.
import { describe, expect, it } from 'vitest';
import { DRAG_PX, flingStep, isDrag } from './dragScroll';

describe('листание зажатием', () => {
  it('сдвиг меньше порога — это клик, больше — перетаскивание', () => {
    expect(isDrag(3, 3)).toBe(false);
    expect(isDrag(DRAG_PX, 0)).toBe(true);
    expect(isDrag(0, -10)).toBe(true);
  });
  it('инерция затухает и не зависит от частоты кадров', () => {
    const at60 = Array.from({ length: 60 }).reduce<number>((v) => flingStep(v, 16), 2);
    const at30 = Array.from({ length: 30 }).reduce<number>((v) => flingStep(v, 32), 2);
    expect(at60).toBeLessThan(0.02);
    expect(at30).toBeCloseTo(at60, 6);
  });
});
