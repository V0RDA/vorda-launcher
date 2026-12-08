// Студия: recipes — мок для браузерного превью: сборка Forge 1.20.1 с Create, Mekanism, Thermal и Immersive Engineering.
// Иконки — простые пиксельные значки по материалу и форме (в лаунчере — настоящие текстуры из JAR).
import type {
  ApplyReport,
  Change,
  Conflict,
  DraftReport,
  Ingredient,
  ItemRow,
  Loot,
  LootEntry,
  Material,
  Ore,
  Overview,
  Page,
  PlannedFile,
  Query,
  Recipe,
  Spawn,
  Spec,
  StatEdit,
  StatItem,
  StatMod,
  StatPatchState,
  StatPool,
  StatSetting,
  StatSnap,
  Trade,
} from './types';
import { emptySpec, normalize, pct } from './logic';

const JAR: Record<string, string> = {
  minecraft: '1.20.1.jar',
  create: 'create-1.20.1-0.5.1.j.jar',
  mekanism: 'Mekanism-1.20.1-10.4.15.jar',
  thermal: 'thermal_foundation-1.20.1-11.0.6.jar',
  immersiveengineering: 'ImmersiveEngineering-1.20.1-10.1.0.jar',
  kubejs: 'kubejs-forge-2001.6.5.jar',
  almostunified: 'almostunified-forge-1.20.1-0.9.4.jar',
};

const NAMES: Record<string, string> = {
  'minecraft:iron_ingot': 'Железный слиток',
  'minecraft:iron_nugget': 'Железный самородок',
  'minecraft:iron_block': 'Железный блок',
  'minecraft:raw_iron': 'Необработанное железо',
  'minecraft:iron_ore': 'Железная руда',
  'minecraft:iron_pickaxe': 'Железная кирка',
  'minecraft:iron_sword': 'Железный меч',
  'minecraft:copper_ingot': 'Медный слиток',
  'minecraft:copper_block': 'Медный блок',
  'minecraft:raw_copper': 'Необработанная медь',
  'minecraft:copper_ore': 'Медная руда',
  'minecraft:gold_ingot': 'Золотой слиток',
  'minecraft:diamond': 'Алмаз',
  'minecraft:diamond_ore': 'Алмазная руда',
  'minecraft:diamond_pickaxe': 'Алмазная кирка',
  'minecraft:netherite_pickaxe': 'Незеритовая кирка',
  'minecraft:netherite_ingot': 'Незеритовый слиток',
  'minecraft:netherite_upgrade_smithing_template': 'Кузнечный шаблон',
  'minecraft:stick': 'Палка',
  'minecraft:coal': 'Уголь',
  'minecraft:torch': 'Факел',
  'minecraft:cobblestone': 'Булыжник',
  'minecraft:stone': 'Камень',
  'minecraft:stone_bricks': 'Каменные кирпичи',
  'minecraft:furnace': 'Печь',
  'minecraft:crafting_table': 'Верстак',
  'minecraft:blast_furnace': 'Плавильная печь',
  'minecraft:stonecutter': 'Камнерез',
  'minecraft:smithing_table': 'Кузнечный стол',
  'minecraft:bone': 'Кость',
  'minecraft:string': 'Нить',
  'minecraft:rotten_flesh': 'Гнилая плоть',
  'minecraft:gunpowder': 'Порох',
  'minecraft:saddle': 'Седло',
  'minecraft:name_tag': 'Бирка',
  'minecraft:golden_apple': 'Золотое яблоко',
  'minecraft:bread': 'Хлеб',
  'minecraft:emerald': 'Изумруд',
  'minecraft:zombie': 'Зомби',
  'minecraft:skeleton': 'Скелет',
  'minecraft:creeper': 'Крипер',
  'minecraft:spider': 'Паук',
  'minecraft:enderman': 'Эндермен',
  'minecraft:cow': 'Корова',
  'minecraft:sheep': 'Овца',
  'minecraft:pig': 'Свинья',
  'minecraft:zombie_spawn_egg': 'Яйцо зомби',
  'minecraft:skeleton_spawn_egg': 'Яйцо скелета',
  'minecraft:creeper_spawn_egg': 'Яйцо крипера',
  'minecraft:spider_spawn_egg': 'Яйцо паука',
  'minecraft:enderman_spawn_egg': 'Яйцо эндермена',
  'minecraft:cow_spawn_egg': 'Яйцо коровы',
  'minecraft:sheep_spawn_egg': 'Яйцо овцы',
  'minecraft:pig_spawn_egg': 'Яйцо свиньи',
  'create:copper_sheet': 'Медный лист',
  'create:iron_sheet': 'Железный лист',
  'create:copper_nugget': 'Медный самородок',
  'create:zinc_ingot': 'Цинковый слиток',
  'create:zinc_ore': 'Цинковая руда',
  'create:raw_zinc': 'Необработанный цинк',
  'create:andesite_alloy': 'Андезитовый сплав',
  'create:mechanical_press': 'Механический пресс',
  'create:crushing_wheel': 'Дробильное колесо',
  'create:crushed_raw_iron': 'Дроблёное железо',
  'mekanism:ingot_tin': 'Оловянный слиток',
  'mekanism:block_tin': 'Блок олова',
  'mekanism:tin_ore': 'Оловянная руда',
  'mekanism:raw_tin': 'Необработанное олово',
  'mekanism:dust_tin': 'Оловянная пыль',
  'mekanism:ingot_lead': 'Свинцовый слиток',
  'mekanism:block_lead': 'Блок свинца',
  'mekanism:lead_ore': 'Свинцовая руда',
  'mekanism:dust_copper': 'Медная пыль',
  'mekanism:ingot_osmium': 'Осмиевый слиток',
  'mekanism:osmium_ore': 'Осмиевая руда',
  'mekanism:enrichment_chamber': 'Обогатительная камера',
  'mekanism:dust_iron': 'Железная пыль',
  // Ice and Fire: у части предметов иконки в моке нет — видно заглушку по виду предмета
  'iceandfire:dragonsteel_fire_ingot': 'Слиток огненной драконьей стали',
  'iceandfire:dragonsteel_fire_sword': 'Огненный меч из драконьей стали',
  'iceandfire:dragonsteel_fire_pickaxe': 'Кирка из огненной драконьей стали',
  'iceandfire:dragonsteel_fire_shovel': 'Лопата из огненной драконьей стали',
  'iceandfire:dragonsteel_fire_leggings': 'Поножи из огненной драконьей стали',
  'iceandfire:fire_dragon_heart': 'Сердце огненного дракона',
  'iceandfire:spawn_egg_fire_dragon': 'Яйцо призыва огненного дракона',
  'iceandfire:summoning_crystal_fire': 'Кристалл призыва огненного дракона',
  'iceandfire:dragon_bone_block_stairs': 'Ступени из драконьей кости',
  'iceandfire:dreadwood_hanging_sign': 'Подвесная табличка',
  'iceandfire:armor_upgrade_charm': 'Бонус к защите от атак',
  'thermal:tin_ingot': 'Оловянный слиток',
  'thermal:tin_block': 'Оловянный блок',
  'thermal:tin_ore': 'Оловянная руда',
  'thermal:raw_tin': 'Необработанное олово',
  'thermal:tin_dust': 'Оловянная пыль',
  'thermal:tin_nugget': 'Оловянный самородок',
  'thermal:lead_ingot': 'Свинцовый слиток',
  'thermal:lead_block': 'Свинцовый блок',
  'thermal:lead_ore': 'Свинцовая руда',
  'thermal:silver_ingot': 'Серебряный слиток',
  'thermal:silver_ore': 'Серебряная руда',
  'thermal:copper_dust': 'Медная пыль',
  'thermal:copper_plate': 'Медная пластина',
  'thermal:iron_gear': 'Железная шестерня',
  'thermal:bronze_ingot': 'Бронзовый слиток',
  'immersiveengineering:ingot_lead': 'Свинцовый слиток',
  'immersiveengineering:storage_lead': 'Блок свинца',
  'immersiveengineering:ore_lead': 'Свинцовая руда',
  'immersiveengineering:ingot_silver': 'Серебряный слиток',
  'immersiveengineering:ore_silver': 'Серебряная руда',
  'immersiveengineering:plate_copper': 'Медная пластина',
  'immersiveengineering:dust_copper': 'Медная пыль',
  'immersiveengineering:ingot_steel': 'Стальной слиток',
};

