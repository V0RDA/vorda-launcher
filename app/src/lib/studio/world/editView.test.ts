import { describe, expect, it } from 'vitest';
import { raycast } from './editView';
import type { V3 } from './edits';

describe('правки в 3D: выбор блока лучом', () => {
  const size: V3 = [8, 8, 8];
  const solid = (cells: string[]) => (x: number, y: number, z: number) => cells.includes(`${x},${y},${z}`);

  it('сверху — первый блок и верхняя грань', () => {
    const h = raycast([3.5, 20, 3.5], [0, -1, 0], size, solid(['3,2,3', '3,1,3']));
    expect(h).toEqual({ cell: [3, 2, 3], normal: [0, 1, 0] });
  });

  it('сбоку — боковая грань (лестница встанет к стене)', () => {
    const h = raycast([-5, 4.5, 2.5], [1, 0, 0], size, solid(['4,4,2']));
    expect(h).toEqual({ cell: [4, 4, 2], normal: [-1, 0, 0] });
  });

  it('промах по блокам — земля под постройкой (y = −1), мимо постройки — ничего', () => {
    expect(raycast([2.5, 10, 2.5], [0, -1, 0], size, solid([]))).toEqual({ cell: [2, -1, 2], normal: [0, 1, 0] });
    expect(raycast([20, 10, 20], [0, -1, 0], size, solid([]))).toBeNull();
  });
});
