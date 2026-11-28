// «Зал» Музея: обрезка кадра, размер на выходе, сроки конкурса, подписи проверки.
import { describe, expect, it } from 'vitest';
import { cropFrame, fitSize, left, reviewText } from './hall';

describe('Музей: кадры и конкурсы', () => {
  it('рамка обрезки: наибольшая по центру в нужной пропорции', () => {
    expect(cropFrame(1920, 1080, null)).toEqual({ x: 0, y: 0, w: 1920, h: 1080 });
    expect(cropFrame(1920, 1080, 16 / 9)).toEqual({ x: 0, y: 0, w: 1920, h: 1080 });
    expect(cropFrame(1920, 1080, 1)).toEqual({ x: 420, y: 0, w: 1080, h: 1080 });
    const v = cropFrame(1920, 1080, 9 / 16);
    expect(v.h).toBe(1080);
    expect(v.w).toBe(608);
    expect(cropFrame(1000, 2000, 16 / 9)).toEqual({ x: 0, y: 719, w: 1000, h: 563 });
  });

  it('размер на выходе: не больше стороны, без увеличения', () => {
    expect(fitSize(3840, 2160, 1920)).toEqual({ w: 1920, h: 1080 });
    expect(fitSize(800, 600, 1920)).toEqual({ w: 800, h: 600 });
    expect(fitSize(1080, 1920, 480)).toEqual({ w: 270, h: 480 });
  });

  it('сколько осталось — по-русски', () => {
    const now = Date.parse('2026-12-01T12:00:00Z');
    expect(left('2026-12-03T17:00:00Z', now)).toBe('2 дня 5 ч');
    expect(left('2026-12-06T13:00:00Z', now)).toBe('5 дней 1 ч');
    expect(left('2026-12-01T15:10:00Z', now)).toBe('3 ч 10 мин');
    expect(left('2026-12-01T12:00:30Z', now)).toBe('1 мин');
    expect(left('2026-11-30T12:00:00Z', now)).toBe('закончилось');
  });

  it('подсказка автору о проверке', () => {
    expect(reviewText({ visibility: 'friends', review: null, status: 'ok' })).toBeNull();
    expect(reviewText({ visibility: 'all', review: 'pending', status: 'ok' })).toMatch(/на проверке/i);
    expect(reviewText({ visibility: 'all', review: 'rejected', status: 'ok' })).toMatch(/не прошло/i);
    expect(reviewText({ visibility: 'all', review: 'approved', status: 'ok' })).toBeNull();
    expect(reviewText({ visibility: 'all', review: 'approved', status: 'hidden' })).toMatch(/жалов/);
  });
});