// ---------- пиксельные значки для превью

const COLORS: [string, string][] = [
  ['netherite', '#4a3f45'],
  ['diamond', '#5fe3d6'],
  ['emerald', '#2fc76a'],
  ['gold', '#f5cf3a'],
  ['copper', '#e07b4f'],
  ['tin', '#c6d4dc'],
  ['lead', '#7a7ea6'],
  ['silver', '#e4edf5'],
  ['osmium', '#9fb6d0'],
  ['zinc', '#b9d3b0'],
  ['bronze', '#c8893a'],
  ['steel', '#8a8f96'],
  ['andesite', '#a9ab9f'],
  ['iron', '#d8d8d8'],
  ['coal', '#3a3a3a'],
  ['stick', '#9a7444'],
  ['torch', '#ffcf5a'],
  ['bone', '#efeadb'],
  ['string', '#f2f2f2'],
  ['flesh', '#a0583a'],
  ['gunpowder', '#666666'],
  ['bread', '#c99a4a'],
  ['apple', '#f5cf3a'],
  ['saddle', '#8a4f2a'],
  ['name_tag', '#d9c49a'],
  ['zombie', '#4c8a3c'],
  ['skeleton', '#cfcfcf'],
  ['creeper', '#4caf50'],
  ['spider', '#3b302b'],
  ['enderman', '#2a1f33'],
  ['cow', '#6b4a32'],
  ['sheep', '#e9e9e9'],
  ['pig', '#f0a0a0'],
  ['stone', '#8c8c8c'],
  ['cobble', '#7a7a7a'],
];

function colorOf(id: string): string {
  const p = id.split(':')[1] ?? id;
  for (const [k, c] of COLORS) if (p.includes(k)) return c;
  let h = 0;
  for (const ch of id) h = (h * 31 + ch.charCodeAt(0)) % 360;
  return `hsl(${h} 45% 60%)`;
}

const SHAPES: [RegExp, string][] = [
  [/spawn_egg/, 'M6 2h4v1h1v2h1v5h-1v2h-1v1H6v-1H5v-2H4V5h1V3h1z'],
  [/pickaxe/, 'M3 3h9v1h1v2h-2V5H9v1l-5 5v2H3v-1h-1v-2h2l5-5V5H7V4H3z'],
  [/sword/, 'M11 2h3v3l-6 6 1 1-1 1-1-1-2 2-1-1 2-2-1-1 1-1 1 1 6-6z'],
  [/_ore$|^ore_|:ore_/, 'M1 1h14v14H1z'],
  [/ingot/, 'M2 9l4-4h8v2l-4 4H2z'],
  [/nugget/, 'M5 7h4v1h1v3H9v1H5v-1H4V8h1z'],
  [/dust/, 'M4 9h2v2H4zM7 7h3v3H7zM10 10h2v2h-2zM6 11h2v2H6zM9 5h2v2H9z'],
  [/plate|sheet/, 'M2 6h12v1h1v3h-1v1H2v-1H1V7h1z'],
  [/gear/, 'M7 1h2v2h2V2h1v2h2v1h-1v2h2v2h-2v2h1v1h-2v1h-1v-1H9v2H7v-2H5v1H4v-1H2v-1h1V9H1V7h2V5H2V4h2V2h1v1h2z'],
  [/raw_|crushed/, 'M4 4h5v1h2v2h1v4h-1v1H9v1H5v-1H4v-2H3V6h1z'],
  [/stick|torch/, 'M10 2h2v2h-1v1h-1v1H9v1H8v1H7v1H6v1H5v1H4v1H3v-2h1V9h1V8h1V7h1V6h1V5h1V4h1z'],
  [/block|storage|bricks|stone|cobble|table|furnace|cutter|press|wheel|chamber/, 'M1 1h14v14H1z'],
];

function shapeOf(id: string): string {
  const p = id.split(':')[1] ?? id;
  for (const [re, d] of SHAPES) if (re.test(p)) return d;
  return 'M3 3h10v10H3z';
}

function svgIcon(id: string): string {
  const c = colorOf(id);
  const p = id.split(':')[1] ?? id;
  let body: string;
  if (/_ore$|^ore_|:ore_/.test(id) || /_ore$/.test(p)) {
    body = `<path d="M1 1h14v14H1z" fill="#7d7d7d"/><path d="M1 1h14v1H1zM1 1h1v14H1z" fill="#999"/><path d="M3 4h3v2H3zM9 3h3v2H9zM6 8h3v3H6zM11 9h2v3h-2zM3 11h2v2H3z" fill="${c}"/>`;
  } else {
    const d = shapeOf(id);
    body = `<path d="${d}" fill="#000" opacity=".35" transform="translate(1 1)"/><path d="${d}" fill="${c}"/>`;
  }
  const svg = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 17 17" shape-rendering="crispEdges">${body}</svg>`;
  return 'data:image/svg+xml;base64,' + btoa(svg);
}

// ---------- рецепты

const ing = (item: string, count = 1): Ingredient => ({ options: item.startsWith('#') ? [item] : [item], count, fluid: false });
const out = (item: string, count = 1, chance = 1) => ({ item, count, chance, fluid: false });
const src = (id: string) => JAR[id.split(':')[0]] ?? 'datapack';

function shaped(id: string, pattern: string[], key: Record<string, string>, result: string, count = 1): Recipe {
  const k: Record<string, Ingredient> = {};
  for (const [c, v] of Object.entries(key)) k[c] = ing(v);
  const inputs: Ingredient[] = Object.entries(key).map(([c, v]) => ing(v, pattern.join('').split(c).length - 1));
  return { id, type: 'minecraft:crafting_shaped', group: 'shaped', inputs, outputs: [out(result, count)], station: 'minecraft:crafting_table', pattern, key: k, source: src(id) };
}
function shapeless(id: string, items: string[], result: string, count = 1): Recipe {
  return { id, type: 'minecraft:crafting_shapeless', group: 'shapeless', inputs: items.map((i) => ing(i)), outputs: [out(result, count)], station: 'minecraft:crafting_table', source: src(id) };
}
function cook(id: string, group: 'smelting' | 'blasting', input: string, result: string): Recipe {
  return { id, type: `minecraft:${group}`, group, inputs: [ing(input)], outputs: [out(result)], station: group === 'smelting' ? 'minecraft:furnace' : 'minecraft:blast_furnace', source: src(id) };
}
function machine(id: string, type: string, station: string, inputs: string[], outputs: [string, number, number?][]): Recipe {
  return { id, type, group: 'machine', inputs: inputs.map((i) => ing(i)), outputs: outputs.map(([i, n, ch]) => out(i, n, ch ?? 1)), station, source: src(id) };
}

