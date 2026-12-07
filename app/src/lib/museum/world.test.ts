// Мир Витрины: VMUW из общего образца (docs/features/museum-samples/world.vmuw, его же читают сайт и ядро),
// общая палитра плиток и геометрия «на месте» с LOD.
import { describe, expect, it } from 'vitest';
import { decodeVmuw, mergeTiles, unify, worldMesh, type WorldPreview } from './world';
import { colorLook } from './demo';
import { FLOATS } from './mesh';

// node:fs без типов Node в проекте: модуль берём динамически (тесты идут в Node), как в museum.test.ts.
const fs: { readFileSync(p: URL): Uint8Array } = await import(/* @vite-ignore */ ['node', 'fs'].join(':'));
const sample = new Uint8Array(fs.readFileSync(new URL('../../../../docs/features/museum-samples/world.vmuw', import.meta.url)));

describe('VMUW', () => {
  it('разбирает общий образец', async () => {
    const w = await decodeVmuw(sample);
    expect([w.ax, w.ay, w.az]).toEqual([128, 32, 128]);
    expect(w.spawn).toEqual([64, 3, 64]);
    expect(w.tiles.map((t) => t.lod)).toEqual([1, 2, 4]);
    expect(w.tiles[0].build.palette).toContain('minecraft:oak_stairs[facing=east,half=bottom]');
  });

  it('отказывает битому файлу', async () => {
    const b = sample.slice();
    b[40] ^= 0xff;
    await expect(decodeVmuw(b)).rejects.toThrow(/повреждено/);
    await expect(decodeVmuw(sample.slice(0, 30))).rejects.toThrow();
    const tail = new Uint8Array(sample.length + 1);
    tail.set(sample);
    await expect(decodeVmuw(tail)).rejects.toThrow();
  });

  it('сводит палитры плиток в одну и ставит геометрию на место', async () => {
    const w = await decodeVmuw(sample);
    const { palette, tiles } = unify(w);
    expect(palette[0]).toBe('minecraft:air');
    expect(new Set(palette).size).toBe(palette.length);
    for (const t of tiles) for (const v of t.build.indices) expect(v).toBeLessThan(palette.length);
    const mesh = worldMesh(w, colorLook(palette), []);
    expect(mesh.size).toEqual([128, 32, 128]);
    expect(mesh.solid.length % FLOATS).toBe(0);
    let max = [0, 0, 0];
    for (let v = 0; v < mesh.solid.length; v += FLOATS) max = max.map((m, i) => Math.max(m, mesh.solid[v + i]));
    // Плитка lod 4 в углу (96 + 8×4 = 128) доходит до края области; всё — внутри неё.
    expect(max[0]).toBe(128);
    expect(max[2]).toBe(128);
    expect(max[1]).toBeLessThanOrEqual(32);
  });

  it('плитки одного LOD сливаются: на стыке нет лишних граней', () => {
    const slab = (ox: number) => {
      const indices = new Uint16Array(8 * 2 * 8);
      for (let i = 0; i < 64; i++) indices[i] = 1;
      return { ox, oy: 0, oz: 0, lod: 1, build: { sx: 8, sy: 2, sz: 8, title: '', mc: '1.21.11', palette: ['minecraft:air', 'minecraft:stone'], indices, blocks: 64 } };
    };
    const w: WorldPreview = { ax: 16, ay: 2, az: 8, spawn: [0, 0, 0], tiles: [slab(0), slab(8)] };
    const merged = mergeTiles(w.tiles);
    expect(merged).toHaveLength(1);
    expect([merged[0].build.sx, merged[0].build.sy, merged[0].build.sz]).toEqual([16, 2, 8]);
    const look = colorLook(['minecraft:air', 'minecraft:stone']);
    const one = worldMesh(w, look, []);
    // Плита 16×1×8 одним мешем: шва посередине нет — граней меньше, чем у двух плит 8×1×8 по отдельности.
    const apart = worldMesh({ ...w, ax: 8, tiles: [w.tiles[0]] }, look, []).quads * 2;
    expect(one.quads).toBeLessThan(apart);
  });
  it('разные LOD не сливаются', async () => {
    const w = await decodeVmuw(sample);
    expect(mergeTiles(unify(w).tiles).map((t) => t.lod).sort()).toEqual([1, 2, 4]);
  });
});
