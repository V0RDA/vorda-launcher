import { describe, expect, it } from 'vitest';
import { isCoverValue, withLocalCovers } from './localCovers';

describe('свои обложки сборок', () => {
  it('принимаем только готовые кадры VORDA и картинки data:image', () => {
    expect(isCoverValue('/backgrounds/baked/neon.webp?v=1')).toBe(true);
    expect(isCoverValue('data:image/webp;base64,UklGRg==')).toBe(true);
    expect(isCoverValue('https://evil.example/x.png')).toBe(false);
    expect(isCoverValue('data:text/html;base64,PHNjcmlwdD4=')).toBe(false);
    expect(isCoverValue('javascript:alert(1)')).toBe(false);
    expect(isCoverValue(null)).toBe(false);
  });
  it('без хранилища список сборок не меняется', () => {
    const list = [{ slug: 'a', cover: null }, { slug: 'b', cover: 'x.png' }];
    expect(withLocalCovers(list)).toEqual(list);
  });
});
