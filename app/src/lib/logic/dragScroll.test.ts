import { describe, expect, it } from 'vitest';
import { approach, inertiaDistance, inertiaStep, velocity, wheelTarget } from './dragScroll';

describe('горизонтальные ленты', () => {
  it('скорость — по последним 100 мс движения', () => {
    expect(velocity([{ t: 0, x: 0 }])).toBe(0);
    expect(velocity([{ t: 0, x: 0 }, { t: 50, x: 100 }, { t: 100, x: 200 }])).toBe(2);
    // старое медленное движение не тянет скорость вниз
    expect(velocity([{ t: 0, x: 0 }, { t: 400, x: 10 }, { t: 450, x: 110 }])).toBe(2);
  });

  it('инерция затухает и останавливается, путь конечен', () => {
    let v = 2;
    let path = 0;
    for (let i = 0; i < 400 && v !== 0; i++) {
      const s = inertiaStep(v, 16);
      path += s.dx;
      v = s.v;
    }
    expect(v).toBe(0);
    expect(path).toBeGreaterThan(400);
    expect(path).toBeLessThanOrEqual(inertiaDistance(2));
  });

  it('колесо крутит ленту в пределах, у края отдаёт прокрутку странице', () => {
    expect(wheelTarget(0, 100, 500)).toBe(100);
    expect(wheelTarget(450, 100, 500)).toBe(500);
    expect(wheelTarget(0, -100, 500)).toBeNull();
    expect(wheelTarget(500, 100, 500)).toBeNull();
    expect(wheelTarget(0, 100, 0)).toBeNull();
  });

  it('плавное приближение доходит до цели', () => {
    let x = 0;
    for (let i = 0; i < 200; i++) x = approach(x, 300, 16);
    expect(x).toBe(300);
    expect(approach(0, 300, 16)).toBeGreaterThan(0);
    expect(approach(0, 300, 16)).toBeLessThan(300);
  });
});