const RECIPES: Recipe[] = [
  shaped('minecraft:iron_pickaxe', ['III', ' S ', ' S '], { I: '#forge:ingots/iron', S: '#forge:rods/wooden' }, 'minecraft:iron_pickaxe'),
  shaped('minecraft:diamond_pickaxe', ['DDD', ' S ', ' S '], { D: 'minecraft:diamond', S: 'minecraft:stick' }, 'minecraft:diamond_pickaxe'),
  shaped('minecraft:iron_sword', ['I', 'I', 'S'], { I: '#forge:ingots/iron', S: 'minecraft:stick' }, 'minecraft:iron_sword'),
  shaped('minecraft:iron_block', ['III', 'III', 'III'], { I: 'minecraft:iron_ingot' }, 'minecraft:iron_block'),
  shaped('minecraft:copper_block', ['CCC', 'CCC', 'CCC'], { C: 'minecraft:copper_ingot' }, 'minecraft:copper_block'),
  shaped('minecraft:furnace', ['CCC', 'C C', 'CCC'], { C: 'minecraft:cobblestone' }, 'minecraft:furnace'),
  shaped('minecraft:torch', ['C', 'S'], { C: 'minecraft:coal', S: 'minecraft:stick' }, 'minecraft:torch', 4),
  shapeless('minecraft:iron_ingot_from_iron_block', ['minecraft:iron_block'], 'minecraft:iron_ingot', 9),
  shapeless('minecraft:iron_nugget', ['minecraft:iron_ingot'], 'minecraft:iron_nugget', 9),
  cook('minecraft:iron_ingot_from_smelting_raw_iron', 'smelting', 'minecraft:raw_iron', 'minecraft:iron_ingot'),
  cook('minecraft:iron_ingot_from_blasting_raw_iron', 'blasting', 'minecraft:raw_iron', 'minecraft:iron_ingot'),
  cook('minecraft:copper_ingot_from_smelting_raw_copper', 'smelting', 'minecraft:raw_copper', 'minecraft:copper_ingot'),
  {
    id: 'minecraft:stone_bricks_from_stone_stonecutting',
    type: 'minecraft:stonecutting',
    group: 'stonecutting',
    inputs: [ing('minecraft:stone')],
    outputs: [out('minecraft:stone_bricks')],
    station: 'minecraft:stonecutter',
    source: JAR.minecraft,
  },
  {
    id: 'minecraft:netherite_pickaxe_smithing',
    type: 'minecraft:smithing_transform',
    group: 'smithing',
    inputs: [ing('minecraft:netherite_upgrade_smithing_template'), ing('minecraft:diamond_pickaxe'), ing('minecraft:netherite_ingot')],
    outputs: [out('minecraft:netherite_pickaxe')],
    station: 'minecraft:smithing_table',
    source: JAR.minecraft,
  },
  machine('create:pressing/iron_ingot', 'create:pressing', 'create:mechanical_press', ['#forge:ingots/iron'], [['create:iron_sheet', 1]]),
  machine('create:pressing/copper_ingot', 'create:pressing', 'create:mechanical_press', ['#forge:ingots/copper'], [['create:copper_sheet', 1]]),
  machine('create:crushing/raw_iron', 'create:crushing', 'create:crushing_wheel', ['minecraft:raw_iron'], [['create:crushed_raw_iron', 1], ['create:crushed_raw_iron', 1, 0.75]]),
  shapeless('create:crafting/materials/andesite_alloy', ['minecraft:iron_nugget', 'minecraft:stone'], 'create:andesite_alloy'),
  machine('mekanism:enriching/dust/iron', 'mekanism:enriching', 'mekanism:enrichment_chamber', ['minecraft:raw_iron'], [['mekanism:dust_iron', 2]]),
  shaped('mekanism:storage_blocks/tin', ['###', '###', '###'], { '#': '#forge:ingots/tin' }, 'mekanism:block_tin'),
  shaped('thermal:storage/tin_block', ['###', '###', '###'], { '#': '#forge:ingots/tin' }, 'thermal:tin_block'),
  shaped('mekanism:storage_blocks/lead', ['###', '###', '###'], { '#': '#forge:ingots/lead' }, 'mekanism:block_lead'),
  shaped('thermal:storage/lead_block', ['###', '###', '###'], { '#': '#forge:ingots/lead' }, 'thermal:lead_block'),
  shaped('immersiveengineering:crafting/ingot_lead_to_storage_lead', ['III', 'III', 'III'], { I: '#forge:ingots/lead' }, 'immersiveengineering:storage_lead'),
  cook('mekanism:processing/tin/ingot/from_raw_smelting', 'smelting', '#forge:raw_materials/tin', 'mekanism:ingot_tin'),
  cook('thermal:smelting/tin_ingot_from_raw_smelting', 'smelting', '#forge:raw_materials/tin', 'thermal:tin_ingot'),
  shaped('thermal:parts/iron_gear', [' I ', 'I I', ' I '], { I: '#forge:ingots/iron' }, 'thermal:iron_gear'),
  shapeless('thermal:bronze_ingot_4', ['#forge:ingots/copper', '#forge:ingots/copper', '#forge:ingots/copper', '#forge:ingots/tin'], 'thermal:bronze_ingot', 4),
  machine('immersiveengineering:metalpress/plate_copper', 'immersiveengineering:metal_press', 'immersiveengineering:metal_press', ['#forge:ingots/copper'], [['immersiveengineering:plate_copper', 1]]),
];

const CONFLICTS: Conflict[] = [
  {
    key: 'shaped 3×3 #forge:ingots/tin',
    group: 'shaped',
    recipes: ['mekanism:storage_blocks/tin', 'thermal:storage/tin_block'],
    outputs: ['mekanism:block_tin', 'thermal:tin_block'],
    sources: [JAR.mekanism, JAR.thermal],
  },
  {
    key: 'shaped 3×3 #forge:ingots/lead',
    group: 'shaped',
    recipes: ['mekanism:storage_blocks/lead', 'thermal:storage/lead_block', 'immersiveengineering:crafting/ingot_lead_to_storage_lead'],
    outputs: ['mekanism:block_lead', 'thermal:lead_block', 'immersiveengineering:storage_lead'],
    sources: [JAR.mekanism, JAR.thermal, JAR.immersiveengineering],
  },
  {
    key: 'smelting #forge:raw_materials/tin',
    group: 'smelting',
    recipes: ['mekanism:processing/tin/ingot/from_raw_smelting', 'thermal:smelting/tin_ingot_from_raw_smelting'],
    outputs: ['mekanism:ingot_tin', 'thermal:tin_ingot'],
    sources: [JAR.mekanism, JAR.thermal],
  },
];

