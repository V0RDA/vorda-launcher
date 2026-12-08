import { describe, expect, it } from 'vitest';
import { clampNum, dragSteps, fmtNum, parseNum, pctNum, stepMul } from './num';

describe('числа общих контролов', () => {
  it('ввод: запятая, пробелы, мусор', () => {
    expect(parseNum('12,5')).toBe(12.5);
    expect(parseNum(' -3 ')).toBe(-3);
    expect(parseNum('1 000')).toBe(1000);
    expect(parseNum('')).toBeNull();
    expect(parseNum('abc')).toBeNull();
    expect(parseNum('1.2.3')).toBeNull();
  });
  it('границы, целые, хвосты точки', () => {
    expect(clampNum(0.1 + 0.2, {})).toBe(0.3);
    expect(clampNum(7.6, { int: true })).toBe(8);
    expect(clampNum(-5, { min: 0 })).toBe(0);
    expect(clampNum(500, { max: 255 })).toBe(255);
    expect(clampNum(NaN, {})).toBeNull();
    expect(Object.is(clampNum(-0.0000001, {}), 0)).toBe(true);
  });
  it('шаг от клавиш и протяжки, показ', () => {
    expect(stepMul({ shiftKey: true })).toBe(10);
    expect(stepMul({ altKey: true })).toBe(0.1);
    expect(stepMul(null)).toBe(1);
    expect(dragSteps(13)).toBe(2);
    expect(dragSteps(-7)).toBe(-1);
    expect(fmtNum(1.5000000001)).toBe('1,5');
    expect(fmtNum(8.25)).toBe('8,25');
    expect(fmtNum(1000)).toBe('1000');
    expect(parseNum(fmtNum(12345.5))).toBe(12345.5);
    expect(parseNum(fmtNum(-3.5))).toBe(-3.5);
  });
  it('−10% / +10% у маленьких целых не стоят на месте', () => {
    expect(clampNum(pctNum(1, -1, { int: true, min: 0 }), { int: true, min: 0 })).toBe(0);
    expect(clampNum(pctNum(2, 1, { int: true }), { int: true })).toBe(3);
    expect(pctNum(50, 1, { int: true })).toBe(55);
    expect(pctNum(0, 1, { step: 0.5 })).toBe(0.5);
  });
});
