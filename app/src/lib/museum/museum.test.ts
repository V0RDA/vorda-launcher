// «Музей построек» в лаунчере: разбор VMUS на общих образцах, сборка демо, геометрия (отсечение, объединение, LOD).
import { describe, expect, it } from 'vitest';
import { decodeVmus, fingerprint, validState, cleanTitle, fromBase64 } from './vmus';
import { buildMesh, FLOATS, type Tile } from './mesh';
import { colorLook, cottage, lighthouse, pavilion, encodeVmus, toBase64, roughParts } from './demo';
import { daylight } from './renderer';
import type { Look } from './api';
import type { Build } from './vmus';

// node:fs без типов Node в проекте: модуль берём динамически (тесты идут в Node).
const fs: { readFileSync(p: URL, enc?: string): Uint8Array & string } = await import(/* @vite-ignore */ ['node', 'fs'].join(':'));
const DIR = new URL('../../../../docs/features/museum-samples/', import.meta.url);
const spec = JSON.parse(fs.readFileSync(new URL('samples.json', DIR), 'utf8')).samples as { file: string; ok: boolean; fingerprint?: string; blocks?: number; palette?: number; title?: string }[];
const file = (f: string) => new Uint8Array(fs.readFileSync(new URL(f, DIR)));

describe('VMUS: общие образцы', () => {
  it('хорошие разбираются так же, как у мода, ядра и сайта; вредные отвергаются', async () => {
    expect(spec.length).toBeGreaterThanOrEqual(20);
    for (const s of spec) {
      if (s.ok) {
        const b = await decodeVmus(file(s.file));
        expect(fingerprint(b), s.file).toBe(s.fingerprint);
        expect(b.blocks, s.file).toBe(s.blocks);
        expect(b.palette.length, s.file).toBe(s.palette);
        expect(b.title, s.file).toBe(s.title);
      } else {
        await expect(decodeVmus(file(s.file)), s.file).rejects.toThrow();
      }
    }
  });
  it('бомба обрывается на первом лишнем байте', async () => {
    await expect(decodeVmus(file('bomb.vmus'))).rejects.toThrow(/больше заявленного/);
  });
  it('грамматика, название, base64', () => {
    expect(validState('minecraft:oak_log[axis=y]')).toBe(true);
    expect(validState('minecraft:../x')).toBe(false);
    expect(validState('minecraft:x[b=1,a=1]')).toBe(false);
    expect(cleanTitle('  Дом \n у  реки ')).toBe('Дом у реки');
    expect(() => cleanTitle('a‮b')).toThrow();
    expect(() => fromBase64('<script>')).toThrow();
  });
  it('демо собирается и разбирается без потерь', async () => {
    for (const make of [cottage, lighthouse, pavilion]) {
      const b = make();
      const back = await decodeVmus(fromBase64(toBase64(await encodeVmus(b))));
      expect(fingerprint(back)).toBe(fingerprint(b));
      expect(back.blocks).toBe(b.blocks);
    }
  });
});

/** Постройка из строк-слоёв: '#' — камень, 'g' — стекло, '.' — воздух. */
function grid(sx: number, sy: number, sz: number, fill: (x: number, y: number, z: number) => string): Build {
  const palette = ['minecraft:air'];
  const indices = new Uint8Array(sx * sy * sz);
  for (let y = 0; y < sy; y++)
    for (let z = 0; z < sz; z++)
      for (let x = 0; x < sx; x++) {
        const s = fill(x, y, z);
        if (s === 'minecraft:air') continue;
        let i = palette.indexOf(s);
        if (i < 0) i = palette.push(s) - 1;
        indices[(y * sz + z) * sx + x] = i;
      }
  return { sx, sy, sz, title: '', mc: '1.21.11', palette, indices, blocks: indices.filter(Boolean).length };
}
const tiles: Tile[] = [{ x: 0, y: 0, w: 0.5, h: 0.5, opaque: true }, { x: 0.5, y: 0, w: 0.5, h: 0.5, opaque: false }];
/** Вид как у ядра: камень — полный куб с непрозрачной текстурой 0, стекло — с текстурой 1 (есть прозрачные пиксели). */
function textured(palette: string[]): Look {
  const cube = (tex: number) => [{ from: [0, 0, 0] as [number, number, number], to: [16, 16, 16] as [number, number, number], faces: Array.from({ length: 6 }, () => ({ tex, uv: [0, 0, 16, 16] as [number, number, number, number], tint: false })) }];
  return {
    textures: ['a', 'b'],
    source: '1.21.11',
    missing: 0,
    blocks: palette.map((s) =>
      s === 'minecraft:air'
        ? { kind: 'air', parts: [], tint: 0, color: 0, translucent: false }
        : s.includes('glass')
          ? { kind: 'model', parts: cube(1), tint: 0, color: 0xc0e0f0, translucent: true }
          : s.includes('torch')
            ? { kind: 'model', parts: [{ from: [7, 0, 7], to: [9, 10, 9], faces: cube(0)[0].faces }], tint: 0, color: 0xffc860, translucent: false }
            : { kind: 'model', parts: cube(0), tint: 0, color: 0x888888, translucent: false },
    ),
  };
}
const quads = (a: Float32Array) => a.length / FLOATS / 6;