const MATERIALS: Material[] = [
  {
    name: 'tin',
    mods: ['mekanism', 'thermal'],
    recipes: 14,
    ores: ['mekanism:ore_tin_small', 'mekanism:ore_tin_large'],
    forms: [
      { form: 'ingots', tags: ['forge:ingots/tin'], items: ['thermal:tin_ingot', 'mekanism:ingot_tin'], main: 'thermal:tin_ingot' },
      { form: 'storage_blocks', tags: ['forge:storage_blocks/tin'], items: ['thermal:tin_block', 'mekanism:block_tin'], main: 'thermal:tin_block' },
      { form: 'ores', tags: ['forge:ores/tin'], items: ['thermal:tin_ore', 'mekanism:tin_ore'], main: 'thermal:tin_ore' },
      { form: 'raw_materials', tags: ['forge:raw_materials/tin'], items: ['thermal:raw_tin', 'mekanism:raw_tin'], main: 'thermal:raw_tin' },
      { form: 'dusts', tags: ['forge:dusts/tin'], items: ['thermal:tin_dust', 'mekanism:dust_tin'], main: 'thermal:tin_dust' },
    ],
  },
  {
    name: 'lead',
    mods: ['immersiveengineering', 'mekanism', 'thermal'],
    recipes: 19,
    ores: ['mekanism:ore_lead', 'immersiveengineering:ore_lead'],
    forms: [
      { form: 'ingots', tags: ['forge:ingots/lead'], items: ['thermal:lead_ingot', 'mekanism:ingot_lead', 'immersiveengineering:ingot_lead'], main: 'thermal:lead_ingot' },
      { form: 'storage_blocks', tags: ['forge:storage_blocks/lead'], items: ['thermal:lead_block', 'mekanism:block_lead', 'immersiveengineering:storage_lead'], main: 'thermal:lead_block' },
      { form: 'ores', tags: ['forge:ores/lead'], items: ['thermal:lead_ore', 'mekanism:lead_ore', 'immersiveengineering:ore_lead'], main: 'thermal:lead_ore' },
    ],
  },
  {
    name: 'copper',
    mods: ['create', 'immersiveengineering', 'mekanism', 'minecraft', 'thermal'],
    recipes: 31,
    ores: [],
    forms: [
      { form: 'plates', tags: ['forge:plates/copper'], items: ['create:copper_sheet', 'thermal:copper_plate', 'immersiveengineering:plate_copper'], main: 'create:copper_sheet' },
      { form: 'dusts', tags: ['forge:dusts/copper'], items: ['thermal:copper_dust', 'mekanism:dust_copper', 'immersiveengineering:dust_copper'], main: 'thermal:copper_dust' },
    ],
  },
  {
    name: 'silver',
    mods: ['immersiveengineering', 'thermal'],
    recipes: 9,
    ores: ['immersiveengineering:ore_silver'],
    forms: [
      { form: 'ingots', tags: ['forge:ingots/silver'], items: ['thermal:silver_ingot', 'immersiveengineering:ingot_silver'], main: 'thermal:silver_ingot' },
      { form: 'ores', tags: ['forge:ores/silver'], items: ['thermal:silver_ore', 'immersiveengineering:ore_silver'], main: 'thermal:silver_ore' },
    ],
  },
];

// ---------- добыча, руды, мобы

function entry(pool: number, e: number, name: string, weight: number, min = 1, max = 1, kind: LootEntry['kind'] = 'item'): LootEntry {
  return { pool, entry: e, kind, name, weight, min, max, player: false };
}

function lootOf(id: string, kind: string, rolls: [number, number][], entries: LootEntry[]): Loot {
  const drops = entries
    .filter((e) => e.kind === 'item')
    .map((e) => {
      const pool = entries.filter((x) => x.pool === e.pool);
      const total = pool.reduce((a, b) => a + b.weight, 0);
      const r = (rolls[e.pool][0] + rolls[e.pool][1]) / 2;
      return { item: e.name, chance: 1 - Math.pow(1 - e.weight / total, r), min: e.min, max: e.max, player: false };
    });
  return { id, kind, drops, entries, rolls, source: src(id) };
}

const LOOT: Loot[] = [
  lootOf('minecraft:chests/simple_dungeon', 'chest', [[1, 3], [1, 4]], [
    entry(0, 0, 'minecraft:saddle', 20),
    entry(0, 1, 'minecraft:golden_apple', 15),
    entry(0, 2, 'minecraft:name_tag', 20),
    entry(0, 3, '', 15, 1, 1, 'empty'),
    entry(1, 0, 'minecraft:iron_ingot', 10, 1, 4),
    entry(1, 1, 'minecraft:gold_ingot', 5, 1, 4),
    entry(1, 2, 'minecraft:bread', 20),
    entry(1, 3, 'minecraft:bone', 10, 1, 8),
    entry(1, 4, 'minecraft:gunpowder', 10, 1, 8),
    entry(1, 5, 'minecraft:string', 10, 1, 8),
  ]),
  lootOf('minecraft:entities/zombie', 'entity', [[1, 1], [1, 1]], [
    entry(0, 0, 'minecraft:rotten_flesh', 1, 0, 2),
    entry(1, 0, 'minecraft:iron_ingot', 1),
  ]),
  lootOf('minecraft:entities/skeleton', 'entity', [[1, 1], [1, 1]], [entry(0, 0, 'minecraft:bone', 1, 0, 2), entry(1, 0, 'minecraft:string', 1, 0, 2)]),
  lootOf('minecraft:blocks/diamond_ore', 'block', [[1, 1]], [entry(0, 0, 'minecraft:diamond', 1)]),
  lootOf('thermal:blocks/tin_ore', 'block', [[1, 1]], [entry(0, 0, 'thermal:raw_tin', 1)]),
  lootOf('mekanism:blocks/tin_ore', 'block', [[1, 1]], [entry(0, 0, 'mekanism:raw_tin', 1)]),
];

function ore(id: string, blocks: string[], perChunk: number, minY: number, maxY: number, size: number, shape = 'trapezoid', dimension = 'minecraft:overworld'): Ore {
  return { id, blocks, size, perChunk, minY, maxY, shape, dimension, biomes: dimension === 'minecraft:overworld' ? 54 : 5, known: true, source: src(id) };
}

const ORES: Ore[] = [
  ore('minecraft:ore_diamond', ['minecraft:diamond_ore'], 7, -64, 16, 4),
  ore('minecraft:ore_iron_upper', ['minecraft:iron_ore'], 90, 80, 319, 9),
  ore('minecraft:ore_iron_middle', ['minecraft:iron_ore'], 10, -24, 56, 9),
  ore('minecraft:ore_copper', ['minecraft:copper_ore'], 16, -16, 112, 10),
  ore('create:zinc_ore', ['create:zinc_ore'], 8, -63, 70, 12),
  ore('thermal:tin_ore', ['thermal:tin_ore'], 6, -20, 60, 9),
  ore('thermal:lead_ore', ['thermal:lead_ore'], 6, -60, 40, 8),
  ore('thermal:silver_ore', ['thermal:silver_ore'], 4, -60, 40, 8),
  ore('mekanism:ore_tin_small', ['mekanism:tin_ore'], 14, -20, 94, 4),
  ore('mekanism:ore_tin_large', ['mekanism:tin_ore'], 12, -60, 18, 9),
  ore('mekanism:ore_lead', ['mekanism:lead_ore'], 8, -24, 64, 9),
  ore('mekanism:ore_osmium_middle', ['mekanism:osmium_ore'], 9, -32, 56, 9),
  ore('immersiveengineering:ore_lead', ['immersiveengineering:ore_lead'], 0.5, -64, 36, 8, 'uniform'),
  ore('immersiveengineering:ore_silver', ['immersiveengineering:ore_silver'], 0.33, -64, 40, 9, 'uniform'),
];

function spawn(entity: string, category: string, weight: number, min: number, max: number, biomes: number, mod?: [number, string]): Spawn {
  const rules = [{ fileKind: 'biome' as const, file: 'minecraft:plains', category, weight, min, max }];
  if (mod) rules.push({ fileKind: 'biome', file: mod[1], category, weight: mod[0], min, max });
  return { entity, category, biomes, weightMin: Math.min(weight, mod?.[0] ?? weight), weightMax: Math.max(weight, mod?.[0] ?? weight), groupMin: min, groupMax: max, rules };
}

const SPAWNS: Spawn[] = [
  spawn('minecraft:zombie', 'monster', 95, 4, 4, 52, [5, 'minecraft:desert']),
  spawn('minecraft:skeleton', 'monster', 100, 4, 4, 51),
  spawn('minecraft:creeper', 'monster', 100, 4, 4, 51),
  spawn('minecraft:spider', 'monster', 100, 4, 4, 51),
  spawn('minecraft:enderman', 'monster', 10, 1, 4, 58),
  spawn('minecraft:cow', 'creature', 8, 4, 4, 20),
  spawn('minecraft:sheep', 'creature', 12, 4, 4, 21),
  spawn('minecraft:pig', 'creature', 10, 4, 4, 20),
];

