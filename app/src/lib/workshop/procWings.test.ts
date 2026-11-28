// Крылья без своей модели (27.11: «Радужные» и «Пустоты» были плоским «бантиком» сбоку): перекрашенная модель мода.
import { describe, expect, it } from 'vitest';
import models from '../../../public/nexus/models.json';
import catalog from './catalog.json';
import { bytes, type VModel } from './vox';
import { procWings, recolorChunk, withProcWings } from './procWings';

const all = models as unknown as Record<string, VModel>;
const rows = (catalog as unknown as { rows: [string, string, string, string, string, string, string][] }).rows;

describe('крылья без модели мода', () => {
  it('у каждых крыльев каталога есть модель — своя или перекрашенная', () => {
    const items = rows.filter((r) => r[0] === 'wings').map((r) => ({ key: 'wings:' + r[1], slot: 'wings', m: r[5], p: r[6] }));
    const out = withProcWings(all, items);
    for (const it of items) expect(out[it.key], it.key).toBeTruthy();
    expect(all['wings:shop-rainbow-wings']).toBeUndefined(); // исходные модели не трогаются
  });
  it('форма та же, что у основы (крепление к спине, узлы взмаха), меняются только цвета', () => {
    const base = all['wings:angel'];
    const w = procWings(all, 'angel', 'void')!;
    expect(w.parts.map((p) => p.bone)).toEqual(base.parts.map((p) => p.bone));
    expect(w.parts[0].nodes).toBe(base.parts[0].nodes);
    const a = bytes(base.parts[0].chunks[0].vox), b = bytes(w.parts[0].chunks[0].vox);
    expect(b.length).toBe(a.length);
    for (let i = 0; i < a.length; i += 5) {
      expect([b[i], b[i + 1], b[i + 2], b[i + 4]]).toEqual([a[i], a[i + 1], a[i + 2], a[i + 4]]); // координаты и грани
      expect(b[i + 3]).toBeLessThan(w.parts[0].chunks[0].pal.length);
    }
  });
  it('пустота — тёмная со светящимся контуром, радуга — несколько оттенков', () => {
    const ch = all['wings:angel'].parts[0].chunks[0];
    const v = recolorChunk(ch, 'void');
    expect(v.pal.some((p) => p[4] === 1)).toBe(true); // светящийся край
    expect(v.pal.filter((p) => !p[4]).every((p) => p[0] + p[1] + p[2] < 200)).toBe(true); // тело тёмное
    const r = recolorChunk(ch, 'rainbow');
    const hues = new Set(r.pal.map((p) => Math.round(Math.atan2(Math.sqrt(3) * (p[1] - p[2]), 2 * p[0] - p[1] - p[2]) * 3)));
    expect(hues.size).toBeGreaterThanOrEqual(5);
  });
});
