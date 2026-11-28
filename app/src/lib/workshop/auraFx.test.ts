import { describe, expect, it } from 'vitest';
import catalog from './catalog.json';
import { CELLS, F_FLAT, LAG, LOOKS, STRIDE, capacity, emit, hash, layersOf } from './auraFx';

type Row = [string, string, string, string, string, string, string, { aura?: { e: string; s: string; c: string[]; n: number; ring?: boolean } }?];
const auras = (catalog as unknown as { rows: Row[] }).rows.filter((r) => r[0] === 'aura').map((r) => ({ id: r[1], ...r[7]!.aura! }));

describe('ауры VORDA 2.0', () => {
  it('у каждой ауры каталога — свой вид из нескольких слоёв', () => {
    expect(auras.length).toBeGreaterThanOrEqual(48);
    for (const a of auras) {
      expect(LOOKS[a.id], a.id).toBeDefined();
      expect(LOOKS[a.id].length, a.id).toBeGreaterThanOrEqual(2);
    }
  });
  it('клетки атласа существуют, цвета — числа RGB', () => {
    for (const [id, ls] of Object.entries(LOOKS))
      for (const L of ls) {
        expect(L.cell + (L.cv ?? 1) - 1, id).toBeLessThan(CELLS.length);
        for (const c of L.c) expect(c >= 0 && c <= 0xffffff, id).toBe(true);
      }
  });
  it('хэш совпадает с Java (core/AuraFx.hash)', () => {
    // эталон посчитан той же функцией в Java (AuraFxTest): превью и игра видят одинаковые частицы
    expect(hash(0, 0)).toBeCloseTo(HASH_GOLD[0], 7);
    expect(hash(1000, 1000001)).toBeCloseTo(HASH_GOLD[1], 7);
    expect(hash(-7, 123456)).toBeCloseTo(HASH_GOLD[2], 7);
    for (let i = 0; i < 2000; i++) {
      const h = hash(i, i * 7 + 3);
      expect(h).toBeGreaterThanOrEqual(0);
      expect(h).toBeLessThan(1);
    }
  });
  it('каждая аура даёт видимые частицы вокруг персонажа, все числа конечные', () => {
    for (const a of auras) {
      const ls = layersOf(a);
      const buf = new Float32Array(capacity(ls) * STRIDE);
      let seen = 0;
      for (const t of [0.4, 1.3, 2.9, 6.1, 17.7]) {
        const n = emit(ls, { t }, buf);
        for (let i = 0; i < n * STRIDE; i++) expect(Number.isFinite(buf[i]), a.id).toBe(true);
        for (let i = 0; i < n; i++) {
          const o = i * STRIDE;
          if (buf[o + 7] > 0.05 && Math.abs(buf[o]) < 40 && buf[o + 1] > -4 && buf[o + 1] < 50 && Math.abs(buf[o + 2]) < 40) seen++;
        }
      }
      expect(seen, a.id).toBeGreaterThan(5);
    }
  });
  it('детерминированно: один момент — одна картинка', () => {
    const ls = LOOKS.soulfire;
    const a = new Float32Array(capacity(ls) * STRIDE), b = new Float32Array(capacity(ls) * STRIDE);
    expect(emit(ls, { t: 3.21 }, a)).toBe(emit(ls, { t: 3.21 }, b));
    expect([...a]).toEqual([...b]);
  });
  it('качество ниже — частиц меньше (слабый FPS)', () => {
    const ls = LOOKS.soulfire;
    const buf = new Float32Array(capacity(ls) * STRIDE);
    const full = emit(ls, { t: 2 }, buf), low = emit(ls, { t: 2, q: 0.35 }, buf);
    expect(low).toBeLessThan(full * 0.5);
  });
  it('при беге — лёгкий шлейф: частицы чуть позади, но не дальше LAG', () => {
    const ls = LOOKS.flame;
    const buf = new Float32Array(capacity(ls) * STRIDE);
    const sumZ = (vz: number) => {
      const n = emit(ls, { t: 5, vz }, buf);
      let s = 0;
      for (let i = 0; i < n; i++) if (!(buf[i * STRIDE + 11] & F_FLAT)) s += buf[i * STRIDE + 2];
      return s;
    };
    const n = emit(ls, { t: 5 }, buf);
    expect(sumZ(60)).toBeLessThan(sumZ(0) - 5);
    expect(sumZ(0) - sumZ(60)).toBeLessThanOrEqual(LAG * n + 1e-3);
  });
  it('старое описание без своего вида тоже рисуется', () => {
    const ls = layersOf({ e: 'orbit', s: 'star', c: ['#ffcc00'], n: 10, ring: true });
    expect(ls.length).toBe(2);
    const buf = new Float32Array(capacity(ls) * STRIDE);
    expect(emit(ls, { t: 1 }, buf)).toBeGreaterThan(5);
  });
  it('лимит частиц: самая густая аура укладывается в 500 спрайтов за кадр', () => {
    for (const [id, ls] of Object.entries(LOOKS)) expect(capacity(ls), id).toBeLessThanOrEqual(500);
  });
});

const HASH_GOLD = [0.7986217737197876, 0.4860071539878845, 0.1657944917678833];