const TRADES: Trade[] = [];

const ITEMS = [...new Set([...Object.keys(NAMES), ...RECIPES.flatMap((r) => r.outputs.map((o) => o.item))])].filter((i) => !/:(zombie|skeleton|creeper|spider|enderman|cow|sheep|pig)$/.test(i)).sort();
const TAGS: Record<string, string[]> = {
  'forge:ingots/iron': ['minecraft:iron_ingot'],
  'forge:ingots/copper': ['minecraft:copper_ingot'],
  'forge:ingots/tin': ['thermal:tin_ingot', 'mekanism:ingot_tin'],
  'forge:ingots/lead': ['thermal:lead_ingot', 'mekanism:ingot_lead', 'immersiveengineering:ingot_lead'],
  'forge:raw_materials/tin': ['thermal:raw_tin', 'mekanism:raw_tin'],
  'forge:rods/wooden': ['minecraft:stick'],
  'forge:plates/copper': ['create:copper_sheet', 'thermal:copper_plate', 'immersiveengineering:plate_copper'],
};

// ---------- «было → стало» по черновику (упрощённо, без чтения файлов)

const nm = (id: string) => NAMES[id] ?? id;

function changes(s: Spec): Change[] {
  const list: Change[] = [];
  for (const r of s.recipes) {
    list.push({
      area: 'recipe',
      id: `vorda_studio:${r.name}`,
      title: `${r.replaces ? 'Замена' : 'Новый рецепт'}: ${nm(r.result)}`,
      was: r.replaces ? `рецепт ${r.replaces}` : 'не было',
      now: `${r.count} × ${nm(r.result)}`,
      works: 'Forge 1.20.1 — все версии с датапаками',
      icon: r.result,
    });
  }
  for (const id of s.removed) {
    const r = RECIPES.find((x) => x.id === id);
    list.push({ area: 'remove', id, title: `Убрать рецепт: ${r ? nm(r.outputs[0].item) : id}`, was: `есть (${r?.source ?? 'мод'})`, now: 'нет', works: 'Forge 1.20.1 — рецепт заменяется пустым', icon: r?.outputs[0].item });
  }
  for (const u of s.unify) {
    list.push({ area: 'unify', id: u.material, title: `Один ${u.material}`, was: `${u.others.length + Object.keys(u.main).length} предметов из разных модов`, now: Object.values(u.main).map(nm).join(', '), works: 'Almost Unified: правка его настроек', icon: Object.values(u.main)[0] });
  }
  for (const l of s.loot) {
    const t = LOOT.find((x) => x.id === l.table);
    for (const e of l.entries) {
      const old = t?.entries.find((x) => x.pool === e.pool && x.entry === e.entry);
      if (!old || !t) continue;
      const before = t.drops.find((d) => d.item === old.name)?.chance ?? 0;
      const ws = t.entries.filter((x) => x.pool === e.pool).map((x) => (x === old ? (e.remove ? 0 : e.weight ?? x.weight) : x.weight));
      const total = ws.reduce((a, b) => a + b, 0);
      const r = (t.rolls[e.pool][0] + t.rolls[e.pool][1]) / 2;
      const w = e.remove ? 0 : e.weight ?? old.weight;
      const after = total ? 1 - Math.pow(1 - w / total, r) : 0;
      list.push({ area: 'loot', id: l.table, title: `${TITLES[`loot:${l.table}`] ?? l.table}: ${nm(old.name)}`, was: pct(before), now: e.remove ? 'убрано' : pct(after), works: 'Все версии с датапаками', icon: old.name });
    }
    for (const a of l.add) list.push({ area: 'loot', id: l.table, title: `${TITLES[`loot:${l.table}`] ?? l.table}: ${nm(a.item)}`, was: 'нет', now: `вес ${a.weight}, ${a.min}–${a.max} шт.`, works: 'Все версии с датапаками', icon: a.item });
  }
  for (const o of s.ores) {
    const x = ORES.find((y) => y.id === o.feature);
    if (!x) continue;
    list.push({
      area: 'ore',
      id: o.feature,
      title: nm(x.blocks[0]),
      was: `${x.perChunk} на чанк, Y ${x.minY}…${x.maxY}`,
      now: o.off ? 'не появляется' : `${o.perChunk ?? x.perChunk} на чанк, Y ${o.minY ?? x.minY}…${o.maxY ?? x.maxY}`,
      works: '1.18 и новее; только для новых чанков',
      icon: x.blocks[0],
    });
  }
  for (const sp of s.spawns) {
    const x = SPAWNS.find((y) => y.entity === sp.entity);
    if (!x) continue;
    list.push({
      area: 'spawn',
      id: sp.entity,
      title: nm(sp.entity),
      was: `вес ${x.weightMin === x.weightMax ? x.weightMax : `${x.weightMin}–${x.weightMax}`}, группа ${x.groupMin}–${x.groupMax}`,
      now: sp.off ? 'не появляется' : `вес ${sp.weight ?? x.weightMax}, группа ${sp.min ?? x.groupMin}–${sp.max ?? x.groupMax}`,
      works: '1.19 и новее (биомы и модификаторы Forge)',
      icon: `${sp.entity}_spawn_egg`,
    });
  }
  // характеристики — как stat_changes в ядре: числа для показа (с базой игрока)
  for (const e of s.stats ?? []) {
    const r = SNAP.find((x) => x.id === e.id);
    const key = Object.keys(PARAM).find((k) => r && PARAM[k](r) === e.param) ?? e.param;
    const base = BASE[key] ?? 0;
    const lbl: Record<string, string> = { damage: 'урон', speed: 'скорость атаки', armor: 'защита', toughness: 'твёрдость', knockback: 'сопр. отбрасыванию', durability: 'прочность' };
    const n = (x: number) => String(Math.round(x * 100) / 100).replace('.', ',');
    list.push({ area: 'stat', id: `${e.id} ${e.param}`, title: `${nm(e.id)}: ${lbl[key] ?? key}`, was: e.from == null ? '—' : n(e.from + base), now: n(e.to + base), works: '1.20.1 Fabric', icon: e.id });
  }
  return list;
}

