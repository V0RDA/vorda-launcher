import { describe, expect, it } from 'vitest';
import type { WorldPreview } from '$lib/museum/world';
import { facing, footprint, insideFootprint, liftStructure, lookVector, moveStructure, norm, problems, rotateStructure, surfaceAt, topMap, yawFrom } from './map';
import { DEFAULT_CONFIG, type WorldConfig } from './types';
import { createMock } from './mock';
import { fullId, modOf, plainName, pushRecent, withRecent } from './items';

const cfg = (over: Partial<WorldConfig> = {}): WorldConfig => ({
  ...structuredClone(DEFAULT_CONFIG),
  source: { kind: 'file', reference: 'a.nbt', title: 'A', size: [10, 5, 4], blocks: 20 },
  place: [0, 64, 0],
  spawn: [2, 65, 1],
  ...over,
});

describe('взгляд как в Minecraft', () => {
  it('yaw: 0 — юг (+Z), 90 — запад (−X), 180 — север, −90 — восток', () => {
    expect(yawFrom(0, 1)).toBe(0);
    expect(yawFrom(-1, 0)).toBe(90);
    expect(Math.abs(yawFrom(0, -1))).toBe(180);
    expect(yawFrom(1, 0)).toBe(-90);
    const [dx, dz] = lookVector(90);
    expect(dx).toBeCloseTo(-1);
    expect(dz).toBeCloseTo(0);
    expect(facing(180)).toBe('север');
    expect(facing(-90)).toBe('восток');
    expect(norm(270)).toBe(-90);
    expect(norm(-180)).toBe(180);
  });
});

describe('постройка на карте', () => {
  it('поворот меняет ширину и длину', () => {
    expect(footprint([10, 5, 4], 0)).toEqual([10, 4]);
    expect(footprint([10, 5, 4], 90)).toEqual([4, 10]);
  });

  it('спавн внутри постройки едет вместе с ней, снаружи — остаётся', () => {
    const c = moveStructure(cfg(), 100, -50);
    expect(c.place).toEqual([100, 64, -50]);
    expect(c.spawn).toEqual([102, 65, -49]);
    const out = moveStructure(cfg({ spawn: [50, 65, 50] }), 100, -50);
    expect(out.spawn).toEqual([50, 65, 50]);
  });

  it('высота постройки: спавн на ней едет по Y вместе с ней (иначе окажется в земле)', () => {
    // «Мельница»: поле на y=65 при постройке на 64; автор опустил её на плоский мир (−62)
    const c = liftStructure(cfg(), -62);
    expect(c.place).toEqual([0, -62, 0]);
    expect(c.spawn).toEqual([2, -61, 1]);
    const out = liftStructure(cfg({ spawn: [50, 70, 50] }), 10);
    expect(out.spawn).toEqual([50, 70, 50]);
  });

  it('поворот на месте: центр стоит, спавн и взгляд поворачиваются по часовой', () => {
    const c = rotateStructure(cfg({ yaw: 180 }), 90);
    expect(c.rotation).toBe(90);
    // центр (5, 2) остаётся; 4×10 → начало (3, −3)
    expect(c.place).toEqual([3, 64, -3]);
    expect(insideFootprint(c, c.spawn[0], c.spawn[2])).toBe(true);
    expect(c.yaw).toBe(-90);
    // четыре поворота — обратно туда же
    let r = cfg({ yaw: 180 });
    for (const q of [90, 180, 270, 0] as const) r = rotateStructure(r, q);
    expect(r.place).toEqual([0, 64, 0]);
    expect(r.spawn).toEqual([2, 65, 1]);
    expect(r.yaw).toBe(180);
  });

  it('проверки до сохранения', () => {
    const opts = { supportsStructure: true, supportsSurface: true, mc: '1.21.1' };
    expect(problems(cfg(), opts)).toEqual([]);
    expect(problems(cfg({ source: { ...DEFAULT_CONFIG.source } }), opts)[0]).toMatch(/Выбери карту/);
    expect(problems(cfg(), { ...opts, supportsStructure: false, mc: '1.18.2' })[0]).toMatch(/1\.19/);
    expect(problems(cfg({ place: [0, 318, 0] }), opts).join()).toMatch(/потолка/);
    expect(problems(cfg({ kit: [{ id: 'stone{x}', count: 1 }] }), opts).join()).toMatch(/неверно/);
  });
});

