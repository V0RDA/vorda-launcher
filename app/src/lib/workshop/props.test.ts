// @ts-nocheck — тест читает данные предметов и эффектов с диска (node:fs), как catalog.test.ts
import { describe, expect, it } from 'vitest';
import { readFileSync } from 'node:fs';
import { propFor, propScale, summonAt, summonInto, type PropsFile } from './props';
import { wearLayers, type WearFx } from './wearFx';
import { CELLS, STRIDE, capacity, emit } from './auraFx';

const file = JSON.parse(readFileSync(new URL('../../../public/nexus/props.json', import.meta.url), 'utf8')) as PropsFile;
const wear = JSON.parse(readFileSync(new URL('../../../public/nexus/cosmetic-fx.json', import.meta.url), 'utf8')) as Record<string, WearFx>;

describe('предметы в танцах', () => {
  it('у каждого движения есть модель; кубоиды целые, цвета и группы в пределах', () => {
    expect(Object.keys(file.moves).length).toBeGreaterThanOrEqual(30);
    for (const [move, m] of Object.entries(file.moves)) {
      const model = file.props[m.p];
      expect(model, move).toBeDefined();
      for (const q of model.c) {
        expect(q.length, move).toBe(14);
        expect(q[3] >= q[0] && q[4] >= q[1] && q[5] >= q[2], move).toBe(true);
        expect(q[6]).toBeLessThan(file.pal.length);
        expect(q[13]).toBeLessThanOrEqual(model.g?.length ?? 0);
      }
    }
  });
  it('микрофон, катана, мечи, щит — со следом или эффектами и призывом', () => {
    for (const id of ['katana', 'sword', 'greatsword', 'shield', 'mic', 'spear']) {
      const fx = file.props[id].fx;
      expect(fx?.summon, id).toBeDefined();
      expect(!!fx?.trail || !!fx?.emit?.length, id).toBe(true);
      for (const e of fx?.emit ?? []) expect(e.cell >= 0 && e.cell < CELLS.length, id).toBe(true);
    }
    expect(propFor(file, 'mic-drop')?.show).toEqual([0.08, 1.78]);
    expect(propFor(file, 'samurai-draw')?.model.at).toBe('R');
    expect(propFor(file, 'нет-такого')).toBeNull();
  });
  it('призыв: вырастает с перелётом и докручивается до нуля', () => {
    const [s0, r0] = summonAt(1, 0);
    expect(s0).toBeCloseTo(0, 6);
    expect(r0).toBe(360);
    const [s1] = summonAt(1, 0.4);
    expect(s1).toBeGreaterThan(1);
    expect(summonAt(2, 5)).toEqual([1, 0]);
  });
  it('окно показа: плавно появляется и исчезает', () => {
    expect(propScale(null, 3)).toBe(1);
    expect(propScale([0.1, 1.8], 0)).toBe(0);
    expect(propScale([0.1, 1.8], 1)).toBe(1);
    expect(propScale([0.1, 1.8], 2)).toBe(0);
  });
});

describe('эффекты надетых вещей', () => {
  it('каждый тип эффекта даёт видимые частицы', () => {
    const types = new Map<string, WearFx>();
    for (const f of Object.values(wear)) if (!types.has(f.type)) types.set(f.type, f);
    expect(types.size).toBeGreaterThan(5);
    for (const [type, f] of types) {
      const ls = wearLayers([{ ...f, every: 1.5 }]);
      const buf = new Float32Array(capacity(ls) * STRIDE);
      let seen = 0;
      for (let t = 0.05; t < 3; t += 0.1) seen += emit(ls, { t }, buf);
      expect(seen, type).toBeGreaterThan(0);
    }
  });
});

describe('призыв без аллокаций (WebGL2-манекен, cosmetics-hd)', () => {
  it('summonInto пишет в тот же массив те же числа, что summonAt', () => {
    const out: [number, number] = [0, 0];
    for (const [turns, age] of [[1, 0], [1, 0.2], [2, 0.4], [3, 0.55], [2, 5]])
      expect(summonInto(turns, age, out)).toBe(out), expect(out).toEqual(summonAt(turns, age));
  });
});