function plannedFiles(s: Spec, target: string): PlannedFile[] {
  const files: PlannedFile[] = [];
  const root = target === 'kubejs' ? 'kubejs/data' : target === 'global' ? 'global_packs/required_data/vorda_studio/data' : 'saves/Новый мир/datapacks/vorda_studio/data';
  if (target === 'kubejs' && (s.recipes.length || s.removed.length)) {
    files.push({ path: 'kubejs/server_scripts/vorda_studio_recipes.js', status: 'new', bytes: 380 + 120 * (s.recipes.length + s.removed.length), preview: `// VORDA Студия: рецепты\nServerEvents.recipes(event => {\n${s.removed.map((r) => `  event.remove({ id: '${r}' })`).join('\n')}\n})` });
  } else {
    for (const r of s.recipes) files.push({ path: `${root}/vorda_studio/recipes/${r.name}.json`, status: 'new', bytes: 310, preview: JSON.stringify({ type: `minecraft:${r.kind === 'shaped' ? 'crafting_shaped' : r.kind}`, result: { item: r.result, count: r.count } }, null, 2) });
    for (const id of s.removed) {
      const [ns, p] = id.split(':');
      files.push({ path: `${root}/${ns}/recipes/${p}.json`, status: 'new', bytes: 210, preview: '{\n  "type": "minecraft:crafting_shapeless",\n  "ingredients": [{ "item": "minecraft:barrier" }],\n  "result": { "item": "minecraft:barrier" },\n  "vorda_studio": "removed",\n  "category": "misc",\n  "conditions": [{ "type": "forge:false" }]\n}' });
    }
  }
  for (const l of s.loot) {
    const [ns, p] = l.table.split(':');
    files.push({ path: `${root}/${ns}/loot_tables/${p}.json`, status: 'new', bytes: 2400, preview: '{ "type": "minecraft:chest", "pools": [ … ] }' });
  }
  for (const o of s.ores) {
    const [ns, p] = o.feature.split(':');
    files.push({ path: `${root}/${ns}/worldgen/placed_feature/${p}.json`, status: 'new', bytes: 420, preview: '{ "feature": "…", "placement": [ … ] }' });
  }
  if (s.unify.length || s.auPriorities.length) files.push({ path: 'config/almostunified/unify.json', status: 'changed', bytes: 1800, preview: '"priorityOverrides": { … }' });
  if (target !== 'kubejs' && files.some((f) => f.path.startsWith(root))) files.unshift({ path: root.replace(/\/data$/, '/pack.mcmeta'), status: 'new', bytes: 92, preview: '{\n  "pack": { "pack_format": 15, "description": "VORDA Студия" }\n}' });
  if ((s.stats ?? []).length) {
    const entries = s.stats.map((e) => ({ kind: e.kind, id: e.id, param: e.param, from: e.from, to: e.to }));
    files.push({ path: 'config/vorda/patches/studio.json', status: 'new', bytes: 120 + 110 * entries.length, preview: JSON.stringify({ schema: 1, source: 'VORDA Studio', minecraft: '1.20.1', loader: 'fabric', entries }, null, 2) });
    files.push({ path: 'mods/vorda-balance-1.20.1-fabric.jar', status: 'new', bytes: 31856, preview: '' });
  }
  return files;
}

// русские названия не-предметов (в лаунчере — studio_recipes/names.rs)
const TITLES: Record<string, string> = {
  'loot:minecraft:chests/simple_dungeon': 'Подземелье',
  'loot:minecraft:entities/zombie': 'Зомби',
  'loot:minecraft:entities/skeleton': 'Скелет',
  'loot:minecraft:blocks/diamond_ore': 'Алмазная руда',
  'loot:thermal:blocks/tin_ore': 'Оловянная руда',
  'loot:mekanism:blocks/tin_ore': 'Оловянная руда',
  'feature:minecraft:ore_iron_upper': 'Железная руда · верхние жилы',
  'feature:minecraft:ore_iron_middle': 'Железная руда · средние жилы',
  'feature:mekanism:ore_tin_small': 'Оловянная руда · мелкие',
  'feature:mekanism:ore_tin_large': 'Оловянная руда · крупные',
  'feature:mekanism:ore_osmium_middle': 'Осмиевая руда · средние жилы',
};

// «Характеристики» (превью): ванильные числа — как в таблице ядра; у Ice and Fire чисел предметов нет, есть конфиг
const STAT_MODS: StatMod[] = [
  { id: 'iceandfire', name: 'Ice and Fire', groups: { weapon: 1, tool: 2, armor: 1 }, statSettings: 4, settings: 7 },
  { id: 'farmersdelight', name: "Farmer's Delight", groups: { weapon: 1 }, statSettings: 1, settings: 9 },
  { id: 'minecraft', name: 'Minecraft', groups: { weapon: 3, tool: 2, armor: 2 }, statSettings: 0, settings: 0 },
];
const vi = (id: string, group: StatItem['group'], stats: Record<string, number>, vs: Record<string, number> = {}): StatItem => ({ kind: 'item', id, group, stats, vs, src: 'vanilla' });
const mi = (id: string, group: StatItem['group']): StatItem => ({ kind: 'item', id, group, stats: {}, vs: {}, src: '' });
const STAT_ITEMS: StatItem[] = [
  vi('minecraft:wooden_sword', 'weapon', { damage: 4, speed: 1.6, durability: 59 }, { durability: 0.24 }),
  vi('minecraft:diamond_sword', 'weapon', { damage: 7, speed: 1.6, durability: 1561 }, { durability: 6.24 }),
  vi('minecraft:netherite_sword', 'weapon', { damage: 8, speed: 1.6, durability: 2031 }, { durability: 8.12 }),
  vi('minecraft:iron_pickaxe', 'tool', { damage: 4, speed: 1.2, durability: 250, mining: 6 }),
  vi('minecraft:golden_pickaxe', 'tool', { damage: 2, speed: 1.2, durability: 32, mining: 12 }, { durability: 0.13, mining: 2 }),
  vi('minecraft:iron_chestplate', 'armor', { armor: 6, toughness: 0, durability: 240 }),
  vi('minecraft:netherite_chestplate', 'armor', { armor: 8, toughness: 3, durability: 592, knockback: 0.1 }),
  mi('iceandfire:dragonsteel_fire_sword', 'weapon'),
  mi('iceandfire:dragonsteel_fire_pickaxe', 'tool'),
  mi('iceandfire:dragonsteel_fire_shovel', 'tool'),
  mi('iceandfire:dragonsteel_fire_leggings', 'armor'),
  mi('farmersdelight:iron_knife', 'weapon'),
];
const cfgRow = (mod: string, file: string, key: string, value: number | boolean, stat: string, comment: string, range: StatSetting['range'] = null, worldRaw?: string): StatSetting => ({
  kind: 'config', mod, file, key, value: worldRaw ? Number(worldRaw) : value, int: Number.isInteger(value), range, comment, stat,
  places: [{ scope: 'config', world: '', rel: `config/${file}`, raw: String(value) }, ...(worldRaw ? [{ scope: 'world' as const, world: 'Новый мир', rel: `saves/Новый мир/serverconfig/${file}`, raw: worldRaw }] : [])],
  differs: !!worldRaw && worldRaw !== String(value),
});
const STAT_SETTINGS: StatSetting[] = [
  cfgRow('iceandfire', 'iceandfire-common.toml', 'armors.dragonsteelBaseDamage', 25, 'damage', 'Base damage for dragonsteel weapons.', [0, 10000]),
  cfgRow('iceandfire', 'iceandfire-common.toml', 'armors.dragonsteelBaseArmor', 12, 'armor', 'Base armor for dragonsteel armor pieces.', [0, 10000]),
  cfgRow('iceandfire', 'iceandfire-common.toml', 'armors.dragonsteelBaseDurability', 8000, 'durability', 'Base durability for dragonsteel items.', [0, 10000]),
  cfgRow('iceandfire', 'iceandfire-common.toml', 'dragon.dragonAttackDamage', 17, 'damage', 'Dragon attack damage multiplier.', [0, 10000], '20.0'),
  cfgRow('iceandfire', 'iceandfire-common.toml', 'dragon.generateDragonCaves', true, '', 'Whether to generate dragon caves.'),
  cfgRow('iceandfire', 'iceandfire-common.toml', 'dragon.dragonGriefing', 0, '', 'Dragon griefing - 2 is no griefing, 1 is breaking weak blocks, 0 is default', [0, 2]),
  cfgRow('iceandfire', 'iceandfire-common.toml', 'dragon.dragonFlightSpeedMod', 1, '', 'Change this to slow down or speed up dragon flight.', [0.0001, 2]),
  cfgRow('farmersdelight', 'farmersdelight-common.toml', 'farming.richSoilBoostChance', 0.2, 'chance', 'The chance (in decimal percentage) of Rich Soil providing a bone meal boost to a crop planted on it.', [0, 1]),
  cfgRow('farmersdelight', 'farmersdelight-common.toml', 'settings.enableFarmerFDTrades', true, '', 'If enabled, Novice and Apprentice Farmer villagers will have a chance to buy crops from this mod.'),
];

