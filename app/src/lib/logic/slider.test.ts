import { describe, expect, it } from 'vitest';
import { bigStep, fraction, keyValue, pointerValue, snap, wheelValue } from './slider';

const r = { min: 2048, max: 14336, step: 512 };

describe('Slider', () => {
  it('стрелки ±1 шаг и границы', () => {
    expect(keyValue('ArrowRight', 4096, r)).toBe(4608);
    expect(keyValue('ArrowDown', 4096, r)).toBe(3584);
    expect(keyValue('ArrowLeft', 2048, r)).toBe(2048);
    expect(keyValue('ArrowUp', 14336, r)).toBe(14336);
  });
  it('PageUp/PageDown — 10 % диапазона', () => {
    expect(bigStep(r)).toBe(1024);
    expect(keyValue('PageUp', 4096, r)).toBe(5120);
    expect(keyValue('PageDown', 2560, r)).toBe(2048);
  });
  it('Home/End', () => {
    expect(keyValue('Home', 8000, r)).toBe(2048);
    expect(keyValue('End', 8000, r)).toBe(14336);
    expect(keyValue('Enter', 8000, r)).toBeNull();
  });
  it('колесо', () => {
    expect(wheelValue(-100, 4096, r)).toBe(4608);
    expect(wheelValue(100, 4096, r)).toBe(3584);
    expect(wheelValue(0, 4096, r)).toBe(4096);
  });
  it('указатель и привязка к шагу', () => {
    expect(pointerValue(0, 0, 100, r)).toBe(2048);
    expect(pointerValue(100, 0, 100, r)).toBe(14336);
    expect(pointerValue(50, 0, 100, r)).toBe(8192);
    expect(pointerValue(-50, 0, 100, r)).toBe(2048);
  });
  it('дробный шаг без ошибок округления', () => {
    const v = { min: 0, max: 1, step: 0.1 };
    expect(snap(0.30000000000000004, v)).toBe(0.3);
    expect(keyValue('ArrowRight', 0.2, v)).toBe(0.3);
  });
  it('fraction', () => {
    expect(fraction(8192, r)).toBe(0.5);
    expect(fraction(1, { min: 1, max: 1, step: 1 })).toBe(0);
  });
});
