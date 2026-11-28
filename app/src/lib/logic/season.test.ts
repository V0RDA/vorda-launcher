import { describe, expect, it } from 'vitest';
import { msToMidnight, winterInfo, winterOn } from './season';

const d = (y: number, m: number, day: number, h = 12) => new Date(y, m - 1, day, h);

describe('зимний сезон', () => {
  it('идёт с 1 декабря по 15 января включительно', () => {
    expect(winterInfo(d(2026, 11, 30))).toBeNull();
    expect(winterInfo(d(2026, 12, 1, 0))).toMatchObject({ day: 1, total: 46, left: 45, newYear: 2027 });
    expect(winterInfo(d(2026, 12, 31))).toMatchObject({ day: 31 });
    expect(winterInfo(d(2027, 1, 1))).toMatchObject({ day: 32, newYear: 2027 });
    expect(winterInfo(d(2027, 1, 15, 23))).toMatchObject({ day: 46, left: 0 });
    expect(winterInfo(d(2027, 1, 16))).toBeNull();
    expect(winterInfo(d(2027, 7, 1))).toBeNull();
  });
  it('високосный год не сбивает счёт', () => expect(winterInfo(d(2028, 1, 15))).toMatchObject({ day: 46, total: 46 }));
  it('режим: авто по датам, всегда, выключено', () => {
    expect(winterOn('auto', d(2026, 12, 10))).toBe(true);
    expect(winterOn(undefined, d(2026, 12, 10))).toBe(true);
    expect(winterOn('auto', d(2026, 11, 21))).toBe(false);
    expect(winterOn('on', d(2026, 6, 1))).toBe(true);
    expect(winterOn('off', d(2026, 12, 25))).toBe(false);
  });
  it('перепроверка — в полночь', () => {
    expect(msToMidnight(new Date(2026, 11, 1, 23, 0, 0))).toBe(3_600_000);
  });
});
