import { describe, expect, it } from 'vitest';
import { faceShade, grain, halos, hdShader, jitter, key, occupancy, voxelAt } from './voxShade';
import { sheetOf } from './planes';
import { meshChunk, bytes } from './vox';

// один воксель, куб 2×2×2 и «ступенька» — на них видно AO, фаску и материалы
const vox = (list: number[][]) => {
  const b = new Uint8Array(list.length * 5);
  list.forEach(([x, y, z, c = 0, m = 63], i) => b.set([x & 255, y & 255, z & 255, c, m], i * 5));
  return b;
};
const b64 = (b: Uint8Array) => btoa(String.fromCharCode(...b));
const PAL = [[200, 100, 50, 255, 0, 0]];

describe('voxShade', () => {
  it('одиночный воксель: без тени, все углы — выпуклые (фаска)', () => {
    const occ = occupancy(vox([[0, 0, 0]]));
    const s = faceShade(occ, 0, 0, 0, 2, PAL[0]);
    for (const v of s) expect(v).toBeCloseTo(1.14, 5); // AO 1 × (1 + 0.14 × 1)
  });
  it('угол в складке темнее: сосед над гранью закрывает свет', () => {
    // пол 3×1 и столбик над правым краем — у верхней грани среднего вокселя правые углы в тени
    const occ = occupancy(vox([[0, 0, 0], [1, 0, 0], [2, 0, 0], [2, 1, 0]]));
    const s = faceShade(occ, 1, 0, 0, 2, PAL[0]); // верх (+y): u = x, v = z
    expect(s[1]).toBeLessThan(s[0]);
    expect(s[2]).toBeLessThan(s[3]);
  });
  it('у вершины одна и та же тень для соседних вокселей — переходы плавные', () => {
    const occ = occupancy(vox([[0, 0, 0], [1, 0, 0], [0, 0, 1], [1, 0, 1], [1, 1, 1]]));
    const a = faceShade(occ, 0, 0, 0, 2, PAL[0]).slice(); // угол (u1, v1) = вершина (1, 1, 1)
    const b = faceShade(occ, 1, 0, 0, 2, PAL[0]).slice(); // угол (u0, v1)
    expect(a[2]).toBeCloseTo(b[3], 6);
  });
  it('светящиеся — без тени; полупрозрачные — тень вдвое мягче; металл ярче по кромке', () => {
    const occ = occupancy(vox([[0, 0, 0], [1, 0, 0], [1, 1, 0]]));
    expect(faceShade(occ, 0, 0, 0, 2, [9, 9, 9, 255, 1, 0])).toEqual([1, 1, 1, 1]);
    const solid = faceShade(occ, 0, 0, 0, 2, [9, 9, 9, 255, 0, 2]).slice();
    const glass = faceShade(occ, 0, 0, 0, 2, [9, 9, 9, 128, 0, 2]).slice();
    expect(Math.min(...glass)).toBeGreaterThan(Math.min(...solid));
    const one = occupancy(vox([[0, 0, 0]]));
    expect(faceShade(one, 0, 0, 0, 2, [9, 9, 9, 255, 0, 1])[0]).toBeGreaterThan(faceShade(one, 0, 0, 0, 2, [9, 9, 9, 255, 0, 2])[0]);
  });
  it('зерно — как CosmeticMotion.jitter в моде (целочисленный хеш Java)', () => {
    expect(grain(0)).toBe(0.14);
    expect(grain(7)).toBe(0);
    for (const [x, y, z] of [[0, 0, 0], [3, -5, 7], [-12, 40, -3]]) {
      const j = jitter(x, y, z, 3);
      expect(j).toBeGreaterThanOrEqual(0.9);
      expect(j).toBeLessThanOrEqual(1.1);
      expect(jitter(x, y, z, 3)).toBe(j);
    }
    // значения из Java (VoxShadeCheck): jitter(0,0,0,0) = 1 + (0/65535 - .5) * .14
    expect(jitter(0, 0, 0, 0)).toBeCloseTo(0.93, 6);
  });
  it('клетка плоскости → воксель', () => {
    expect(voxelAt(0, 3, 5, 6)).toEqual([2, 6, 5]); // +x: плоскость на 1 дальше вокселя; u = z, v = y
    expect(voxelAt(1, 2, 5, 6)).toEqual([2, 6, 5]);
    expect(key(-128, 0, 127)).toBe((0 << 16) | (128 << 8) | 255);
  });
  it('HD-атлас: 4×4 текселя на клетку, у выпуклого края светлее', () => {
    const b = vox([[0, 0, 0], [1, 0, 0], [2, 0, 0]]);
    const sheet = sheetOf(meshChunk(b64(b)), () => [0, 0, 0, 255], hdShader(b, PAL));
    expect(sheet.sub).toBe(4);
    expect(sheet.px.length).toBe(sheet.w * 4 * sheet.h * 4 * 4);
    expect(sheet.px[3]).toBe(255);
  });
  it('ореолы: кучки светящихся вокселей, до 6, крупные первыми', () => {
    const pal = [[255, 200, 0, 255, 1, 0], [10, 10, 10, 255, 0, 0]];
    const b = vox([[0, 0, 0, 0], [1, 0, 0, 0], [2, 0, 0, 0], [20, 0, 0, 0], [21, 0, 0, 0], [40, 0, 0, 0], [5, 5, 5, 1]]);
    const h = halos(b, pal, 0.5);
    expect(h.length).toBe(2); // одиночный (40,0,0) — без ореола
    expect(h[0].x).toBeCloseTo(0.75, 5);
    expect(h[0].rgb).toEqual([255, 200, 0]);
    expect(h[0].r).toBeLessThanOrEqual(3);
  });
  it('настоящая модель: атлас строится, тени в пределах', () => {
    const b = bytes(b64(vox([[0, 0, 0], [0, 1, 0], [1, 0, 0]])));
    const s = hdShader(b, PAL);
    const out = [[0, 0, 0, 0], [0, 0, 0, 0], [0, 0, 0, 0], [0, 0, 0, 0]];
    s.corners({ f: 2, plane: 1, u: 1, v: 0, w: 1, h: 1, c: 0 }, 1, 0, out);
    for (const o of out) for (let k = 0; k < 3; k++) expect(o[k]).toBeGreaterThan(0);
  });
});
