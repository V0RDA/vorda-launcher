// Профиль: проверка файла аватара по байтам, геометрия обрезки, уровень и мастерство.
import { describe, expect, it } from 'vitest';
import { checkFile, clampView, cropRect, dataUrlBytes, imageSize, minScale, sniffType, zoomAt, LIMITS } from './avatar';
import { agoText, hoursText, levelOf, mastery, xpOf } from './level';

const png = (w: number, h: number) => {
  const b = new Uint8Array(33);
  b.set([137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82]);
  new DataView(b.buffer).setUint32(16, w);
  new DataView(b.buffer).setUint32(20, h);
  return b;
};
const jpeg = (w: number, h: number) => new Uint8Array([0xff, 0xd8, 0xff, 0xe0, 0, 4, 0, 0, 0xff, 0xc0, 0, 11, 8, h >> 8, h & 255, w >> 8, w & 255, 3, 0, 0, 0]);
const gif = (w: number, h: number) => new Uint8Array([71, 73, 70, 56, 57, 97, w & 255, w >> 8, h & 255, h >> 8]);
const webpX = (w: number, h: number) => {
  const b = new Uint8Array(30);
  b.set([...'RIFF'].map((c) => c.charCodeAt(0)), 0);
  b.set([...'WEBPVP8X'].map((c) => c.charCodeAt(0)), 8);
  b[24] = (w - 1) & 255; b[25] = ((w - 1) >> 8) & 255; b[27] = (h - 1) & 255; b[28] = ((h - 1) >> 8) & 255;
  return b;
};
const text = (s: string) => new TextEncoder().encode(s);

describe('файл аватара', () => {
  it('тип — по сигнатуре, размер — из заголовка', () => {
    expect(sniffType(png(1, 1))).toBe('png');
    expect(imageSize(png(800, 600), 'png')).toEqual({ w: 800, h: 600 });
    expect(imageSize(jpeg(1024, 768), 'jpeg')).toEqual({ w: 1024, h: 768 });
    expect(imageSize(gif(300, 200), 'gif')).toEqual({ w: 300, h: 200 });
    expect(imageSize(webpX(500, 400), 'webp')).toEqual({ w: 500, h: 400 });
  });
  it('SVG, HTML, большие файлы и разрешения, крошечные картинки — отказ до декодирования', () => {
    expect(checkFile(100, text('<svg xmlns="http://www.w3.org/2000/svg">'))).toMatchObject({ ok: false, message: expect.stringMatching(/SVG/) });
    expect(checkFile(100, text('<html><script>'))).toMatchObject({ ok: false, message: expect.stringMatching(/не картинка/) });
    expect(checkFile(LIMITS.maxFile + 1, png(500, 500))).toMatchObject({ ok: false, message: expect.stringMatching(/10 МБ/) });
    expect(checkFile(1000, png(8000, 8000))).toMatchObject({ ok: false, message: expect.stringMatching(/4096/) });
    expect(checkFile(1000, png(64, 64))).toMatchObject({ ok: false, message: expect.stringMatching(/маленькая/) });
    expect(checkFile(1000, jpeg(1920, 1080))).toEqual({ ok: true, type: 'jpeg', w: 1920, h: 1080 });
  });
  it('обрезка: картинка всегда закрывает круг, зум к курсору, вырез в пикселях картинки', () => {
    const box = 280;
    expect(minScale(900, 600, box)).toBeCloseTo(280 / 600);
    const v = clampView({ scale: 0, x: 999, y: -999 }, 900, 600, box);
    expect(v.scale).toBeCloseTo(280 / 600);
    expect(v.y).toBeCloseTo(0); // по короткой стороне двигать некуда
    expect(v.x).toBeCloseTo((900 * v.scale - box) / 2);
    const r = cropRect({ scale: 280 / 600, x: 0, y: 0 }, 900, 600, box);
    expect(r).toEqual({ sx: 150, sy: 0, size: 600 });
    const z = zoomAt({ scale: 0.5, x: 0, y: 0 }, 2, 50, 0, 1000, 1000, box);
    expect(z.scale).toBe(1);
    expect(z.x).toBe(-50); // точка под курсором осталась на месте
    expect(clampView({ scale: 1e9, x: 0, y: 0 }, 1000, 1000, box).scale).toBeCloseTo((280 / 1000) * 6);
  });
  it('размер PNG в data URL — для лимита сайта до отправки', () => {
    expect(dataUrlBytes('data:image/png;base64,' + btoa('x'.repeat(300)))).toBe(300);
  });
});

describe('уровень и мастерство', () => {
  const ach = [{ id: 'a', title: '', text: '', done: true, progress: null }, { id: 'b', title: '', text: '', done: false, progress: 0.5 }];
  it('опыт: достижения, часы, награды мастерства, рекорд «Костра»', () => {
    expect(xpOf(ach, [], 0)).toBe(60);
    expect(xpOf([], [{ packId: 'x', packName: 'X', seconds: 16 * 3600, lastAt: null }], 10)).toBe(160 + 2 * 150 + 50);
  });
  it('уровень и звание', () => {
    expect(levelOf(0)).toMatchObject({ level: 1, rank: 'Новичок', into: 0 });
    expect(levelOf(1250)).toMatchObject({ level: 5, rank: 'Искатель', into: 50 });
    expect(levelOf(300 * 40).rank).toBe('Легенда');
  });
  it('мастерство по часам в сборке', () => {
    expect(mastery(3 * 3600).tier).toBeNull();
    expect(mastery(16 * 3600)).toMatchObject({ tier: { id: 'frame' }, next: { id: 'background' } });
    expect(mastery(60 * 3600).next).toBeNull();
  });
  it('тексты времени', () => {
    expect(hoursText(41 * 3600 + 1200)).toBe('41 ч 20 мин');
    expect(hoursText(1500)).toBe('25 мин');
    const now = Date.UTC(2026, 10, 19, 12);
    expect(agoText(now - 3 * 3600_000, now)).toBe('3 ч назад');
    expect(agoText(now - 86_400_000, now)).toBe('вчера');
    expect(agoText(null, now)).toBe('давно');
  });
});

describe('мелочи профиля', () => {
  it('«в VORDA с апреля 2026» — месяц в родительном падеже', async () => {
    const { sinceText } = await import('./level');
    expect(sinceText(Date.UTC(2026, 3, 12, 12))).toBe('апреля 2026');
    expect(sinceText(null)).toBe('');
  });
});
