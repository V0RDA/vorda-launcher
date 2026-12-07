// Студия: recipes — тесты чистой логики панели.
import { describe, expect, it } from 'vitest';
import {
  changeCount,
  emptySpec,
  fromRecipe,
  gridToPattern,
  keptOf,
  nameFor,
  normalize,
  patternToGrid,
  pickKeep,
  poolChance,
  recipeProblem,
  resolveConflict,
  setLootEntry,
  setOre,
  setSpawn,
  targetInfo,
  toggleRemoved,
  unifyRule,
  upsertRecipe,
  newRecipe,
  plural,
  freq,
  pct,
} from './logic';
import type { Conflict, Material, Recipe, Targets } from './types';

describe('сетка верстака', () => {
  it('одинаковые предметы — одна буква, пустые — пробел', () => {
    const g = ['minecraft:iron_ingot', 'minecraft:iron_ingot', 'minecraft:iron_ingot', null, 'minecraft:stick', null, null, 'minecraft:stick', null];
    const { pattern, key } = gridToPattern(g);
    expect(pattern).toEqual(['AAA', ' B ', ' B ']);
    expect(key).toEqual({ A: 'minecraft:iron_ingot', B: 'minecraft:stick' });
    expect(patternToGrid(pattern, key)).toEqual(g);
  });

  it('раскладка уже 3 — в сетку слева сверху', () => {
    expect(patternToGrid(['C', 'S'], { C: 'minecraft:coal', S: 'minecraft:stick' })).toEqual(['minecraft:coal', null, null, 'minecraft:stick', null, null, null, null, null]);
  });
});

describe('рецепты автора', () => {
  it('имя файла из результата без повторов', () => {
    expect(nameFor('minecraft:iron_pickaxe', [])).toBe('iron_pickaxe');
    expect(nameFor('minecraft:iron_pickaxe', ['iron_pickaxe', 'iron_pickaxe_2'])).toBe('iron_pickaxe_3');
  });

  it('проблемы рецепта понятным текстом', () => {
    expect(recipeProblem(newRecipe())).toMatch(/даёт/);
    expect(recipeProblem({ ...newRecipe(), result: 'minecraft:torch' })).toMatch(/сетку/);
    expect(recipeProblem({ ...newRecipe('smelting'), result: 'minecraft:iron_ingot', ingredients: ['minecraft:raw_iron'] })).toBeNull();
    expect(recipeProblem({ ...newRecipe('smithing'), result: 'x:y', ingredients: ['a:b'] })).toMatch(/шаблон/);
  });

  it('добавление и замена по имени, свой рецепт удаляется из черновика', () => {
    let s = upsertRecipe(emptySpec(), { ...newRecipe('shapeless'), result: 'minecraft:torch', ingredients: ['minecraft:coal', '', 'minecraft:stick'] });
    expect(s.recipes[0].name).toBe('torch');
    expect(s.recipes[0].ingredients).toEqual(['minecraft:coal', 'minecraft:stick']);
    s = upsertRecipe(s, { ...s.recipes[0], count: 8 });
    expect(s.recipes).toHaveLength(1);
    expect(s.recipes[0].count).toBe(8);
    s = toggleRemoved(s, 'vorda_studio:torch');
    expect(s.recipes).toHaveLength(0);
  });

  it('чужой рецепт в конструктор — с пометкой «заменяет»', () => {
    const r: Recipe = {
      id: 'minecraft:iron_pickaxe',
      type: 'minecraft:crafting_shaped',
      group: 'shaped',
      inputs: [],
      outputs: [{ item: 'minecraft:iron_pickaxe', count: 1, chance: 1, fluid: false }],
      pattern: ['III', ' S ', ' S '],
      key: { I: { options: ['#forge:ingots/iron'], count: 3, fluid: false }, S: { options: ['minecraft:stick'], count: 2, fluid: false } },
      source: 'x.jar',
    };
    const n = fromRecipe(r)!;
    expect(n.replaces).toBe('minecraft:iron_pickaxe');
    expect(n.pattern).toEqual(['AAA', ' B ', ' B ']);
    expect(n.key.A).toBe('#forge:ingots/iron');
    expect(fromRecipe({ ...r, group: 'machine', type: 'mekanism:enriching' })).toBeNull();
    expect(fromRecipe({ ...r, group: 'machine', type: 'create:pressing', pattern: undefined, key: undefined, inputs: [{ options: ['minecraft:iron_ingot'], count: 1, fluid: false }] })?.kind).toBe('create:pressing');
  });
});

describe('конфликты', () => {
  const c: Conflict = {
    key: 'k',
    group: 'shaped',
    recipes: ['mekanism:storage_blocks/tin', 'thermal:storage/tin_block', 'immersiveengineering:x'],
    outputs: ['mekanism:block_tin', 'thermal:tin_block', 'immersiveengineering:y'],
    sources: [],
  };

  it('«оставить этот» убирает остальные, повтор не дублирует', () => {
    let s = resolveConflict(emptySpec(), c, 'thermal:storage/tin_block');
    expect(s.removed.sort()).toEqual(['immersiveengineering:x', 'mekanism:storage_blocks/tin']);
    expect(keptOf(s, c)).toBe('thermal:storage/tin_block');
    s = resolveConflict(s, c, 'thermal:storage/tin_block');
    expect(s.removed).toHaveLength(2);
  });

  it('главный мод по приоритету, свой рецепт важнее', () => {
    expect(pickKeep(c, ['minecraft', 'thermal', 'mekanism'])).toBe('thermal:storage/tin_block');
    expect(pickKeep({ ...c, recipes: [...c.recipes, 'vorda_studio:tin'] }, ['thermal'])).toBe('vorda_studio:tin');
    expect(keptOf(emptySpec(), c)).toBeNull();
  });

  it('замена чужого рецепта тоже считается решением', () => {
    const s = { ...emptySpec(), removed: ['immersiveengineering:x'], recipes: [{ ...newRecipe(), name: 'tin', replaces: 'mekanism:storage_blocks/tin' }] };
    expect(keptOf(s, c)).toBe('thermal:storage/tin_block');
  });
});