describe('геометрия', () => {
  it('сплошной куб 8×8×8 — 6 граней: невидимое отсечено, одинаковые грани объединены', () => {
    const b = grid(8, 8, 8, () => 'minecraft:stone');
    const m = buildMesh(b, textured(b.palette), tiles);
    expect(quads(m.solid)).toBe(6);
    expect(m.glass.length).toBe(0);
    expect(m.saved).toBeGreaterThan(8 * 8 * 8 * 6 - 6 - 1);
    // Текстура повторяется по блокам: «локальные» UV грани 8×8 доходят до 8.
    let maxU = 0;
    for (let i = 0; i < m.solid.length; i += FLOATS) maxU = Math.max(maxU, m.solid[i + 3]);
    expect(maxU).toBe(8);
  });
  it('нормали граней смотрят наружу (обход против часовой)', () => {
    const b = grid(1, 1, 1, () => 'minecraft:stone');
    const m = buildMesh(b, textured(b.palette), tiles);
    for (let q = 0; q < quads(m.solid); q++) {
      const v = (k: number) => [0, 1, 2].map((j) => m.solid[(q * 6 + k) * FLOATS + j]);
      const [a, b1, c] = [v(0), v(1), v(2)];
      const e1 = b1.map((x, i) => x - a[i]),
        e2 = c.map((x, i) => x - a[i]);
      const n = [e1[1] * e2[2] - e1[2] * e2[1], e1[2] * e2[0] - e1[0] * e2[2], e1[0] * e2[1] - e1[1] * e2[0]];
      const want = [0, 1, 2].map((j) => m.solid[q * 6 * FLOATS + 12 + j]);
      expect(Math.sign(n[0] * want[0] + n[1] * want[1] + n[2] * want[2])).toBe(1);
    }
  });
  it('стекло не прячет соседей и уходит во второй проход; стекло к стеклу — без внутренних граней', () => {
    const b = grid(3, 1, 1, (x) => (x === 1 ? 'minecraft:glass' : 'minecraft:stone'));
    const m = buildMesh(b, textured(b.palette), tiles);
    // Камни: верх/низ/север/юг не сливаются через стекло (2×4), торцы наружу (2) и грани к стеклу видны (2).
    expect(quads(m.solid)).toBe(12);
    expect(quads(m.glass)).toBe(4);
    const g = grid(4, 1, 1, () => 'minecraft:glass');
    expect(quads(buildMesh(g, textured(g.palette), tiles).glass)).toBe(6);
  });
  it('мелкие детали (факел) рисуются по модели и не закрывают соседей', () => {
    const b = grid(2, 1, 1, (x) => (x ? 'minecraft:torch' : 'minecraft:stone'));
    const m = buildMesh(b, textured(b.palette), tiles);
    expect(quads(m.solid)).toBe(6 + 6);
  });
  it('LOD: большая постройка в половинном разрешении — граней меньше', () => {
    const b = lighthouse();
    const look = colorLook(b.palette);
    const near = buildMesh(b, look, []),
      far = buildMesh(b, look, [], { lod: true });
    expect(quads(far.solid)).toBeLessThan(quads(near.solid));
    expect(quads(far.solid)).toBeGreaterThan(0);
  });
  it('без файлов игры: нейтральные цвета и примерные формы (плиты, факелы, двери)', () => {
    const b = cottage();
    const look = colorLook(b.palette);
    expect(look.textures).toEqual([]);
    expect(look.blocks.every((x) => x.kind === 'air' || x.kind === 'color')).toBe(true);
    expect(roughParts('minecraft:oak_slab[type=bottom,waterlogged=false]')[0].to[1]).toBe(8);
    expect(roughParts('minecraft:torch')[0].to[0]).toBe(9);
    const m = buildMesh(b, look, []);
    expect(quads(m.solid)).toBeGreaterThan(50);
    expect(quads(m.glass)).toBeGreaterThan(0); // вода и стекло
    for (let i = 0; i < m.solid.length; i += FLOATS) expect(m.solid[i + 15]).not.toBe(1); // без текстур — только цвет
  });
});

describe('время суток', () => {
  it('днём светлее, ночью факелы светятся сильнее', () => {
    const day = daylight(13),
      night = daylight(23.5);
    expect(day.amb[0] + day.sunCol[0]).toBeGreaterThan(night.amb[0] + night.sunCol[0]);
    expect(night.glow).toBeGreaterThan(day.glow);
    expect(night.night).toBe(true);
    expect(daylight(17.7).sky[0]).toBe('#f2a265');
  });
});
