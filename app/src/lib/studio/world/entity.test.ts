import { describe, expect, it } from 'vitest';
import { entityParts } from './entity';

const lock = (state: string) => {
  const p = entityParts(state, 7)!;
  return p[p.length - 1];
};

describe('сундук и шалкер по текстуре сущности', () => {
  it('замок смотрит туда же, куда сундук', () => {
    expect(lock('minecraft:chest[facing=north,type=single,waterlogged=false]')).toMatchObject({ from: [7, 7, 0], to: [9, 11, 1] });
    expect(lock('minecraft:chest[facing=south,type=single]')).toMatchObject({ from: [7, 7, 15], to: [9, 11, 16] });
    expect(lock('minecraft:chest[facing=east,type=single]')).toMatchObject({ from: [15, 7, 7], to: [16, 11, 9] });
    expect(lock('minecraft:chest[facing=west,type=single]')).toMatchObject({ from: [0, 7, 7], to: [1, 11, 9] });
  });
  it('корпус ниже крышки, всё с текстурой сущности', () => {
    const [body, lid] = entityParts('minecraft:ender_chest[facing=north]', 3)!;
    expect(body).toMatchObject({ from: [1, 0, 1], to: [15, 9, 15] });
    expect(lid).toMatchObject({ from: [1, 9, 1], to: [15, 14, 15] });
    expect(lid.faces.every((f) => f?.tex === 3)).toBe(true);
    // лицо крышки — 4-я сторона развёртки 14×5×14: пиксели 42..56 × 14..19 текстуры 64×64
    expect(lid.faces[2]?.uv).toEqual([10.5, 3.5, 14, 4.75]);
  });
  it('половинки двойного сундука тянутся друг к другу, замок на стыке', () => {
    const left = entityParts('minecraft:chest[facing=north,type=left]', 1)!;
    const right = entityParts('minecraft:chest[facing=north,type=right]', 2)!;
    expect(left[0]).toMatchObject({ from: [1, 0, 1], to: [16, 9, 15] });
    expect(right[0]).toMatchObject({ from: [0, 0, 1], to: [15, 9, 15] });
    expect(left[2].from[0]).toBe(15);
    expect(right[2].to[0]).toBe(1);
    // повёрнуто: лицом на юг левая половинка тянется на запад
    expect(entityParts('minecraft:chest[facing=south,type=left]', 1)![0]).toMatchObject({ from: [0, 0, 1], to: [15, 9, 15] });
  });
  it('шалкер: крышка сверху, открытием по facing', () => {
    const up = entityParts('minecraft:red_shulker_box[facing=up]', 4)!;
    expect(up.map((p) => [p.from[1], p.to[1]])).toEqual([
      [0, 4],
      [4, 16],
    ]);
    const north = entityParts('minecraft:shulker_box[facing=north]', 4)!;
    expect(north[1]).toMatchObject({ from: [0, 0, 0], to: [16, 16, 12] });
  });
  it('бочка и прочее — не сущность', () => {
    expect(entityParts('minecraft:barrel[facing=up]', 1)).toBeNull();
  });
});

describe('поворот шалкера', () => {
  it('открытие на восток: крышка у x = 16, её верх — грань востока', () => {
    const [, lid] = entityParts('minecraft:shulker_box[facing=east]', 4)!;
    expect(lid).toMatchObject({ from: [4, 0, 0], to: [16, 16, 16] });
    expect(lid.faces[4]?.uv).toEqual(entityParts('minecraft:shulker_box[facing=up]', 4)![1].faces[0]?.uv);
  });
});