describe('материалы', () => {
  const m: Material = {
    name: 'tin',
    mods: ['mekanism', 'thermal'],
    recipes: 3,
    ores: ['mekanism:ore_tin_small'],
    forms: [
      { form: 'ingots', tags: [], items: ['thermal:tin_ingot', 'mekanism:ingot_tin'], main: 'thermal:tin_ingot' },
      { form: 'ores', tags: [], items: ['thermal:tin_ore', 'mekanism:tin_ore'], main: 'thermal:tin_ore' },
    ],
  };
  it('главный по умолчанию, остальные ведут к нему, руды выключаются', () => {
    const r = unifyRule(m);
    expect(r.main).toEqual({ ingots: 'thermal:tin_ingot', ores: 'thermal:tin_ore' });
    expect(r.others.sort()).toEqual(['mekanism:ingot_tin', 'mekanism:tin_ore']);
    expect(r.disableOres).toEqual(['mekanism:ore_tin_small']);
  });
  it('выбранный вручную главный', () => {
    const r = unifyRule(m, { ingots: 'mekanism:ingot_tin' }, false);
    expect(r.main.ingots).toBe('mekanism:ingot_tin');
    expect(r.others).toContain('thermal:tin_ingot');
    expect(r.disableOres).toEqual([]);
  });
});

describe('баланс', () => {
  it('правка, совпавшая с исходной, исчезает из черновика', () => {
    let s = setLootEntry(emptySpec(), 'minecraft:chests/simple_dungeon', { pool: 0, entry: 1, weight: 40, min: null, max: null, remove: false });
    expect(s.loot[0].entries).toHaveLength(1);
    s = setLootEntry(s, 'minecraft:chests/simple_dungeon', { pool: 0, entry: 1, weight: null, min: null, max: null, remove: false });
    expect(s.loot).toHaveLength(0);
    s = setOre(emptySpec(), { feature: 'minecraft:ore_diamond', perChunk: null, minY: null, maxY: null, size: null, off: true });
    expect(s.ores).toHaveLength(1);
    s = setOre(s, { feature: 'minecraft:ore_diamond', perChunk: null, minY: null, maxY: null, size: null, off: false });
    expect(s.ores).toHaveLength(0);
    s = setSpawn(emptySpec(), { entity: 'minecraft:zombie', weight: 10, min: null, max: null, off: false });
    expect(changeCount(s)).toBe(1);
  });

  it('шанс пула: вес и число попыток', () => {
    expect(poolChance([1, 1], 0, 1)).toBeCloseTo(0.5);
    expect(poolChance([1, 1], 0, 2)).toBeCloseTo(0.75);
    expect(poolChance([0, 0], 0, 1)).toBe(0);
    expect(pct(0.5)).toBe('50 %');
    expect(pct(0.004)).toBe('<1 %');
    expect(freq(0.25)).toBe('раз в 4 чанков');
    expect(freq(7)).toBe('~7 на чанк');
    expect(freq(0)).toBe('выключена');
  });
});

describe('куда записать', () => {
  const t: Targets = { worlds: ['Мир'], global: null, kubejs: 'kubejs', recommended: 'kubejs' };
  it('объясняет разницу и что доступно', () => {
    expect(targetInfo('worlds', t).text).toMatch(/Новые миры/);
    expect(targetInfo('global', t).available).toBe(false);
    expect(targetInfo('kubejs', t).available).toBe(true);
    expect(targetInfo('worlds', { ...t, worlds: [] }).badge).toBe('миров нет');
    expect(plural(1, 'мир', 'мира', 'миров')).toBe('мир');
    expect(plural(3, 'мир', 'мира', 'миров')).toBe('мира');
    expect(plural(11, 'мир', 'мира', 'миров')).toBe('миров');
  });
  it('старый черновик дополняется', () => {
    expect(normalize({ removed: ['a:b'] } as never)).toMatchObject({ removed: ['a:b'], recipes: [], target: 'auto' });
  });
});

import { recentFirst, recentItems, rememberItem } from './recent';

describe('недавние предметы', () => {
  const mem = () => {
    const m = new Map<string, string>();
    return { getItem: (k: string) => m.get(k) ?? null, setItem: (k: string, v: string) => void m.set(k, v) };
  };
  it('запоминает на сборку, без повторов, последний — первым', () => {
    const s = mem();
    rememberItem('a', 'minecraft:wheat', s);
    rememberItem('a', 'minecraft:sugar', s);
    rememberItem('a', 'minecraft:wheat', s);
    expect(recentItems('a', s)).toEqual(['minecraft:wheat', 'minecraft:sugar']);
    expect(recentItems('b', s)).toEqual([]);
  });
  it('поднимает недавние наверх, остальной порядок сохраняет', () => {
    const rows = ['x', 'y', 'z', 'w'].map((id) => ({ id }));
    expect(recentFirst(rows, (r) => r.id, ['z', 'w']).map((r) => r.id)).toEqual(['z', 'w', 'x', 'y']);
  });
  it('битое хранилище — пустой список', () => {
    expect(recentItems('a', { getItem: () => '{oops', setItem: () => {} })).toEqual([]);
  });
});
