import { describe, expect, it } from 'vitest';
import { greeting } from './welcome';

describe('приветствие', () => {
  it('первый вход — своё приветствие', () => {
    expect(greeting({ nick: 'Steve', first: true, hour: 12, last: null }).title).toBe('Добро пожаловать в VORDA, Steve!');
  });
  it('возвращение — ник и последняя сборка', () => {
    const g = greeting({ nick: 'Steve', first: false, hour: 20, last: { name: 'Immortal', lastPlayed: Date.now() - 3600_000 } });
    expect(g.title).toBe('С возвращением, Steve');
    expect(g.text).toContain('Добрый вечер');
    expect(g.text).toContain('«Immortal»');
  });
  it('без сыгранных сборок — без «продолжим»', () => {
    expect(greeting({ nick: 'Steve', first: false, hour: 8, last: { name: 'X', lastPlayed: null } }).text).toBe('Доброе утро! Всё готово к игре.');
  });
});
