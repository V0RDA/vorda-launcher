import { describe, expect, it } from 'vitest';
import { blank, brushCells, capeLayout, CLEAR, fill, History, line, paint, pictureProblem, readDraft, royalty, toHex, toNum } from './grid';

describe('Ателье: холст', () => {
  it('пустой плащ без прозрачных клеток, граффити — прозрачное', () => {
    expect(blank('cape')).toHaveLength(160);
    expect(blank('cape').every((p) => p >= 0)).toBe(true);
    expect(blank('graffiti')).toHaveLength(256);
    expect(blank('graffiti').every((p) => p === CLEAR)).toBe(true);
  });
  it('кисть с зеркалом красит две клетки, по центру нечётной ширины — одну', () => {
    expect(brushCells(0, 10, true)).toEqual([0, 9]);
    expect(brushCells(12, 10, true)).toEqual([12, 17]);
    expect(brushCells(7, 15, true)).toEqual([7]);
    const px = paint(blank('cape'), 10, 21, 0xff0000, true);
    expect(px[21]).toBe(0xff0000);
    expect(px[28]).toBe(0xff0000);
  });
  it('та же краска — тот же массив (нечего класть в историю)', () => {
    const px = blank('cape');
    expect(paint(px, 10, 3, px[3])).toBe(px);
  });
  it('линия без дыр между далёкими клетками', () => {
    const l = line(0, 9 + 10 * 3, 10);
    expect(l[0]).toBe(0);
    expect(l.at(-1)).toBe(39);
    for (let k = 1; k < l.length; k++) {
      const a = l[k - 1], b = l[k];
      expect(Math.abs((a % 10) - (b % 10))).toBeLessThanOrEqual(1);
      expect(Math.abs(Math.floor(a / 10) - Math.floor(b / 10))).toBeLessThanOrEqual(1);
    }
    expect(line(5, 5, 10)).toEqual([5]);
  });
  it('заливка — только связная область одного цвета', () => {
    let px = blank('cape');
    for (let y = 0; y < 16; y++) px = paint(px, 10, y * 10 + 4, 0xffffff);
    const f = fill(px, 10, 0, 0x00ff00);
    expect(f[0]).toBe(0x00ff00);
    expect(f[3 + 10 * 15]).toBe(0x00ff00);
    expect(f[5]).toBe(px[5]);
    expect(f[4]).toBe(0xffffff);
    expect(fill(px, 10, 0, px[0])).toBe(px);
  });
  it('отменить и вернуть', () => {
    const h = new History(3);
    let px = blank('cape');
    h.push(px);
    px = paint(px, 10, 0, 1);
    h.push(px);
    px = paint(px, 10, 1, 2);
    const u1 = h.undo(px)!;
    expect(u1[1]).not.toBe(2);
    expect(u1[0]).toBe(1);
    const r = h.redo(u1)!;
    expect(r[1]).toBe(2);
    expect(h.undo(r)).not.toBeNull();
    expect(h.undo(u1)).not.toBeNull();
    expect(h.canUndo).toBe(false);
    for (let k = 0; k < 5; k++) h.push(px);
    let n = 0;
    while (h.undo(px)) n++;
    expect(n).toBe(3);
  });
  it('проверка картинки как на сайте', () => {
    expect(pictureProblem(blank('graffiti'))).toMatch(/пустая/);
    expect(pictureProblem(blank('cape'))).toMatch(/Одним цветом/);
    expect(pictureProblem(paint(blank('cape'), 10, 0, 0xffffff))).toBeNull();
  });
  it('раскладка плаща 64×32: спинка с x 1, y 1, изнанка темнее', () => {
    const px = Array.from({ length: 160 }, (_, i) => i * 1000);
    const t = capeLayout(px);
    expect(t).toHaveLength(64 * 32);
    expect(t[64 + 1]).toBe(px[0]);
    expect(t[16 * 64 + 10]).toBe(px[159]);
    expect(t[64 + 21]).toBeLessThanOrEqual(px[0]);
    expect(t[0]).toBe(CLEAR);
  });
  it('черновик: битый и чужого размера не принимается', () => {
    const ok = JSON.stringify({ kind: 'cape', px: blank('cape'), name: 'Рассвет', price: 60 });
    expect(readDraft(ok, 'cape')?.name).toBe('Рассвет');
    expect(readDraft(ok, 'graffiti')).toBeNull();
    expect(readDraft('{', 'cape')).toBeNull();
    expect(readDraft(JSON.stringify({ kind: 'cape', px: [...blank('cape').slice(1), CLEAR] }), 'cape')).toBeNull();
    expect(readDraft(JSON.stringify({ kind: 'graffiti', px: blank('graffiti') }), 'graffiti')).not.toBeNull();
  });
  it('доля автора и цвета', () => {
    expect(royalty(60, 50)).toBe(30);
    expect(royalty(45, 50)).toBe(22);
    expect(toHex(toNum('#ffd36b'))).toBe('#ffd36b');
    expect(toHex(CLEAR)).toBe('transparent');
  });
});
