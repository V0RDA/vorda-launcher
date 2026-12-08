import { describe, expect, it } from 'vitest';
import { lighter, raycast } from './editView';
import type { BlockLook } from '$lib/museum/api';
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

describe('lighter: та же картинка меньшим числом граней', () => {
  const f = { tex: 0, uv: [0, 0, 16, 16] as [number, number, number, number], tint: false };
  const six = () => [f, f, f, f, f, f];
  const look = (parts: BlockLook['parts']): BlockLook => ({ kind: 'model', parts, tint: 0, color: 0, translucent: false });
  it('трава: основной куб без накладки', () => {
    const b = lighter(look([{ from: [0, 0, 0], to: [16, 16, 16], faces: six() }, { from: [0, 0, 0], to: [16, 16, 16], faces: [null, null, f, f, f, f] }]));
    expect(b.parts).toHaveLength(1);
  });
  it('пашня 15/16 — полный куб, ступени не трогаем', () => {
    expect(lighter(look([{ from: [0, 0, 0], to: [16, 15, 16], faces: six() }])).parts[0].to).toEqual([16, 16, 16]);
    const stairs = look([{ from: [0, 0, 0], to: [16, 8, 16], faces: six() }, { from: [8, 8, 0], to: [16, 16, 16], faces: six() }]);
    expect(lighter(stairs)).toBe(stairs);
  });
  it('посевы: у плоскости одна сторона', () => {
    const b = lighter(look([{ from: [4, 0, 0], to: [4, 16, 16], faces: [null, null, null, null, f, f] }]));
    expect(b.parts[0].faces.filter(Boolean)).toHaveLength(1);
  });
});