// Снимок агента (превью): ваниль и Farmer's Delight — настоящие числа снимка Мельницы (08.12), Ice and Fire — по его
// конфигу (в сборке-примере его нет). Поля — сырые модификаторы, как в снимке: урон/скорость без базы игрока (1 и 4).
type Raw = { id: string; group: StatItem['group']; dmg?: number; spd?: number; slot?: string; armor?: number; tough?: number; kb?: number; dur?: number; mining?: number };
const SNAP: Raw[] = [
  { id: 'minecraft:wooden_sword', group: 'weapon', dmg: 3, spd: -2.4, dur: 59 },
  { id: 'minecraft:diamond_sword', group: 'weapon', dmg: 6, spd: -2.4, dur: 1561 },
  { id: 'minecraft:netherite_sword', group: 'weapon', dmg: 7, spd: -2.4, dur: 2031 },
  { id: 'minecraft:iron_pickaxe', group: 'tool', dmg: 3, spd: -2.8, dur: 250, mining: 6 },
  { id: 'minecraft:golden_pickaxe', group: 'tool', dmg: 1, spd: -2.8, dur: 32, mining: 12 },
  { id: 'minecraft:iron_chestplate', group: 'armor', slot: 'chest', armor: 6, tough: 0, dur: 240 },
  { id: 'minecraft:netherite_chestplate', group: 'armor', slot: 'chest', armor: 8, tough: 3, kb: 0.1, dur: 592 },
  { id: 'farmersdelight:iron_knife', group: 'weapon', dmg: 2.5, spd: -2, dur: 250 },
  { id: 'farmersdelight:skillet', group: 'weapon', dmg: 7, spd: -3.1, dur: 250 },
  { id: 'iceandfire:dragonsteel_fire_sword', group: 'weapon', dmg: 25, spd: -2.4, dur: 8000 },
  { id: 'iceandfire:dragonsteel_fire_pickaxe', group: 'tool', dmg: 23, spd: -2.8, dur: 8000, mining: 10 },
  { id: 'iceandfire:dragonsteel_fire_shovel', group: 'tool', dmg: 23.5, spd: -3, dur: 8000, mining: 10 },
  { id: 'iceandfire:dragonsteel_fire_leggings', group: 'armor', slot: 'legs', armor: 9, tough: 6, dur: 8000 },
];
const PARAM: Record<string, (r: Raw) => string> = {
  damage: () => 'attr:minecraft:generic.attack_damage@mainhand',
  speed: () => 'attr:minecraft:generic.attack_speed@mainhand',
  armor: (r) => `attr:minecraft:generic.armor@${r.slot}`,
  toughness: (r) => `attr:minecraft:generic.armor_toughness@${r.slot}`,
  knockback: (r) => `attr:minecraft:generic.knockback_resistance@${r.slot}`,
  durability: () => 'max_damage',
};
const BASE: Record<string, number> = { damage: 1, speed: 4 };
/** Предмет из снимка с учётом применённого патча (как парсер ядра: stats — для показа, edit.from — без патча) */
function fromSnap(r: Raw, patch: StatEdit[]): StatItem {
  const raw: Record<string, number | undefined> = { damage: r.dmg, speed: r.spd, armor: r.armor, toughness: r.tough, knockback: r.kb, durability: r.dur };
  const it: StatItem = { kind: 'item', id: r.id, group: r.group, stats: {}, vs: {}, src: 'snapshot', edit: {}, was: {} };
  for (const [k, v] of Object.entries(raw)) {
    if (v == null) continue;
    const param = PARAM[k](r);
    const base = BASE[k] ?? 0;
    const p = patch.find((e) => e.id === r.id && e.param === param);
    const now = p ? p.to : v;
    it.stats[k] = Math.round((now + base) * 1000) / 1000;
    if (p) it.was![k] = Math.round((v + base) * 1000) / 1000;
    it.edit![k] = { param, from: v, base };
  }
  if (r.mining != null) it.stats.mining = r.mining;
  return it;
}

function page<T>(all: T[], q: Query, ids: (t: T) => string[], titles: (t: T) => [string, string, string?][] = () => []): Page<T> {
  const offset = q.offset ?? 0;
  const limit = q.limit || 60;
  const rows = all.slice(offset, offset + limit);
  const names: Record<string, string> = {};
  const t: Record<string, string> = {};
  for (const r of rows) {
    for (const i of ids(r)) if (NAMES[i]) names[i] = NAMES[i];
    for (const [kind, id, fallback] of titles(r)) t[`${kind}:${id}`] = TITLES[`${kind}:${id}`] ?? fallback ?? NAMES[id] ?? id;
  }
  return { total: all.length, rows, names, titles: t };
}

let iconCalls = 0;
/** Как в ядре на большой сборке: первые опросы обзора — ход чтения (с частичным списком), потом всё */
const READ_TOTAL = 213;
const READ_NAMES = ['Minecraft', 'Create', 'Thermal Expansion', 'Mekanism', 'BetterEnd', "Farmer's Delight", 'Immersive Engineering', 'KubeJS'];
let readPolls = 0;

const has = (text: string, ...xs: string[]) => !text || xs.some((x) => x.toLowerCase().includes(text));

