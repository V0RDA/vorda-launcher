// @ts-nocheck — тест проверяет наличие файлов закрытых частей через node:fs; типов node в app нет (svelte-check), vitest их не требует.
// Модели мода в лаунчере: та же поза узлов, что в pose.cjs мода; склейка граней не теряет площадь.
import { existsSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import models from '../../../public/nexus/models.json';
import { apply, bytes, coarsen, lodFor, meshChunk, meshChunkLod, voxCount, worldOf, type VModel } from './vox';

const all = models as unknown as Record<string, VModel>;
// Сверка с закрытой частью платформы (сайт/мод) — в открытом репозитории её нет, проверка пропускается.
const POSE = new URL('../../../../mod/tools/art/pose.cjs', import.meta.url);
type Pose = { voxels: (part: unknown, t?: number) => { x: number; y: number; z: number }[] };

describe('упрощение манекена (лаги от тяжёлых вещей)', () => {
  const all = models as unknown as Record<string, VModel>;
  it('сплошной куб 4×4×4 → 2×2×2: видны только наружные грани, цвет — самый частый', () => {
    const rec: number[] = [];
    for (let x = 0; x < 4; x++) for (let y = 0; y < 4; y++) for (let z = 0; z < 4; z++) rec.push(x, y, z, x === 0 && y === 0 && z === 0 ? 7 : 3, 63);
    const c = coarsen(Uint8Array.from(rec), 2);
    expect(c.length / 5).toBe(8);
    for (let i = 0; i < c.length; i += 5) {
      expect(c[i + 3]).toBe(3);
      // у каждой ячейки 2×2×2 ровно три наружные грани
      expect([0, 1, 2, 3, 4, 5].filter((k) => c[i + 4] & (1 << k)).length).toBe(3);
    }
  });
  it('отрицательные координаты укрупняются вниз (floor), а не к нулю', () => {
    const c = coarsen(Uint8Array.from([255, 254 & 255, 0, 1, 63]), 2);
    expect([c[0], c[1], c[2]]).toEqual([255, 255, 0]); // −1, −1, 0
  });
  it('тяжёлый образ: граней в разы меньше, порог по сумме вокселей', () => {
    const wings = all['wings:dragon'];
    const full = wings.parts.flatMap((p) => p.chunks.flatMap((ch) => meshChunk(ch.vox))).length;
    const half = wings.parts.flatMap((p) => p.chunks.flatMap((ch) => meshChunkLod(ch.vox, 2))).length;
    expect(half).toBeLessThan(full / 2.5);
    expect(lodFor(voxCount(all['body:sweater-navy']))).toBe(1);
    expect(lodFor(voxCount(wings) + voxCount(all['body:knight-red']))).toBeGreaterThan(1);
  });
});

describe('воксельные модели Nexus', () => {
  it('есть модели партии 1.2.0: корона и полярная лестница из шести', () => {
    for (const k of ['hat:crown', 'hat:frost-crown', ...[1, 2, 3, 4, 5, 6].map((n) => `hat:polar-circlet-${n}`)]) expect(all[k]).toBeTruthy();
  });
  it.skipIf(!existsSync(POSE))('положения вокселей совпадают с расчётом мода (pose.cjs) — и у вещей с повёрнутыми узлами', async () => {
    const pose = (await import(/* @vite-ignore */ POSE.href)).default as Pose;
    for (const key of ['hat:crown', 'hat:polar-circlet-6', 'wings:angel']) {
      const part = all[key].parts[0];
      const ref = pose.voxels(part, 0);
      const mine: { x: number; y: number; z: number }[] = [];
      for (const ch of part.chunks) {
        const m = worldOf(part, ch.node, 0), b = bytes(ch.vox);
        for (let i = 0; i < b.length; i += 5) {
          const s8 = (v: number) => (v > 127 ? v - 256 : v);
          const p = apply(m, [(s8(b[i]) + 0.5) * ch.s, (s8(b[i + 1]) + 0.5) * ch.s, (s8(b[i + 2]) + 0.5) * ch.s]);
          mine.push({ x: p[0] * 2, y: p[1] * 2, z: p[2] * 2 });
        }
      }
      expect(mine.length).toBe(ref.length);
      for (let i = 0; i < ref.length; i += 37) {
        expect(mine[i].x).toBeCloseTo(ref[i].x, 4);
        expect(mine[i].y).toBeCloseTo(ref[i].y, 4);
        expect(mine[i].z).toBeCloseTo(ref[i].z, 4);
      }
    }
  });
  it('склейка граней: площадь та же, прямоугольников в разы меньше, чем граней', () => {
    const ch = all['hat:crown'].parts[0].chunks[0];
    const b = bytes(ch.vox);
    let faces = 0;
    for (let i = 0; i + 4 < b.length; i += 5) for (let f = 0; f < 6; f++) if (b[i + 4] & (1 << f)) faces++;
    const quads = meshChunk(ch.vox);
    expect(quads.reduce((s, q) => s + q.w * q.h, 0)).toBe(faces);
    expect(quads.length).toBeLessThan(faces / 2);
  });
});
