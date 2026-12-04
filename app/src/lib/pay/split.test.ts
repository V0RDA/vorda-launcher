import { describe, expect, it } from 'vitest';
import { bonusMax, bonusMaxMany, clampBonus, splitPay, spreadBonus } from './split';

describe('окно оплаты: сколько бонусных', () => {
  it('потолок ползунка — примеры владельца', () => {
    expect(bonusMax(100, 100, 50)).toBe(50);
    expect(bonusMax(100, 25, 50)).toBe(25);
    expect(bonusMax(100, 75, 50)).toBe(50);
    expect(bonusMax(100, 0, 50)).toBe(0);
    expect(bonusMax(29, 100, 50)).toBe(14);
    expect(bonusMax(100, 100, 0)).toBe(0); // подарок вордами — только обычные
  });

  it('своё число: границы', () => {
    expect(clampBonus('30', 50)).toBe(30);
    expect(clampBonus('80', 50)).toBe(50);
    expect(clampBonus(-5, 50)).toBe(0);
    expect(clampBonus('12,7', 50)).toBe(12);
    expect(clampBonus(12.7, 50)).toBe(12);
    expect(clampBonus('', 50)).toBe(50);
    expect(clampBonus('abc', 50, 20)).toBe(20);
    expect(clampBonus(Infinity, 50, 0)).toBe(0);
  });

  it('итог: обычных, бонусных, останется', () => {
    expect(splitPay(100, 200, 75, null, 50)).toEqual({ bonus: 50, paid: 50, max: 50, short: 0, leftPaid: 150, leftBonus: 25 });
    expect(splitPay(100, 200, 25, null, 50)).toEqual({ bonus: 25, paid: 75, max: 25, short: 0, leftPaid: 125, leftBonus: 0 });
    expect(splitPay(100, 200, 75, 10, 50)).toEqual({ bonus: 10, paid: 90, max: 50, short: 0, leftPaid: 110, leftBonus: 65 });
    expect(splitPay(100, 200, 75, 0, 50).paid).toBe(100);
  });

  it('обычных не хватает при выбранной сумме — сколько именно', () => {
    const s = splitPay(100, 60, 75, 20, 50);
    expect(s.short).toBe(20);
    expect(s.paid).toBe(80); // нужно обычных — сумма сходится с ценой
    expect(s.leftPaid).toBe(60); // ничего не спишется
    expect(splitPay(100, 60, 75, null, 50).short).toBe(0); // с максимумом хватает
    expect(splitPay(100, 10, 0, null, 50).short).toBe(90);
  });

  it('несколько вещей: общая сумма делится по долям', () => {
    expect(bonusMaxMany([29, 29], 100, 50)).toBe(28);
    expect(bonusMaxMany([29, 29], 20, 50)).toBe(20);
    expect(spreadBonus([29, 29], 20, 50)).toEqual([14, 6]);
    expect(spreadBonus([29, 29], 100, 50)).toEqual([14, 14]);
    expect(spreadBonus([29, 29], 0, 50)).toEqual([0, 0]);
    const s = splitPay(58, 100, 100, null, 50, bonusMaxMany([29, 29], 100, 50));
    expect([s.bonus, s.paid]).toEqual([28, 30]);
  });
});
