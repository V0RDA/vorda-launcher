import { describe, expect, it } from 'vitest';
import { bounds, faces, shade, type Vox } from './voxel';
import { GENRE_ART_IDS, sceneOf } from './genres';
import { PICK_THEMES } from '../logic/aiPick';
import { GENRES } from '../builder/fullPack';

describe('иллюстрации жанров кодом (владелец 27.11: вместо обложек чужих сборок)', () => {
  it('у куба три видимые грани; закрытые соседом не рисуются', () => {
    expect(faces([[0, 0, 0, '#808080']])).toHaveLength(3);
    // столбик из двух: верх нижнего закрыт — 5 граней, а не 6
    expect(faces([[0, 0, 0, '#808080'], [0, 0, 1, '#808080']])).toHaveLength(5);
    // плита 3×3: видны 9 верхов + по 3 грани с двух видимых сторон
    const slab: Vox[] = [];
    for (let x = 0; x < 3; x++) for (let y = 0; y < 3; y++) slab.push([x, y, 0, '#5fae3c']);
    expect(faces(slab)).toHaveLength(9 + 3 + 3);
    expect(shade('#808080', 0.5)).toBe('#404040');
    expect(shade('#f0f0f0', 2)).toBe('#ffffff');
  });

  it('все 12 сцен непустые и лёгкие; у каждого жанра подбора и конструктора есть своя', () => {
    for (const id of GENRE_ART_IDS) {
      const s = sceneOf(id);
      const n = faces(s.vox).length + faces(s.float ?? []).length;
      expect(n, id).toBeGreaterThan(20);
      expect(n, id).toBeLessThan(500); // десяток плиток на экране не тормозит слабый ПК
      const [, , w, h] = bounds(s.vox);
      expect(w > 0 && h > 0, id).toBe(true);
      expect(s.sky).toHaveLength(2);
    }
    for (const t of PICK_THEMES) expect(GENRE_ART_IDS, t.id).toContain(t.id);
    for (const g of GENRES) expect(GENRE_ART_IDS, g.id).toContain(g.id);
    expect(sceneOf('magic')).toBe(sceneOf('magic')); // считается один раз
  });
});
