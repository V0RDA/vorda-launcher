// Плоскости-атласы (N21): та же картинка, что у прямоугольников граней, но слоёв в разы меньше.
import { describe, expect, it } from 'vitest';
import models from '../../../public/nexus/models.json';
import catalogJson from '../../../public/skinplus/catalog.json';
import { faceCount, planeCss, SheetCache, sheetOf, type RGBA } from './planes';
import { meshChunk, type Quad, type VModel } from './vox';
import type { Catalog } from '../skins/skinplus';

const cat = catalogJson as unknown as Catalog;
const all = models as unknown as Record<string, VModel>;
const grey = (c: number): RGBA => [c * 10, c * 10, c * 10, 255];

describe('плоскости-атласы', () => {
  it('грани одной плоскости — один слой, цвета каждой клетки на месте', () => {
    // плоскость +z (f 4) на z=1: два прямоугольника разного цвета с дыркой между ними; ещё один на z=3
    const quads: Quad[] = [
      { f: 4, plane: 1, u: 0, v: 0, w: 2, h: 1, c: 1 },
      { f: 4, plane: 1, u: 3, v: 0, w: 1, h: 2, c: 2 },
      { f: 4, plane: 3, u: 0, v: 0, w: 1, h: 1, c: 3 },
    ];
    const s = sheetOf(quads, (c) => grey(c));
    expect(s.planes.length).toBe(2);
    const p = s.planes.find((x) => x.plane === 1)!;
    expect([p.u, p.v, p.w, p.h]).toEqual([0, 0, 4, 2]);
    const at = (u: number, v: number) => Array.from(s.px.slice(((p.y + v) * s.w + p.x + u) * 4, ((p.y + v) * s.w + p.x + u) * 4 + 4));
    expect(at(0, 0)).toEqual([10, 10, 10, 255]);
    expect(at(1, 0)).toEqual([10, 10, 10, 255]);
    expect(at(2, 0)[3]).toBe(0); // дырка прозрачная
    expect(at(3, 1)).toEqual([20, 20, 20, 255]);
    expect(at(0, 1)[3]).toBe(0);
  });
  it('плоскости в атласе не налезают друг на друга и не выходят за край', () => {
    const quads = cat.hair['hair-curls'].pieces.flatMap((p) => meshChunk(p.chunk.vox));
    const s = sheetOf(quads, () => [1, 1, 1, 255]);
    for (const a of s.planes) {
      expect(a.x + a.w).toBeLessThanOrEqual(s.w);
      expect(a.y + a.h).toBeLessThanOrEqual(s.h);
    }
    for (let i = 0; i < s.planes.length; i++)
      for (let j = i + 1; j < s.planes.length; j++) {
        const a = s.planes[i], b = s.planes[j];
        const apart = a.x + a.w <= b.x || b.x + b.w <= a.x || a.y + a.h <= b.y || b.y + b.h <= a.y;
        expect(apart).toBe(true);
      }
  });
  it('все видимые клетки граней попадают в атлас: площадь не теряется', () => {
    for (const p of cat.hair['hair-braids'].pieces) {
      const quads = meshChunk(p.chunk.vox);
      const s = sheetOf(quads, () => [9, 9, 9, 255]);
      let filled = 0;
      for (let i = 3; i < s.px.length; i += 4) if (s.px[i]) filled++;
      expect(filled).toBe(quads.reduce((n, q) => n + q.w * q.h, 0));
    }
  });
  it('слоёв в разы меньше, чем граней: тяжёлые причёски и крылья', () => {
    for (const id of ['hair-curls', 'hair-starmane', 'hair-waves']) {
      const pieces = cat.hair[id].pieces;
      const faces = pieces.reduce((n, p) => n + faceCount(p.chunk.vox), 0);
      const quads = pieces.reduce((n, p) => n + meshChunk(p.chunk.vox).length, 0);
      const layers = pieces.reduce((n, p) => n + sheetOf(meshChunk(p.chunk.vox), () => [0, 0, 0, 255]).planes.length, 0);
      expect(layers * 6).toBeLessThan(quads); // было: каждый прямоугольник — слой
      expect(layers * 15).toBeLessThan(faces);
    }
    const dragon = all['wings:dragon'];
    const q = dragon.parts.flatMap((p) => p.chunks.flatMap((ch) => meshChunk(ch.vox))).length;
    const l = dragon.parts.reduce((n, p) => n + p.chunks.reduce((m, ch) => m + sheetOf(meshChunk(ch.vox), () => [0, 0, 0, 255]).planes.length, 0), 0);
    expect(l * 4).toBeLessThan(q);
  });
  it('лицевая сторона слоя смотрит из вокселя наружу (для backface-visibility: hidden)', () => {
    // столбец 2 матрицы — нормаль слоя; для −x (f 1) она должна быть −x, для +y (f 2) — +y
    const col2 = (css: string) => css.slice(9, -1).split(',').map(Number).slice(8, 11);
    expect(col2(planeCss({ f: 0, plane: 2, u: 0, v: 0 }, 1))).toEqual([1, 0, 0]);
    expect(col2(planeCss({ f: 1, plane: 0, u: 0, v: 0 }, 1))).toEqual([-1, 0, 0]);
    expect(col2(planeCss({ f: 2, plane: 5, u: 0, v: 0 }, 1))).toEqual([0, 1, 0]);
    expect(col2(planeCss({ f: 5, plane: 0, u: 0, v: 0 }, 1))).toEqual([0, 0, -1]);
    // перенос: плоскость по нормали, u и v по своим осям (−x: u — ось z, v — ось y)
    const m = planeCss({ f: 1, plane: 3, u: 4, v: 5 }, 2).slice(9, -1).split(',').map(Number);
    expect(m.slice(12, 15)).toEqual([6, 10, 8]);
  });
  it('кэш атласов: тот же кусок и ключ — тот же атлас; старые варианты вытесняются', () => {
    const c = new SheetCache<object>(2);
    const owner = {};
    let made = 0;
    const mk = () => (made++, sheetOf([], () => [0, 0, 0, 0]));
    const a = c.get(owner, 'a', mk);
    expect(c.get(owner, 'a', mk)).toBe(a);
    c.get(owner, 'b', mk);
    c.get(owner, 'c', mk);
    expect(c.size(owner)).toBe(2);
    expect(made).toBe(3);
    c.get(owner, 'a', mk); // вытеснен — строится заново
    expect(made).toBe(4);
  });
});
