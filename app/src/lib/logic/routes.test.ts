import { describe, expect, it } from 'vitest';
import { direction, History, topOf } from './routes';

describe('маршруты', () => {
  it('вкладка подсвечивается и на вложенной странице', () => {
    expect(topOf({ name: 'pack', id: 'x' })).toBe('packs');
    expect(topOf({ name: 'instance', slug: 'x' })).toBe('library');
    expect(topOf({ name: 'settings' })).toBeNull();
  });
  it('направление перехода', () => {
    expect(direction({ name: 'packs' }, { name: 'pack', id: 'a' })).toBe(1);
    expect(direction({ name: 'pack', id: 'a' }, { name: 'packs' })).toBe(-1);
    expect(direction({ name: 'friends' }, { name: 'home' })).toBe(-1);
  });
  it('Esc — назад по стеку, вкладка сбрасывает стек', () => {
    const h = new History();
    h.go({ name: 'packs' });
    h.go({ name: 'pack', id: 'a' });
    expect(h.back()).toEqual({ name: 'packs' });
    expect(h.back()).toEqual({ name: 'home' });
    expect(h.back()).toBeNull();
    h.go({ name: 'library' });
    h.go({ name: 'instance', slug: 's' });
    h.go({ name: 'worlds' });
    expect(h.stack.length).toBe(2);
  });
});
