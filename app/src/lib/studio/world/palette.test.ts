import { describe, expect, it } from 'vitest';
import { candidates, choose, formsOf, kindOf } from './palette';
import type { BlockLook } from '$lib/museum/api';

const face = { tex: 0, uv: [0, 0, 16, 16] as [number, number, number, number], tint: false };
const cube: BlockLook = { kind: 'model', parts: [{ from: [0, 0, 0], to: [16, 16, 16], faces: [face, face, face, face, face, face] }] } as unknown as BlockLook;
const half: BlockLook = { kind: 'model', parts: [{ from: [0, 0, 0], to: [16, 8, 16], faces: [face, face, face, face, face, face] }] } as unknown as BlockLook;

describe('палитра сборки', () => {
  it('вид блока: по имени, затем по модели', () => {
    expect(kindOf('create:andesite_casing', cube)).toBe('full');
    expect(kindOf('biomesoplenty:fir_log')).toBe('log');
    expect(kindOf('biomesoplenty:fir_slab')).toBe('slab');
    expect(kindOf('quark:iron_lantern')).toBe('lantern');
    expect(kindOf('mod:odd_thing', half)).toBeNull();
    expect(kindOf('mod:tin_ore', cube)).toBeNull();
    expect(kindOf('minecraft:command_block', cube)).toBeNull();
    expect(kindOf('Bad Id', cube)).toBeNull();
  });
  it('ступени и плиты — у своей основы', () => {
    const all = new Set(['mod:fir_planks', 'mod:fir_slab', 'mod:fir_stairs', 'mod:mud_bricks', 'mod:mud_brick_slab']);
    expect(formsOf('mod:fir_planks', all)).toEqual({ slab: 'mod:fir_slab', stairs: 'mod:fir_stairs' });
    expect(formsOf('mod:mud_bricks', all)).toEqual({ slab: 'mod:mud_brick_slab' });
    expect(formsOf('mod:other', all)).toBeUndefined();
  });
  it('кандидаты — только моды, без плит, руд и запрещённого', () => {
    expect(candidates(['minecraft:stone', 'mod:fir_planks', 'mod:fir_slab', 'mod:tin_ore', 'mod:fir_log'])).toEqual(['mod:fir_planks', 'mod:fir_log']);
  });
  it('выбор: сначала полные и брёвна, не больше лимита', () => {
    const ids = ['mod:b_glass', 'mod:a_planks', 'mod:fir_log', 'mod:weird'];
    const rows = choose(ids, [cube, cube, cube, half], new Set([...ids, 'mod:a_slab']), 3);
    expect(rows.map((r) => [r.id, r.kind])).toEqual([
      ['mod:a_planks', 'full'],
      ['mod:fir_log', 'log'],
      ['mod:b_glass', 'glass'],
    ]);
    expect(rows[0].forms).toEqual({ slab: 'mod:a_slab' });
  });
});
