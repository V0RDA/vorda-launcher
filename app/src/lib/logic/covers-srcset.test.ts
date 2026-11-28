import { describe, expect, it } from 'vitest';
import { coverSrcset } from './covers';

describe('обложки под размер экрана', () => {
  it('превью VORDA — два размера: превью и полная', () => {
    expect(coverSrcset('/covers/thumb/immortal.webp')).toBe('/covers/thumb/immortal.webp 384w, /covers/immortal.webp 1200w');
    expect(coverSrcset('https://playvorda.ru/library/covers/thumb/a-1.webp')).toBe('https://playvorda.ru/library/covers/thumb/a-1.webp 384w, https://playvorda.ru/library/covers/a-1.webp 1200w');
  });
  it('полная обложка и чужие адреса — без набора (превью у сайта бывает 404)', () => {
    expect(coverSrcset('/covers/immortal.webp')).toBeNull();
    expect(coverSrcset('https://media.forgecdn.net/avatars/thumbnails/1/2/256/256/x.png')).toBeNull();
    expect(coverSrcset('data:image/webp;base64,AAAA')).toBeNull();
    expect(coverSrcset(null)).toBeNull();
  });
});
