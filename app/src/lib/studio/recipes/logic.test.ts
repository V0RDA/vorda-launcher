// Студия: recipes — тесты чистой логики панели.
import { describe, expect, it } from 'vitest';
import { changeCount, emptySpec, fromRecipe, gridToPattern, keptOf, nameFor, normalize, patternToGrid, pickKeep, poolChance, recipeProblem, resolveConflict, setLootEntry, setOre, setSpawn, targetInfo, toggleRemoved, unifyRule, upsertRecipe, newRecipe, rebase, silhouette, plural, freq, pct, setStat, statDraft, placeOf, placeAfter, paramStat, statLabel, statInt } from './logic';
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

describe('клетки рецепта автора для списка', () => {
  it('верстак по форме — сетка 3×3, узкий — столбиком; печь — ингредиенты', async () => {
    const { ownCells } = await import('./logic');
    const pick = { ...newRecipe('shaped'), ...gridToPattern(['a:i', 'a:i', 'a:i', null, 'a:s', null, null, 'a:s', null]), result: 'a:p' };
    expect(ownCells(pick)).toEqual({ cells: ['a:i', 'a:i', 'a:i', '', 'a:s', '', '', 'a:s', ''], wide: true });
    const stick = { ...newRecipe('shaped'), ...gridToPattern(['a:w', null, null, 'a:w', null, null, null, null, null]), result: 'a:s' };
    expect(ownCells(stick)).toEqual({ cells: ['a:w', 'a:w'], wide: false });
    expect(ownCells({ ...newRecipe('smelting'), ingredients: ['a:ore'], result: 'a:ingot' })).toEqual({ cells: ['a:ore'], wide: false });
    expect(ownCells({ ...newRecipe('smelting'), ingredients: [], result: 'a:ingot' })).toEqual({ cells: [''], wide: false });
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

describe('Студия вдвоём: слияние черновика', () => {
  const r = (name: string, count = 1) => ({ ...newRecipe(), name, result: 'minecraft:stick', count });
  it('правки разных элементов и полей не теряются', () => {
    const base = { ...emptySpec(), recipes: [r('a'), r('b')], removed: ['x:1'] };
    const mine = { ...base, recipes: [r('a', 5), r('b'), r('mine')] };
    const theirs = { ...base, recipes: [r('a'), r('b', 7), r('their')], target: 'kubejs' as const };
    const m = rebase(base, mine, theirs);
    expect(m.recipes.map((x) => [x.name, x.count])).toEqual([['a', 5], ['b', 7], ['their', 1], ['mine', 1]]);
    expect(m.target).toBe('kubejs');
    expect(m.removed).toEqual(['x:1']);
  });
  it('удаления: моё и друга; оба правили — моё', () => {
    const base = { ...emptySpec(), recipes: [r('a'), r('b'), r('c')] };
    const mine = { ...base, recipes: [r('b', 2), r('c', 3)] }; // убрал a
    const theirs = { ...base, recipes: [r('a'), r('c', 9)] }; // убрал b, правил c
    expect(rebase(base, mine, theirs).recipes.map((x) => [x.name, x.count])).toEqual([['c', 3], ['b', 2]]);
  });
  it('список без ключей — моё целиком; removed — множество', () => {
    const base = { ...emptySpec(), removed: ['x:1'] };
    // друг вернул x:1, я убрал x:2 — оба действия остаются (тест на двух профилях, 08.12)
    const m = rebase(base, { ...base, removed: ['x:1', 'x:2'] }, { ...base, removed: [] });
    expect(m.removed).toEqual(['x:2']);
    expect(rebase(base, { ...base, removed: ['x:1', 'x:2'] }, { ...base, removed: ['x:1', 'x:3'] }).removed).toEqual(['x:1', 'x:3', 'x:2']);
    expect(rebase(base, { ...base, removed: [] }, { ...base, removed: ['x:1', 'x:3'] }).removed).toEqual(['x:3']);
    const t = { id: null, profession: 'minecraft:farmer', level: 1, wants: 'a:b', wantsCount: 1, gives: 'a:c', givesCount: 1, maxUses: 1, remove: false };
    expect(rebase(base, { ...base, trades: [t] }, { ...base, trades: [{ ...t, level: 2 }] }).trades).toEqual([t]);
    expect(rebase(base, base, { ...base, removed: ['y:1'] }).removed).toEqual(['y:1']);
  });
});

describe('заглушка иконки по виду предмета', () => {
  it('Ice and Fire и обычные моды', () => {
    expect(silhouette('iceandfire:dragonsteel_fire_pickaxe')).toBe('pickaxe');
    expect(silhouette('iceandfire:dragonsteel_ice_shovel')).toBe('wrench');
    expect(silhouette('iceandfire:dragonsteel_lightning_hoe')).toBe('wrench');
    expect(silhouette('iceandfire:dragonsteel_fire_leggings')).toBe('shield');
    expect(silhouette('iceandfire:spawn_egg_fire_dragon')).toBe('pet');
    expect(silhouette('iceandfire:fire_dragon_heart')).toBe('heart');
    expect(silhouette('iceandfire:summoning_crystal_fire')).toBe('sparkles');
    expect(silhouette('iceandfire:dragon_bone_block_stairs')).toBe('cube');
    expect(silhouette('iceandfire:dragonbone_hanging_sign')).toBe('flag');
    expect(silhouette('minecraft:bread')).toBe('');
    expect(silhouette('minecraft:waxe')).toBe('');
  });
});

describe('«Характеристики»: правка и место в сборке', () => {
  const info = { param: 'attr:minecraft:generic.attack_damage@mainhand', from: 6, base: 1 };
  it('в черновик уходит сырое значение, возврат к исходному убирает правку', () => {
    const s = setStat(emptySpec(), 'minecraft:diamond_sword', info, 10);
    expect(s.stats).toEqual([{ kind: 'item', id: 'minecraft:diamond_sword', param: info.param, from: 6, to: 9 }]);
    expect(changeCount(s)).toBe(1);
    const again = setStat(s, 'minecraft:diamond_sword', info, 12);
    expect(again.stats).toHaveLength(1);
    expect(again.stats[0].to).toBe(11);
    expect(setStat(again, 'minecraft:diamond_sword', info, 7).stats).toEqual([]);
    expect(setStat(s, 'minecraft:diamond_sword', info, NaN).stats).toEqual([]);
    expect(statDraft(s, 'minecraft:diamond_sword', info.param)?.to).toBe(9);
  });
  it('место: своё прежнее значение не считается соперником', () => {
    const pool = [26, 9, 8, 7, 7, 5, 4];
    expect(placeOf(pool, 7)).toBe(4);
    expect(placeAfter(pool, 7, 10)).toEqual({ place: 2, total: 7 });
    expect(placeAfter(pool, 26, 1)).toEqual({ place: 7, total: 7 });
    expect(placeAfter([], 3, 5)).toEqual({ place: 1, total: 1 });
    // правка уже применена: в снимке 10, «было» считаем от исходных 7
    expect(placeAfter([26, 10, 8, 7, 5, 4], 10, 7).place).toBe(3);
  });
  it('подписи параметров', () => {
    expect(statLabel('damage')).toBe('Урон');
    expect(statLabel('irons_spellbooks:max_mana')).toBe('Max mana');
    expect(statInt('durability')).toBe(true);
    expect(paramStat('attr:minecraft:generic.attack_damage@mainhand')).toEqual({ key: 'damage', base: 1 });
    expect(paramStat('attr:minecraft:generic.attack_speed@mainhand')).toEqual({ key: 'speed', base: 4 });
    expect(paramStat('max_damage')).toEqual({ key: 'durability', base: 0 });
    expect(paramStat('attr:irons_spellbooks:max_mana@chest')).toEqual({ key: 'irons_spellbooks:max_mana', base: 0 });
  });
});
