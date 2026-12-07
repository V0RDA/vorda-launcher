import { describe, expect, it } from 'vitest';
import { boxVolume, flip, formatState, line, opFromView, paint, parseState, placeStates, rotState, toSource, toView, touchedChunks, turn, wallVariant, type EditGroup, type V3 } from './edits';

const has = (id: string) => ['minecraft:wall_torch', 'minecraft:soul_wall_torch', 'minecraft:oak_wall_sign'].includes(id);

describe('правки в 3D: поворот вида и исходника', () => {
  it('место туда и обратно при любом повороте', () => {
    const src: V3 = [7, 2, 3]; // исходник 10×4×6
    for (const q of [0, 1, 2, 3]) {
      const vs: V3 = q % 2 ? [6, 4, 10] : [10, 4, 6];
      const v = toView(src, q, vs);
      expect(v.every((c, i) => c >= 0 && c < vs[i])).toBe(true);
      expect(toSource(v, q, vs)).toEqual(src);
    }
    // как в ядре (formats::rot_xz): q=1 — (x, z) → (sz−1−z, x)
    expect(toView([7, 2, 3], 1, [6, 4, 10])).toEqual([2, 2, 7]);
  });

  it('состояние: facing по часовой, axis меняется при нечётном, свойства по сторонам — тоже', () => {
    expect(rotState('minecraft:oak_stairs[facing=north,half=bottom]', 1)).toBe('minecraft:oak_stairs[facing=east,half=bottom]');
    expect(rotState('minecraft:oak_stairs[facing=north,half=bottom]', -1)).toBe('minecraft:oak_stairs[facing=west,half=bottom]');
    expect(rotState('minecraft:oak_log[axis=x]', 3)).toBe('minecraft:oak_log[axis=z]');
    expect(rotState('minecraft:oak_sign[rotation=14]', 1)).toBe('minecraft:oak_sign[rotation=2]');
    expect(rotState('minecraft:oak_fence[east=true,north=false,south=false,west=true]', 1)).toBe('minecraft:oak_fence[east=false,north=true,south=true,west=false]');
    expect(rotState('minecraft:stone', 2)).toBe('minecraft:stone');
    const op = opFromView([2, 2, 7], [2, 2, 7], 'minecraft:ladder[facing=east,waterlogged=false]', 1, [6, 4, 10]);
    expect(op.from).toEqual([7, 2, 3]);
    expect(op.state).toBe('minecraft:ladder[facing=north,waterlogged=false]');
    expect(parseState(op.state)).toEqual({ name: 'minecraft:ladder', props: { facing: 'north', waterlogged: 'false' } });
  });
});

describe('правки в 3D: как ставится блок', () => {
  it('лестница — к стене, ступени — по взгляду, дверь — два блока, факел на стене', () => {
    expect(placeStates('minecraft:ladder', 'south', 'north', has)).toEqual([[[0, 0, 0], 'minecraft:ladder[facing=south,waterlogged=false]']]);
    expect(placeStates('minecraft:ladder', 'up', 'north', has)).toEqual([]); // лестница на пол не ставится
    expect(placeStates('minecraft:oak_stairs', 'up', 'east', has)[0][1]).toBe('minecraft:oak_stairs[facing=east,half=bottom,shape=straight,waterlogged=false]');
    expect(placeStates('minecraft:oak_stairs', 'down', 'east', has)[0][1]).toContain('half=top');
    const door = placeStates('minecraft:spruce_door', 'up', 'west', has);
    expect(door.map((d) => d[0])).toEqual([[0, 0, 0], [0, 1, 0]]);
    expect(door[1][1]).toContain('half=upper');
    expect(placeStates('minecraft:torch', 'east', 'west', has)).toEqual([[[0, 0, 0], 'minecraft:wall_torch[facing=east]']]);
    expect(placeStates('minecraft:torch', 'up', 'west', has)).toEqual([[[0, 0, 0], 'minecraft:torch']]);
    expect(wallVariant('minecraft:oak_sign', has)).toBe('minecraft:oak_wall_sign');
    expect(wallVariant('minecraft:redstone_torch', has)).toBeNull();
    expect(placeStates('minecraft:chest', 'up', 'north', has)[0][1]).toBe('minecraft:chest[facing=south,type=single,waterlogged=false]');
    expect(placeStates('minecraft:oak_log', 'east', 'north', has)[0][1]).toBe('minecraft:oak_log[axis=x]');
  });

  it('R — поворот, верх/низ', () => {
    expect(turn('minecraft:oak_stairs[facing=west,half=bottom]')).toBe('minecraft:oak_stairs[facing=north,half=bottom]');
    expect(turn('minecraft:oak_log[axis=y]')).toBe('minecraft:oak_log[axis=x]');
    expect(flip('minecraft:oak_slab[type=bottom,waterlogged=false]')).toBe('minecraft:oak_slab[type=top,waterlogged=false]');
    expect(formatState('minecraft:a', { z: '1', b: '2' })).toBe('minecraft:a[b=2,z=1]');
  });
});

describe('правки в 3D: кисти и слой', () => {
  it('линия без пропусков и повторов', () => {
    const l = line([0, 0, 0], [5, 0, 2]);
    expect(l.length).toBe(6);
    expect(l[0]).toEqual([0, 0, 0]);
    expect(l[5]).toEqual([5, 0, 2]);
    expect(line([1, 1, 1], [1, 1, 1])).toEqual([[1, 1, 1]]);
    expect(boxVolume([0, 0, 0], [3, 0, 2])).toBe(12);
  });

  it('слой: выключенная группа не рисуется, позже — поверх, куски — только задетые', () => {
    const g: EditGroup[] = [
      { label: 'пол', on: true, ops: [{ from: [0, 0, 0], to: [2, 0, 0], state: 'minecraft:oak_planks', items: [], loot: '' }] },
      { label: 'дыра', on: true, ops: [{ from: [1, 0, 0], to: [1, 0, 0], state: '', items: [], loot: '' }] },
      { label: 'выкл', on: false, ops: [{ from: [40, 0, 0], to: [40, 0, 0], state: 'minecraft:stone', items: [], loot: '' }] },
    ];
    const got = new Map<string, string>();
    paint(g, true, 0, [64, 8, 8], (p, s) => got.set(p.join(','), s));
    expect([...got]).toEqual([['0,0,0', 'minecraft:oak_planks'], ['1,0,0', ''], ['2,0,0', 'minecraft:oak_planks']]);
    const none = new Map();
    paint(g, false, 0, [64, 8, 8], (p, s) => none.set(p, s));
    expect(none.size).toBe(0);
    expect([...touchedChunks(g, 0, [64, 8, 8], 32)].sort()).toEqual(['0,0,0', '1,0,0']);
  });
});
