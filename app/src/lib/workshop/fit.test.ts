// Вписывание манекена в сцену (27.11, «аксессуары не влезают»): шаги сходятся, всё нарисованное — внутри рамки.
import { describe, expect, it } from 'vitest';
import { PAD, fitStep, type Fit, type Rect } from './fit';

const stage: Rect = { left: 0, top: 0, right: 600, bottom: 560 };
/** Модель сцены: габариты фигуры пропорциональны масштабу (от точки опоры у ног), сдвиг двигает всё. */
function drawn(nat: Rect, f: Fit): Rect {
  const ax = 300, ay = 500; // точка опоры — ноги манекена
  const sc = (v: number, a: number) => a + (v - a) * f.scale;
  return { left: sc(nat.left, ax), right: sc(nat.right, ax), top: sc(nat.top, ay) + f.dy, bottom: sc(nat.bottom, ay) + f.dy };
}
function settle(nat: Rect, start: Fit = { scale: 1, dy: 0 }) {
  let f = start;
  for (let i = 0; i < 8; i++) {
    const r = fitStep(drawn(nat, f), stage, f);
    f = { scale: r.scale, dy: r.dy };
    if (r.done) break;
  }
  return f;
}
const inside = (b: Rect) =>
  b.left >= stage.left + PAD.x - 1 && b.right <= stage.right - PAD.x + 1 && b.top >= stage.top + PAD.top - 1 && b.bottom <= stage.bottom - PAD.bottom + 1;

describe('вписывание манекена в сцену', () => {
  it('обычный образ влезает — ничего не меняется', () => {
    const nat = { left: 220, right: 380, top: 120, bottom: 500 };
    expect(settle(nat)).toEqual({ scale: 1, dy: 0 });
  });
  it('высокая шляпа: фигура опускается, а если места не хватает — уменьшается', () => {
    const hat = { left: 220, right: 380, top: 20, bottom: 500 };
    const f = settle(hat);
    expect(inside(drawn(hat, f))).toBe(true);
    expect(f.scale).toBe(1); // сдвига вниз хватило — без уменьшения
    const witch = { left: 220, right: 380, top: -120, bottom: 520 };
    const g = settle(witch);
    expect(g.scale).toBeLessThan(1);
    expect(inside(drawn(witch, g))).toBe(true);
  });
  it('широкие крылья — уменьшение по ширине', () => {
    const wings = { left: -40, right: 650, top: 120, bottom: 500 };
    const f = settle(wings);
    expect(f.scale).toBeLessThan(0.9);
    expect(inside(drawn(wings, f))).toBe(true);
  });
  it('сняли крылья — манекен возвращается к исходному размеру', () => {
    const wings = { left: -40, right: 650, top: 120, bottom: 500 };
    const small = settle({ left: 220, right: 380, top: 120, bottom: 500 }, settle(wings));
    expect(small).toEqual({ scale: 1, dy: 0 });
  });
});