describe('вид сверху из VMUW', () => {
  it('верхний непустой блок и высота с учётом начала области', () => {
    const palette = ['minecraft:air', 'minecraft:stone', 'minecraft:grass_block'];
    // 2×3×1: столбец x=0 — камень до y=1, x=1 — трава на y=2
    const indices = new Uint16Array([1, 0, 1, 0, 0, 2]);
    const w: WorldPreview = { ax: 2, ay: 3, az: 1, spawn: [0, 0, 0], tiles: [{ ox: 0, oy: 0, oz: 0, lod: 1, build: { sx: 2, sy: 3, sz: 1, title: '', mc: '1.21.1', palette, indices, blocks: 3 } }] };
    const m = topMap(w, [10, 60, -5]);
    expect(m.x0).toBe(10);
    expect(surfaceAt(m, 10, -5)).toBe(61);
    expect(surfaceAt(m, 11, -5)).toBe(62);
    expect(surfaceAt(m, 12, -5)).toBeNull();
    expect(m.color[0]).not.toBe(m.color[1]);
  });

  it('мок отдаёт превью, из которого строится карта', async () => {
    const api = createMock();
    const p = await api.preview('x', 'structure', null, 90);
    const m = topMap(p.world, p.origin);
    expect(m.w).toBe(p.world.ax);
    expect([...m.color].some((c) => c >= 0)).toBe(true);
    const s = await api.get();
    expect(s.config?.source.kind).toBe('ai');
    const play = await api.play('x', null);
    expect(play.status).toBe('update');
    expect((await api.play('x', 'keep')).status).toBe('ready');
  });

  it('книги в «Мире» нет, блоки модов без мода — предупреждение', async () => {
    const api = createMock();
    const s = await api.get();
    expect(s.config && 'book' in s.config).toBe(false);
    expect('book' in DEFAULT_CONFIG).toBe(false);
    const p = await api.pick('x', 'ai', '', 'mill.zip', null);
    expect(p.warnings.join()).toMatch(/tallcrops.*воздухом/);
    const r = await api.save('x', { ...s.config!, source: p.source });
    expect(r.warnings.join()).toMatch(/воздухом/);
  });
});

describe('стартовый набор и правила — по-русски', () => {
  it('id без мода — ванильный; имя без перевода — аккуратное английское', () => {
    expect(fullId('Bread')).toBe('minecraft:bread');
    expect(modOf('farmersdelight:flint_knife')).toBe('farmersdelight');
    expect(modOf('bread')).toBe('');
    expect(plainName('tallcrops:tall_wheat')).toBe('Tall wheat');
  });

  it('недавние: выбранный первым, без повторов, в поиске подходящие недавние — наверху', () => {
    let r: string[] = [];
    for (const id of ['bread', 'minecraft:torch', 'minecraft:bread']) r = pushRecent(r, id);
    expect(r).toEqual(['minecraft:bread', 'minecraft:torch']);
    expect(pushRecent(Array.from({ length: 12 }, (_, i) => `m:i${i}`), 'm:new')).toHaveLength(12);
    expect(withRecent(['a:x', 'minecraft:torch', 'b:y'], r)).toEqual(['minecraft:torch', 'a:x', 'b:y']);
  });

  it('мок отдаёт названия правил из игры и находит предметы по-русски и по-английски', async () => {
    const api = createMock();
    const s = await api.get();
    expect(s.ruleNames?.keepInventory).toBe('Сохранение инвентаря при смерти');
    expect((await api.items('x', 'нож')).rows.map((r) => r.id)).toContain('farmersdelight:flint_knife');
    expect((await api.items('x', 'Lantern')).rows[0].id).toBe('minecraft:lantern');
    expect(await api.names('x', ['minecraft:bread', 'tallcrops:tall_wheat'])).toEqual({ 'minecraft:bread': 'Хлеб' });
  });
});
