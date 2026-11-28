import { describe, expect, it } from 'vitest';
import { gameOutcome } from './gameOutcome';

// L19: обрыв скачивания и отказ до запуска — не вылет игры (сборка не помечается «Может не запуститься»)
describe('gameOutcome', () => {
  it('вылет игры — только crashed без reason', () => {
    expect(gameOutcome({ state: 'crashed', slug: 'a', summary: 'Mixin' })).toBe('crash');
  });
  it('обрыв скачивания, моды, Java — свои исходы', () => {
    expect(gameOutcome({ state: 'crashed', slug: 'a', summary: 'ECONNRESET', reason: 'download' })).toBe('download');
    expect(gameOutcome({ state: 'crashed', slug: 'a', summary: 'x', reason: 'mods' })).toBe('mods');
    expect(gameOutcome({ state: 'crashed', slug: 'a', summary: 'x', reason: 'java' })).toBe('java');
  });
  it('OpenGL, аккаунт и прочее до запуска — «не запустилась», не вылет', () => {
    expect(gameOutcome({ state: 'crashed', slug: 'a', summary: 'x', reason: 'opengl' })).toBe('failed');
    expect(gameOutcome({ state: 'crashed', slug: 'a', summary: 'Войди в аккаунт VORDA', reason: 'other' })).toBe('failed');
  });
  it('не конец запуска — нет исхода', () => {
    expect(gameOutcome({ state: 'idle' })).toBeNull();
    expect(gameOutcome({ state: 'running', slug: 'a', startedAt: 1 })).toBeNull();
  });
});
