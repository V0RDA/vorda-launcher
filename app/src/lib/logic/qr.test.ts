import { describe, expect, it } from 'vitest';
import { encodeQr, formatBits, gfMul, qrPath, rsDivisor, rsRemainder, versionBits } from './qr';

describe('QR', () => {
  it('Reed–Solomon matches the reference "HELLO WORLD" 1-M example', () => {
    const data = [32, 91, 11, 120, 209, 114, 220, 77, 67, 64, 236, 17, 236, 17, 236, 17];
    expect(rsRemainder(data, rsDivisor(10))).toEqual([196, 35, 39, 119, 235, 215, 231, 226, 93, 23]);
  });

  it('GF(256) multiplication', () => {
    expect(gfMul(0, 77)).toBe(0);
    expect(gfMul(1, 77)).toBe(77);
    expect(gfMul(2, 0x80)).toBe(0x1d);
  });

  it('format and version strings from the standard tables', () => {
    expect(formatBits(0).toString(2).padStart(15, '0')).toBe('101010000010010'); // M, маска 0
    expect(formatBits(5).toString(2).padStart(15, '0')).toBe('100000011001110'); // M, маска 5
    expect(versionBits(7).toString(2).padStart(18, '0')).toBe('000111110010010100');
  });

  it('encodes the Microsoft link into a well-formed symbol', () => {
    const qr = encodeQr('https://www.microsoft.com/link?otc=ABCD2345');
    expect(qr.version).toBe(4);
    expect(qr.size).toBe(33);
    // Три искателя: тёмная рамка 7×7 со светлым кольцом и тёмным центром 3×3.
    for (const [x0, y0] of [
      [0, 0],
      [qr.size - 7, 0],
      [0, qr.size - 7],
    ]) {
      expect(qr.modules[y0][x0]).toBe(true);
      expect(qr.modules[y0 + 1][x0 + 1]).toBe(false);
      expect(qr.modules[y0 + 3][x0 + 3]).toBe(true);
      expect(qr.modules[y0 + 6][x0 + 6]).toBe(true);
    }
    // Тёмный модуль и линии синхронизации.
    expect(qr.modules[qr.size - 8][8]).toBe(true);
    for (let i = 8; i < qr.size - 8; i++) {
      expect(qr.modules[6][i]).toBe(i % 2 === 0);
      expect(qr.modules[i][6]).toBe(i % 2 === 0);
    }
    // Строка формата записана дважды одинаково.
    const a: boolean[] = [],
      b: boolean[] = [];
    for (let i = 0; i <= 5; i++) a.push(qr.modules[i][8]);
    for (let i = 0; i < 6; i++) b.push(qr.modules[8][qr.size - 1 - i]);
    expect(a).toEqual(b);
  });

  it('grows the version for longer text and refuses huge text', () => {
    expect(encodeQr('x').version).toBe(1);
    expect(encodeQr('x'.repeat(100)).version).toBeGreaterThan(4);
    expect(() => encodeQr('x'.repeat(400))).toThrow();
  });

  it('builds an SVG path with a quiet zone', () => {
    const path = qrPath(encodeQr('a'), 2);
    expect(path.startsWith('M2 2h1v1h-1z')).toBe(true);
  });
});
