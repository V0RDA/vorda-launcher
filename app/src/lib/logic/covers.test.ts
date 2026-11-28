import { describe, expect, it } from 'vitest';
import { coverCandidates, fullCover } from './covers';

describe('обложки: запасной путь (L17)', () => {
  it('превью сайта → полная обложка', () => {
    expect(fullCover('https://playvorda.ru/library/covers/thumb/avaloria-d758669097b3.webp')).toBe('https://playvorda.ru/library/covers/avaloria-d758669097b3.webp');
    expect(fullCover('/covers/thumb/immortal.webp')).toBe('/covers/immortal.webp');
    expect(fullCover('https://cdn.modrinth.com/data/x/images/a_350.webp')).toBeNull();
  });

  it('порядок: превью, полная, запасные; без повторов и пустых', () => {
    expect(coverCandidates('https://playvorda.ru/library/covers/thumb/a.webp', [null, 'https://cdn.modrinth.com/i.png', 'https://cdn.modrinth.com/i.png'], new Set())).toEqual([
      'https://playvorda.ru/library/covers/thumb/a.webp',
      'https://playvorda.ru/library/covers/a.webp',
      'https://cdn.modrinth.com/i.png',
    ]);
    expect(coverCandidates(null, [], new Set())).toEqual([]);
  });

  it('уже упавшие адреса пропускаются — сетка не дёргает 404 при каждой прокрутке', () => {
    const bad = new Set(['https://playvorda.ru/library/covers/thumb/a.webp']);
    expect(coverCandidates('https://playvorda.ru/library/covers/thumb/a.webp', [], bad)).toEqual(['https://playvorda.ru/library/covers/a.webp']);
  });
});
