import { describe, expect, it } from 'vitest';
import { headFaces, renderFaces, renderHead, voxelFaces, type Tex } from './render';
import type { Catalog, Piece } from '../../skins/skinplus';

/** Скин, где каждая область головы своего цвета; второй слой прозрачный, кроме полосы на лбу */
function skin(hatBand = false): Tex {
  const data = new Uint8ClampedArray(64 * 64 * 4);
  const fill = (x: number, y: number, w: number, h: number, c: [number, number, number, number]) => {
    for (let yy = y; yy < y + h; yy++) for (let xx = x; xx < x + w; xx++) data.set(c, (yy * 64 + xx) * 4);
  };
  fill(8, 8, 8, 8, [200, 0, 0, 255]); // перёд — красный
  fill(0, 8, 8, 8, [0, 200, 0, 255]); // правый бок — зелёный
  fill(16, 8, 8, 8, [0, 0, 200, 255]); // левый бок — синий
  fill(8, 0, 8, 8, [200, 200, 0, 255]); // верх — жёлтый
  fill(24, 8, 8, 8, [100, 100, 100, 255]); // зад
  if (hatBand) fill(40, 8, 8, 2, [255, 255, 255, 255]); // второй слой: белая полоса сверху перёда
  return { w: 64, h: 64, data };
}
const px = (o: { w: number; data: Uint8ClampedArray }, x: number, y: number) => [...o.data.slice((y * o.w + x) * 4, (y * o.w + x) * 4 + 4)];
const colorsIn = (o: { w: number; h: number; data: Uint8ClampedArray }) => {
  const set = new Set<string>();
  for (let i = 0; i < o.w * o.h; i++) if (o.data[i * 4 + 3]) set.add(`${o.data[i * 4]},${o.data[i * 4 + 1]},${o.data[i * 4 + 2]}`);
  return set;
};

describe('голова скина: растеризатор', () => {
  it('видны перёд, правый бок и верх; зада и левого бока нет', () => {
    const o = renderFaces(headFaces(skin(), false), 96);
    const c = colorsIn(o);
    expect(c.has('200,0,0')).toBe(true); // перёд, свет 1
    expect(c.has(`0,${Math.round(200 * 0.86)},0`) || [...c].some((s) => s.startsWith('0,17'))).toBe(true); // правый бок
    expect([...c].some((s) => s.startsWith('216,216,0'))).toBe(true); // верх (свет 1.08)
    expect([...c].some((s) => s.endsWith(',172') || s.startsWith('0,0,'))).toBe(false); // левый бок не виден
    expect([...c].some((s) => s.startsWith('100,') || s.startsWith('74,'))).toBe(false); // зад не виден
  });
  it('второй слой: прозрачные тексели пропускаются, полоса рисуется поверх лица', () => {
    const plain = colorsIn(renderFaces(headFaces(skin(false), true), 96));
    expect(plain.has('255,255,255')).toBe(false);
    const band = colorsIn(renderFaces(headFaces(skin(true), true), 96));
    expect(band.has('255,255,255')).toBe(true);
    expect(band.has('200,0,0')).toBe(true);
  });
  it('по краям — поле: ничего не обрезано', () => {
    const o = renderHead(skin(), 80);
    for (let i = 0; i < 80; i++) {
      expect(px(o, i, 0)[3]).toBe(0);
      expect(px(o, 0, i)[3]).toBe(0);
      expect(px(o, i, 79)[3]).toBe(0);
      expect(px(o, 79, i)[3]).toBe(0);
    }
    expect(o.scale).toBeCloseTo(1, 5);
  });
  it('объёмная причёска Skin+ выше головы — голова уменьшается и вписывается целиком', () => {
    // столбик вокселей 2×12×2 над макушкой (y от −20 до −8), base64 из 5-байтовых записей
    const recs: number[] = [];
    for (let y = -20; y < -8; y++) for (let x = -1; x < 1; x++) for (let z = -1; z < 1; z++) recs.push(x & 255, y & 255, z & 255, 0, 63);
    const vox = btoa(String.fromCharCode(...recs));
    const piece: Piece = { bone: 'head', piece: 'spike', chunk: { s: 1, pal: [[40, 160, 220, 255]], vox } };
    const cat = { hair: { spike: { name: 'x', rarity: 'rare', price: 0, about: '', voxels: recs.length / 5, pieces: [piece] } }, acc: {}, faces: {}, bodies: {}, looks: {} } as unknown as Catalog;
    const o = renderHead(skin(), 96, { cat, sel: { v: 1, body: 'base', hair: 'spike', face: null, expr: 'neutral', acc: [], colors: {} }, colors: {}, face: null });
    expect(o.scale).toBeLessThan(0.85);
    expect([...colorsIn(o)].some((s) => s.startsWith('43,172,') || s.startsWith('40,160,'))).toBe(true);
    for (let i = 0; i < 96; i++) expect(px(o, i, 0)[3]).toBe(0);
    expect(voxelFaces([piece], {}).length).toBeGreaterThan(0);
  });
  it('64×32 (старый формат) не падает', () => {
    const s = skin();
    const old: Tex = { w: 64, h: 32, data: s.data.slice(0, 64 * 32 * 4) };
    expect(renderHead(old, 48).data.some((x) => x > 0)).toBe(true);
  });
});