export function createMock() {
  let draft: Spec = emptySpec();
  let applied: Spec = emptySpec();
  let appliedAt = '';
  let canUndo = false;
  // снимок агента: запуск ≈4 с в превью; числа предметов — с патчем, каким он был на момент снимка
  let snapAt = '';
  let snapRun = 0;
  let snapStale = false;
  let snapPatch: StatEdit[] = [];
  const snapRow = (): StatSnap => {
    if (snapRun && Date.now() - snapRun >= 4000) {
      snapRun = 0;
      snapAt = new Date().toISOString();
      snapStale = false;
      snapPatch = structuredClone(applied.stats ?? []);
    }
    const patches: StatPatchState[] = snapPatch.map((e, index) => ({ file: 'studio.json', index, kind: e.kind, id: e.id, param: e.param, from: e.from ?? undefined, to: e.to, now: e.from ?? undefined, state: 'applied' }));
    if (snapRun) return { state: 'running', elapsedMs: Date.now() - snapRun, patches: [] };
    if (!snapAt) return { state: 'none', patches: [] };
    return { state: snapStale ? 'stale' : 'ready', at: snapAt, ms: 16400, items: 1453, agentInPack: snapPatch.length ? 'vorda-balance-1.20.1-fabric.jar' : null, patches, applied: (applied.stats ?? []).length, draft: (draft.stats ?? []).length };
  };
  const wait = <T>(v: T, ms = 120) => new Promise<T>((r) => setTimeout(() => r(structuredClone(v)), ms));
  const target = (s: Spec) => (s.target === 'auto' ? 'kubejs' : s.target);

  return {
    overview: async (_slug: string): Promise<Overview> => {
      const done = Math.min(READ_TOTAL, readPolls++ * 27);
      const loading = done < READ_TOTAL ? { done, total: READ_TOTAL, current: READ_NAMES[readPolls % READ_NAMES.length], cached: 0, ms: readPolls * 350, partial: done >= 54 } : undefined;
      const part = (n: number) => (loading ? (loading.partial ? Math.round((n * done) / READ_TOTAL) : 0) : n);
      return wait(
        {
          minecraft: '1.20.1',
          loader: 'forge',
          fmt: { minecraft: '1.20.1', recipeDir: 'recipes', lootDir: 'loot_tables', itemTagsDir: 'tags/items', datapacks: true, resultId: false, plainIngredients: false, ores: true, spawns: true, trades: false },
          counts: { recipes: part(8214), loot: part(1902), tags: part(3381), ores: part(46), spawns: part(61), trades: 0, items: part(6420), mods: 212 },
          readMs: 3140,
          read: { ms: 3140, roots: READ_TOTAL, cached: 0, extractMs: 2650, buildMs: 490, threads: 3 },
          loading,
          skipped: 2,
          targets: { worlds: ['Новый мир', 'Испытания'], global: null, kubejs: 'kubejs-forge 2001.6.5', recommended: 'kubejs' },
          au: { file: 'config/almostunified/unify.json', modPriorities: ['minecraft', 'create', 'thermal', 'mekanism', 'immersiveengineering'], priorityOverrides: {} },
          create: true,
          conflicts: loading ? [] : CONFLICTS,
          materials: loading ? [] : MATERIALS,
          names: NAMES,
          mods: Object.keys(JAR).map((k) => [k, k === 'immersiveengineering' ? 'Immersive Engineering' : k === 'almostunified' ? 'Almost Unified' : k === 'kubejs' ? 'KubeJS' : k.charAt(0).toUpperCase() + k.slice(1)] as [string, string]),
          applied,
          appliedTarget: applied.target === 'auto' ? '' : applied.target,
          appliedAt,
          draft,
          changes: loading ? [] : changes(draft),
          canUndo,
        },
        loading ? 60 : 420,
      );
    },
    query: async (_slug: string, q: Query): Promise<Page<unknown>> => {
      const text = (q.text ?? '').trim().toLowerCase();
      const f = q.filter ?? '';
      switch (q.what) {
        case 'stop':
          return wait(page([], q, () => []));
        case 'recipes':
          return wait(page(RECIPES.filter((r) => (!f || r.id.split(':')[0] === f || r.group === f) && has(text, r.id, ...r.outputs.map((o) => o.item), ...r.outputs.map((o) => nm(o.item)))), q, (r) => [...r.outputs.map((o) => o.item), ...r.inputs.flatMap((i) => i.options), r.station ?? '']));
        case 'loot':
          return wait(page(LOOT.filter((l) => (!f || l.kind === f) && has(text, l.id, TITLES[`loot:${l.id}`] ?? '', ...l.drops.map((d) => nm(d.item)))), q, (l) => l.drops.map((d) => d.item), (l) => [['loot', l.id]]));
        case 'ores':
          return wait(page(ORES.filter((o) => (!f || o.dimension === f) && has(text, o.id, ...o.blocks.map(nm))), q, (o) => o.blocks, (o) => [['feature', o.id, nm(o.blocks[0] ?? o.id)]]));
        case 'spawns':
          return wait(page(SPAWNS.filter((s) => (!f || s.category === f) && has(text, s.entity, nm(s.entity))), q, (s) => [`${s.entity}_spawn_egg`], (s) => [['entity', s.entity]]));
        case 'trades':
          return wait(page(TRADES, q, () => []));
        // «Характеристики»: у модовых предметов чисел нет (как в ядре без снимка), у ванили — таблица, у мода — конфиг
        case 'statmods':
          return wait(page(STAT_MODS.filter((m) => has(text, m.id, m.name)), q, () => []));
        case 'statsnap':
          if (q.text === 'run' && !snapRun) snapRun = Date.now();
          return wait(page<unknown>([snapRow()], q, () => []), 60);
        case 'statpool': {
          if (!snapAt) return wait(page<unknown>([], q, () => []));
          const pool: Record<string, StatPool> = {};
          for (const it of SNAP.map((r) => fromSnap(r, snapPatch)))
            for (const [k, v] of Object.entries(it.stats)) (pool[`${it.group}|${k}`] ??= { group: it.group, stat: k, values: [] }).values.push(v);
          // в настоящей сборке предметов больше: добираем ровным рядом, чтобы место «из N» было похоже на правду
          for (const p of Object.values(pool)) p.values.sort((a, b) => b - a);
          return wait(page<unknown>(Object.values(pool), { ...q, limit: 300 }, () => []));
        }
        case 'stats': {
          const items = (snapAt ? SNAP.map((r) => fromSnap(r, snapPatch)) : STAT_ITEMS).filter((i) => i.id.split(':')[0] === f && has(text, i.id, nm(i.id)));
          const cfg = STAT_SETTINGS.filter((s) => s.mod === f && has(text, s.key, s.file));
          return wait(page<unknown>([...items, ...cfg], { ...q, limit: 3000 }, (r) => ((r as { kind: string; id?: string }).kind === 'item' ? [(r as { id: string }).id] : [])));
        }
        case 'items': {
          const items: ItemRow[] = ITEMS.filter((i) => (!f || i.split(':')[0] === f) && has(text, i, nm(i))).map((id) => ({ id, tagSize: 0, items: [] }));
          if (text.length >= 2) for (const [t, xs] of Object.entries(TAGS)) if (t.includes(text.replace(/^#/, ''))) items.push({ id: `#${t}`, tagSize: xs.length, items: xs });
          return wait(page(items, q, (r) => [r.id, ...r.items]));
        }
      }
    },
    icons: async (_slug: string, ids: string[]): Promise<Record<string, string>> => {
      // как в ядре: первая пачка дольше (чтение JAR), дальше — из кэша; у пары предметов иконки правда нет
      const o: Record<string, string> = {};
      for (const id of ids) {
        if (id.startsWith('#')) {
          const first = TAGS[id.slice(1)]?.[0];
          if (first) o[id] = svgIcon(first);
        } else if (!/mug|skillet_cooking|iceandfire:(?!dragonsteel_fire_(ingot|sword))/.test(id)) o[id] = svgIcon(id);
      }
      return wait(o, iconCalls++ < 2 ? 900 : 80);
    },
    draft: async (_slug: string, spec: Spec): Promise<DraftReport> => {
      draft = normalize(spec);
      const removedOrReplaced = new Set([...draft.removed, ...draft.recipes.map((r) => r.replaces).filter(Boolean)]);
      const own = draft.recipes.filter((r) => r.kind === 'shaped' && r.pattern.join('|') === '###|###|###' && r.key['#'] === '#forge:ingots/tin');
      const conflicts: Conflict[] = own.length && !removedOrReplaced.has('thermal:storage/tin_block')
        ? [{ key: 'shaped 3×3', group: 'shaped', recipes: [`vorda_studio:${own[0].name}`, 'thermal:storage/tin_block'], outputs: [own[0].result, 'thermal:tin_block'], sources: ['VORDA Студия', JAR.thermal] }]
        : [];
      const t = target(draft);
      const warnings = draft.ores.length || draft.spawns.length ? ['Руды и мобы меняются только в новых чанках — уже открытая карта останется прежней.'] : [];
      return wait({ changes: changes(draft), conflicts, warnings, error: null, target: t, files: plannedFiles(draft, t) }, 160);
    },
    apply: async (_slug: string, spec: Spec): Promise<ApplyReport> => {
      if (JSON.stringify(normalize(spec).stats) !== JSON.stringify(applied.stats)) snapStale = true;
      applied = normalize(spec);
      draft = applied;
      appliedAt = new Date().toISOString();
      canUndo = true;
      const t = target(applied);
      return wait({ target: t, written: plannedFiles(applied, t).map((f) => f.path), removed: [], snapshotId: 'mock-' + Date.now(), warnings: [] }, 600);
    },
    undo: async (_slug: string): Promise<string[]> => {
      if ((applied.stats ?? []).length) snapStale = true;
      const t = target(applied);
      const files = plannedFiles(applied, t).map((f) => f.path);
      applied = emptySpec();
      draft = emptySpec();
      canUndo = false;
      appliedAt = '';
      return wait(files, 400);
    },
  };
}
