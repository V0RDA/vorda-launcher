import { describe, expect, it } from 'vitest';
import { distance, find, norm, score, swapLayout } from './search';

const items = [
  { id: 'minecraft:iron_ingot', name: 'Железный слиток', en: 'Iron Ingot', modName: 'Minecraft' },
  { id: 'minecraft:iron_ore', name: 'Железная руда', en: 'Iron Ore', modName: 'Minecraft' },
  { id: 'minecraft:dirt', name: 'Земля', en: 'Dirt', modName: 'Minecraft' },
  { id: 'create:cogwheel', name: 'Шестерня', en: 'Cogwheel', modName: 'Create' },
  { id: 'create:mechanical_press', name: 'Механический пресс', en: 'Mechanical Press', modName: 'Create' },
  { id: 'minecraft:zombie', name: 'Зомби', en: 'Zombie', modName: 'Minecraft' },
];
const ids = (l: { id: string }[]) => l.map((e) => e.id);

describe('поиск Студии', () => {
  it('нормализует ё, коды цвета и знаки', () => {
    expect(norm('§6Ёлка_Большая')).toBe('елка большая');
  });

  it('раскладка', () => {
    expect(swapLayout('ptvkz')).toBe('земля');
    expect(swapLayout('руды')).toBe('hels');
  });

  it('расстояние с перестановкой', () => {
    expect(distance('железо', 'желзео')).toBe(1);
    expect(distance('abc', 'abcdef', 2)).toBe(Infinity);
  });

  it('по-русски, по-английски, по id и моду', () => {
    expect(ids(find(items, 'железн'))).toEqual(['minecraft:iron_ore', 'minecraft:iron_ingot']);
    expect(ids(find(items, 'iron ingot'))[0]).toBe('minecraft:iron_ingot');
    expect(ids(find(items, 'cogwheel'))).toEqual(['create:cogwheel']);
    expect(ids(find(items, 'create'))).toEqual(expect.arrayContaining(['create:cogwheel', 'create:mechanical_press']));
    expect(ids(find(items, 'create пресс'))).toEqual(['create:mechanical_press']);
    expect(score(items[0], 'minecraft:iron_ingot')).toBe(1000);
  });

  it('с опечаткой и в другой раскладке', () => {
    expect(ids(find(items, 'шестерян'))).toEqual(['create:cogwheel']);
    expect(ids(find(items, 'зомеи'))).toEqual(['minecraft:zombie']);
    expect(ids(find(items, 'ptvkz'))).toEqual(['minecraft:dirt']);
  });

  it('короткое слово без опечаток — без мусора', () => {
    expect(find(items, 'зом').length).toBe(1);
    expect(find(items, 'xyz')).toEqual([]);
  });

  it('недавние — наверх', () => {
    expect(ids(find(items, '', ['create:cogwheel'])).slice(0, 2)).toEqual(['create:cogwheel', 'minecraft:iron_ingot']);
    expect(ids(find(items, 'железн', ['minecraft:iron_ingot']))[0]).toBe('minecraft:iron_ingot');
  });
});
