// Браузерный мок Genesis: «демо-архитектор» без сайта. По ключевым словам идеи выбирает сценарий, задаёт 2–3 вопроса
// карточками и собирает правдоподобный проект Genesis 2.0 (существа с моделями и анимациями, NPC с диалогом,
// катсцены, звуки синтезом, атмосфера хоррора). В установщик не попадает (vite.config.ts → stubMocks).
// Настоящий архитектор — site/lib/genesis.mjs (модель + база Genesis + валидатор).
import type * as G from '../genesis/types';
import { GENESIS_OFFLINE } from '../genesis/types';
import { buildCreature } from '../genesis/model.mjs';

type Handlers = { [K in keyof G.GenesisCommands]: (a: G.GenesisCommands[K][0]) => Promise<G.GenesisCommands[K][1]> };
type Scenario = 'horror' | 'boss' | 'metal' | 'weapon' | 'village' | 'pet';

const wait = (ms: number) => new Promise((r) => setTimeout(r, ms));
const KEY = 'vorda.mock.genesis';
interface Store { used: number; week: string; projects: Record<string, { p: G.Project; status: G.ProjectCard['status']; at: string }> }
const week = () => { const d = new Date(); const j = new Date(d.getFullYear(), 0, 1); return d.getFullYear() + '-W' + Math.ceil(((+d - +j) / 864e5 + j.getDay() + 1) / 7); };
function load(): Store {
  try {
    const s = JSON.parse(localStorage.getItem(KEY) || 'null') as Store | null;
    if (s && s.week === week()) return s;
    return { used: 0, week: week(), projects: s?.projects ?? {} };
  } catch {
    return { used: 0, week: week(), projects: {} };
  }
}
const save = (s: Store) => { try { localStorage.setItem(KEY, JSON.stringify(s)); } catch { /* приватный режим */ } };
const PLUS = false;
function quota(): G.Quota {
  const s = load(), free = PLUS ? 14 : 7;
  const d = new Date(); d.setDate(d.getDate() + ((8 - d.getDay()) % 7 || 7)); d.setHours(0, 0, 0, 0);
  // в демо лимит не мешает показу: «потратить» можно, но счёт сбрасывается кнопкой в каталоге разработчика
  return { used: s.used, free, plus: PLUS, base: 7, plusFree: 14, left: Math.max(0, free - s.used), price: 25, vords: 140, resetsAt: d.toISOString() };
}

// ---------- сценарии ----------
const RX: [Scenario, RegExp][] = [
  ['horror', /хорр|страш|ужас|жут|крик|тьм|призрак|кошмар|скример|преслед|ходит за|shadow|horror/i],
  ['boss', /босс|дракон|титан|повелител|змей|boss|dragon/i],
  ['village', /npc|нпс|деревн|торгов|алхим|жител|диалог|зель|квест/i],
  // «кот» — не внутри «который»: «Меч, который бьёт молнией» уходил в сценарий питомца
  ['pet', /питом|зверь|компаньон|приручи|лис|волк|пёс|пес|(?<![а-яё])кот(?!ор)|pet/i],
  ['metal', /металл|руд|слит|брон|комплект|набор|инструмент|ore|armor/i],
  ['weapon', /меч|молни|клинок|топор|оружи|катан|кинжал|лук|sword/i],
];
export const scenarioOf = (idea: string): Scenario => RX.find(([, r]) => r.test(idea))?.[0] ?? 'weapon';

const Q: Record<Scenario, G.Question[]> = {
  horror: [
    { id: 'fear', text: 'Насколько страшно должно быть?', choices: [
      { id: 'uneasy', label: 'Тревожно', hint: 'Шорохи, тени, шаги за спиной', icon: 'eye', color: '#8a7a9a' },
      { id: 'scary', label: 'Страшно', hint: 'Существо преследует и пугает', icon: 'skull', color: '#c0303a' },
      { id: 'nightmare', label: 'Кошмар', hint: 'Скримеры, босс, катсцены', icon: 'totem', color: '#ff2a3a' },
    ] },
    { id: 'where', text: 'Где живёт ужас?', choices: [
      { id: 'caves', label: 'Пещеры и глубины', hint: 'Ниже нуля, в полной тьме', icon: 'raw', color: '#4a4a52' },
      { id: 'forest', label: 'Ночной лес', hint: 'Появляется после заката', icon: 'fruit', color: '#2f5a3a' },
      { id: 'mine', label: 'Заброшенные шахты', hint: 'Рельсы, паутина, сундуки', icon: 'pickaxe', color: '#7a5232' },
      { id: 'everywhere', label: 'Везде, когда темно', hint: 'Любой биом без света', icon: 'eye', color: '#20121a' },
    ] },
    { id: 'escape', text: 'Как от него спастись?', choices: [
      { id: 'light', label: 'Свет отпугивает', hint: 'Фонари и свечи — защита', icon: 'orb', color: '#ffd36b' },
      { id: 'weapon', label: 'Особое оружие', hint: 'Серебряный серп из соли', icon: 'scythe', color: '#c8ccd6' },
      { id: 'run', label: 'Только бежать', hint: 'Его нельзя убить обычным оружием', icon: 'boots', color: '#6e5a47' },
    ] },
  ],
  boss: [
    { id: 'kind', text: 'Каким будет босс?', choices: [
      { id: 'drake', label: 'Крылатый змей', hint: 'Летает, дышит пламенем', icon: 'egg', color: '#d0603a' },
      { id: 'golem', label: 'Каменный титан', hint: 'Медленный, бьёт по площади', icon: 'block', color: '#8a8f98' },
      { id: 'wraith', label: 'Призрак-владыка', hint: 'Телепорты и призыв', icon: 'skull', color: '#9b7bff' },
    ] },
    { id: 'power', text: 'Насколько он силён?', choices: [
      { id: 'mid', label: 'Как Иссушитель', hint: 'Для набора из алмаза', icon: 'sword', color: '#9cd3ff' },
      { id: 'hard', label: 'Сильнее', hint: 'Нужен незерит и друзья', icon: 'sword', color: '#6be0c4' },
      { id: 'epic', label: 'Легенда', hint: 'Три фазы, для компании', icon: 'totem', color: '#b79cff' },
    ] },
  ],
  metal: [
    { id: 'theme', text: 'Какой это металл?', choices: [
      { id: 'frost', label: 'Ледяной', hint: 'Замедляет врагов', icon: 'ingot', color: '#9cd3ff' },
      { id: 'ember', label: 'Огненный', hint: 'Поджигает при ударе', icon: 'ingot', color: '#f2703c' },
      { id: 'void', label: 'Пустотный', hint: 'Вытягивает жизнь', icon: 'ingot', color: '#7a5bd0' },
    ] },
    { id: 'tier', text: 'Где в прогрессии?', choices: [
      { id: 'iron', label: 'Чуть лучше железа', hint: 'Тир 2 — ранняя игра', icon: 'pickaxe', color: '#c8ccd6' },
      { id: 'diamond', label: 'Как алмаз', hint: 'Тир 3 — середина', icon: 'gem', color: '#6be0c4' },
      { id: 'beyond', label: 'После незерита', hint: 'Тир 5 — финал, кузнечный стол', icon: 'shard', color: '#b79cff' },
    ] },
  ],
  weapon: [
    { id: 'power', text: 'Насколько сильным сделать?', choices: [
      { id: 'diamond', label: 'Как алмазный', hint: 'Честно для выживания', icon: 'sword', color: '#6be0c4' },
      { id: 'netherite', label: 'Как незеритовый', hint: 'Улучшение на кузнечном столе', icon: 'sword', color: '#5a4a5a' },
      { id: 'legend', label: 'Легендарный', hint: 'Сильнее, но с перезарядкой', icon: 'sword', color: '#b79cff' },
    ] },
    { id: 'feel', text: 'Какой у него характер?', choices: [
      { id: 'storm', label: 'Буря', hint: 'Молния и искры', icon: 'orb', color: '#9cd3ff' },
      { id: 'blood', label: 'Кровь', hint: 'Вытягивает жизнь', icon: 'gem', color: '#d84a4a' },
      { id: 'frost', label: 'Иней', hint: 'Замораживает', icon: 'shard', color: '#c9f0ff' },
    ] },
  ],
  village: [
    { id: 'who', text: 'Кто будет жить в деревне?', choices: [
      { id: 'alchemist', label: 'Алхимики', hint: 'Зелья и обмены', icon: 'potion', color: '#6be0c4' },
      { id: 'smith', label: 'Кузнецы', hint: 'Оружие и починка', icon: 'hammer', color: '#f2a36c' },
      { id: 'monks', label: 'Отшельники', hint: 'Квесты и загадки', icon: 'scroll', color: '#e0c050' },
    ] },
    { id: 'quest', text: 'Нужна история?', choices: [
      { id: 'yes', label: 'Да, с квестом', hint: 'Диалоги и катсцена', icon: 'scroll', color: '#ffd36b' },
      { id: 'trade', label: 'Только торговля', hint: 'Быстро и просто', icon: 'gem', color: '#6be0c4' },
    ] },
  ],
  pet: [
    { id: 'animal', text: 'Какой зверь?', choices: [
      { id: 'fox', label: 'Тлеющий лис', hint: 'Светится в темноте', icon: 'egg', color: '#f2703c' },
      { id: 'wolf', label: 'Лунный волк', hint: 'Сильный защитник', icon: 'egg', color: '#9cd3ff' },
      { id: 'owl', label: 'Сова-разведчик', hint: 'Летает, находит руду', icon: 'egg', color: '#c8a070' },
    ] },
    { id: 'help', text: 'Чем помогает?', choices: [
      { id: 'fight', label: 'Дерётся рядом', hint: 'Атакует врагов', icon: 'sword', color: '#d84a4a' },
      { id: 'find', label: 'Ищет сокровища', hint: 'Подсвечивает руду', icon: 'gem', color: '#6be0c4' },
      { id: 'carry', label: 'Носит вещи', hint: 'Свой рюкзак на 9 слотов', icon: 'chestplate', color: '#7a5232' },
    ] },
  ],
};

const SAY_Q: Record<Scenario, string[]> = {
  horror: ['Сделаем по-настоящему жутко: существо, звуки и сцены, от которых хочется включить свет. Пара вопросов.', 'Понял. Теперь — где ему жить.', 'Последнее: должен ли у игрока быть шанс?'],
  boss: ['Босс с фазами, полосой здоровья и сценой появления. Какой он?', 'Хорошо. Под какой уровень снаряжения?'],
  metal: ['Новый металл: руда, слиток, инструменты и броня с бонусом комплекта. Уточню характер.', 'И где он в прогрессии?'],
  weapon: ['Соберу оружие с особенностью, частицами и звуком. Насколько сильным его делать?', 'И какой у него характер?'],
  village: ['Деревня с NPC, диалогами и своими предметами. Кто там живёт?', 'Нужна ли история?'],
  pet: ['Свой зверь-компаньон с моделью и анимациями. Какой он?', 'И чем он помогает?'],
};

// ---------- сборка проектов ----------
const nm = (ru: string, en?: string): G.Name => ({ ru, ...(en ? { en } : {}) });
const model = (template: string, primary: string, secondary: string, accent: string, eyes: string, features: string[], scale = 1): G.CreatureModel => ({ template, colors: { primary, secondary, accent, eyes }, features, scale });
function withModel<T extends { model: G.CreatureModel; geometry?: unknown; animations?: unknown }>(c: T, boss = false): T {
  const b = buildCreature({ template: c.model.template, colors: c.model.colors, features: c.model.features, boss });
  return { ...c, geometry: b.geometry, animations: b.animations };
}
const ans = (a: G.Answer[], id: string) => a.find((x) => x.question === id)?.choice ?? '';

function horror(a: G.Answer[]): G.Project {
  const fear = ans(a, 'fear') || 'scary', where = ans(a, 'where') || 'caves', escape = ans(a, 'escape') || 'light';
  const nightmare = fear === 'nightmare';
  const spawn = { caves: { biomes: ['#caves'], light: 0, time: 'any' as const }, forest: { biomes: ['minecraft:dark_forest', 'minecraft:forest'], light: 4, time: 'night' as const }, mine: { biomes: ['#caves'], light: 2, time: 'any' as const }, everywhere: { biomes: ['#overworld'], light: 0, time: 'night' as const } }[where] ?? { biomes: ['#caves'], light: 0, time: 'any' as const };
  const p: G.Project = {
    format: 'vorda.genesis/2.0', id: 'hollow_whisper', name: 'Тот, кто шепчет', genre: 'horror', revision: 1, minecraft: '1.21.1', loader: 'fabric', profile: 'single',
    description: where === 'forest' ? 'Ночной лес больше не тихий: между деревьями ходит высокий бледный силуэт. Он замирает, когда на него смотрят.' : 'В глубине кто-то шепчет твоё имя. Высокий бледный силуэт замирает, когда на него смотрят, и подходит ближе, когда отворачиваешься.',
    creatures: [
      withModel({ id: 'whisperer', name: nm('Шептун', 'Whisperer'), role: 'hostile', health: 40, damage: 7, speed: 0.32, armor: 2,
        model: model('stalker', '#d8d2c8', '#1a1418', '#3a2a2e', '#f4f2ee', ['glow_eyes', 'long_arms']),
        behavior: { ai: 'stalker', stalks: true, vanishWhenSeen: fear !== 'uneasy', avoidsLight: escape === 'light' },
        spawn: { ...spawn, group: [1, 1], weight: fear === 'uneasy' ? 4 : 10, dimension: 'overworld' },
        drops: [{ item: 'whisper_eye', min: 0, max: 1, chance: 0.4 }], sounds: { ambient: 'whisper', hurt: 'screech', death: 'screech', attack: 'growl' },
        lore: 'Подходит, только когда ты не смотришь. Свет режет ему глаза.' }),
      withModel({ id: 'crawler', name: nm('Ползучая тень', 'Shade Crawler'), role: 'hostile', health: 16, damage: 4, speed: 0.36,
        model: model('arachnid', '#141016', '#26202a', '#5a1a22', '#ff3b3b', ['extra_eyes', 'spikes']),
        behavior: { ai: 'melee', avoidsLight: true }, spawn: { ...spawn, group: [2, 4], weight: 14, dimension: 'overworld' },
        drops: [{ item: 'shadow_silk', min: 0, max: 2 }], sounds: { ambient: 'creak', hurt: 'screech', death: 'creak', attack: 'growl' } }),
    ],
    npcs: [
      withModel({ id: 'last_miner', name: nm('Последний шахтёр', 'Last Miner'), title: 'Он видел Шептуна и выжил',
        model: model('humanoid', '#4a3b2f', '#c8a070', '#ffd36b', '#2a2a2a', ['hood', 'beard', 'staff']),
        dialog: { start: 'n1', nodes: {
          n1: { text: 'Тише… Ты слышал? Это не ветер. Это он зовёт.', mood: 'scared', choices: [{ text: 'Кто «он»?', next: 'n2' }, { text: 'Мне не страшно.', next: 'n3' }] },
          n2: { text: 'Шептун. Высокий, бледный. Пока смотришь — стоит. Отвернёшься — он уже рядом.', mood: 'scared', choices: [{ text: 'Как его остановить?', next: 'n4' }, { text: 'Я ухожу.', action: { type: 'end' } }] },
          n3: { text: 'Все так говорили. Возьми хотя бы свечу. Свет — единственное, чего он боится.', mood: 'calm', choices: [{ text: 'Спасибо.', action: { type: 'give', ref: 'tallow_candle', count: 4 } }] },
          n4: { text: escape === 'weapon' ? 'Соль и серебро. Принеси мне 8 солевых камней — выкую серп.' : 'Свет. Ставь свечи, держи фонарь. И никогда не смотри в темноту слишком долго.', mood: 'mystery', choices: [{ text: escape === 'weapon' ? 'Договорились.' : 'Запомню.', action: escape === 'weapon' ? { type: 'quest', ref: 'salt_quest' } : { type: 'give', ref: 'salt_charm', count: 1 } }] },
        } }, home: 'mineshaft' }),
    ],
    items: [
      { id: 'whisper_eye', name: nm('Глаз шептуна'), kind: 'trophy', rarity: 'rare', lore: ['Всё ещё смотрит'], texture: { shape: 'eye', color: '#e8e2d8', glow: true } },
      { id: 'shadow_silk', name: nm('Теневой шёлк'), kind: 'material', texture: { shape: 'dust', color: '#3a2a3e' } },
      { id: 'salt_charm', name: nm('Солевой оберег'), kind: 'consumable', rarity: 'uncommon', texture: { shape: 'totem', color: '#e8e4dc' }, use: { cooldownSec: 120, effects: [{ type: 'potion', effect: 'night_vision', seconds: 60 }, { type: 'potion', effect: 'resistance', level: 1, seconds: 20 }] } },
      { id: 'tallow_candle', name: nm('Сальная свеча'), kind: 'misc', texture: { shape: 'staff', color: '#f0e0b0', glow: true } },
    ],
    weapons: escape === 'weapon' ? [{ id: 'salt_sickle', name: nm('Соляной серп'), class: 'scythe', material: 'minecraft:iron', tier: 3, damage: 7, attackSpeed: 1.2, rarity: 'rare', texture: { shape: 'scythe', color: '#d8dce4' }, onHit: [{ type: 'bonus_damage', amount: 6 }, { type: 'particles', particle: 'white_ash', count: 12 }], lore: ['Режет то, что прячется во тьме'] }] : [],
    blocks: [
      { id: 'salt_stone', name: nm('Солевой камень'), kind: 'ore', hardness: 3, texture: { kind: 'deepslate_ore', color: '#4a4a52', accent: '#f0ece4' }, generation: { dimension: 'overworld', yMin: -64, yMax: 0, veinSize: 6, perChunk: 8 } },
      { id: 'candle_lantern', name: nm('Свечной фонарь'), kind: 'lamp', light: 13, texture: { kind: 'lamp', color: '#3a2a1e', accent: '#ffd36b' } },
      { id: 'cave_flesh', name: nm('Живой камень'), kind: 'simple', hardness: 2, texture: { kind: 'flesh', color: '#5a2a2e', accent: '#a03040' } },
    ],
    cutscenes: [
      { id: 'first_whisper', name: nm('Он тебя заметил'), trigger: { type: where === 'forest' ? 'night' : 'enter_area', ref: where }, letterbox: true, shots: [
        { dur: 2.4, fade: 'in', text: 'Ты не один.', camera: { move: 'static' }, sound: 'drone' },
        { dur: 2.6, focus: 'whisperer', camera: { move: 'push' }, subtitle: 'Где-то впереди — шаги.', sound: 'footstep' },
        { dur: 1.2, focus: 'whisperer', camera: { move: 'push' }, shake: 0.6, fade: 'flash', sound: 'screech' },
        { dur: 2.0, fade: 'out', title: 'Шептун', subtitle: 'Не отворачивайся' },
      ] },
    ],
    sounds: [
      { id: 'whisper', name: nm('Шёпот'), preset: 'whisper', use: 'Шептун рядом' },
      { id: 'heartbeat', name: nm('Сердце'), preset: 'heartbeat', use: 'Враг близко' },
      { id: 'screech', name: nm('Крик'), preset: 'screech', use: 'Атака и смерть' },
      { id: 'drone', name: nm('Гул глубины'), preset: 'drone', use: 'Фон в пещерах' },
      { id: 'footstep', name: nm('Шаги за спиной'), preset: 'footstep', use: 'Пугалка' },
      ...(nightmare ? [{ id: 'jumpscare', name: nm('Скример'), preset: 'jumpscare', use: 'Внезапное появление' }] : []),
    ],
    atmosphere: { fog: { color: '#0a0608', density: fear === 'uneasy' ? 0.35 : 0.6 }, darkness: fear === 'uneasy' ? 0.2 : 0.45, ambient: ['drone', 'whisper'], heartbeat: true,
      scares: [{ type: 'whisper', chance: 0.02 }, { type: 'footsteps', chance: 0.015 }, { type: 'flicker', chance: 0.01 }, ...(nightmare ? [{ type: 'jumpscare' as const, chance: 0.004 }] : [])] },
    recipes: [
      { type: 'shaped', pattern: [' S ', 'SCS', ' S '], key: { S: 'salt_stone', C: 'minecraft:string' }, result: { item: 'salt_charm' } },
      { type: 'shapeless', ingredients: ['minecraft:honeycomb', 'minecraft:string'], result: { item: 'tallow_candle', count: 2 } },
    ],
  };
  if (nightmare) {
    p.creatures!.push(withModel({ id: 'hollow_eye', name: nm('Пустоглазый', 'Hollow-Eyed'), role: 'boss', health: 320, damage: 12, speed: 0.28, armor: 8,
      model: model('wraith', '#1a1418', '#0a0809', '#8a1a2a', '#ff2a3a', ['glow_eyes', 'tentacles', 'crown']),
      behavior: { ai: 'boss', flies: true }, spawn: { biomes: ['#caves'], light: 0, time: 'any', group: [1, 1], weight: 0, dimension: 'overworld' },
      drops: [{ item: 'whisper_eye', min: 3, max: 5 }], sounds: { ambient: 'drone', hurt: 'screech', death: 'roar', attack: 'screech' },
      boss: { bar: 'red', music: 'drone', arena: 'deep_altar', phases: [
        { at: 1, name: 'Шёпот', attacks: ['summon', 'teleport'], summon: { creature: 'crawler', count: 3 } },
        { at: 0.5, name: 'Крик', attacks: ['screech_wave', 'darkness'] },
        { at: 0.2, name: 'Без света', attacks: ['blind', 'lunge', 'jumpscare'] },
      ] }, lore: 'Говорят, это первый шахтёр, который слишком долго смотрел в темноту.' }, true));
    p.cutscenes!.push({ id: 'hollow_rise', name: nm('Пробуждение Пустоглазого'), trigger: { type: 'boss_spawn', ref: 'hollow_eye' }, letterbox: true, shots: [
      { dur: 2.0, fade: 'in', text: 'Свечи гаснут одна за другой.', camera: { move: 'pan' }, sound: 'drone' },
      { dur: 2.8, focus: 'hollow_eye', camera: { move: 'rise' }, shake: 0.4, sound: 'roar' },
      { dur: 2.2, focus: 'hollow_eye', camera: { move: 'push' }, title: 'Пустоглазый', subtitle: 'Хозяин глубины', sound: 'screech' },
    ] });
  }
  return p;
}

function boss(a: G.Answer[]): G.Project {
  const kind = ans(a, 'kind') || 'drake', power = ans(a, 'power') || 'hard';
  const hp = { mid: 220, hard: 360, epic: 520 }[power] ?? 360;
  const look = {
    drake: { id: 'ash_serpent', name: 'Пепельный змей', m: model('drake', '#3a2a26', '#d0603a', '#ffb070', '#ffd36b', ['glow_eyes', 'spikes', 'horns', 'wings', 'tail'], 2.4), sound: 'roar' },
    golem: { id: 'stone_titan', name: 'Каменный титан', m: model('golem', '#6e7078', '#4a4c52', '#6be0c4', '#6be0c4', ['glow_eyes', 'plates', 'spikes'], 2.2), sound: 'growl' },
    wraith: { id: 'void_lord', name: 'Владыка пустоты', m: model('wraith', '#2a1d4d', '#120c22', '#b79cff', '#d9c9ff', ['glow_eyes', 'crown', 'tentacles'], 2), sound: 'screech' },
  }[kind] ?? { id: 'ash_serpent', name: 'Пепельный змей', m: model('drake', '#3a2a26', '#d0603a', '#ffb070', '#ffd36b', ['glow_eyes', 'spikes'], 2.4), sound: 'roar' };
  const color = look.m.colors.secondary;
  return {
    format: 'vorda.genesis/2.0', id: look.id, name: look.name, genre: 'fantasy', revision: 1, minecraft: '1.21.1', loader: 'fabric', profile: 'single',
    description: `${look.name} спит на вершине мира. Разбуди его жертвенником — и держись: у него ${power === 'epic' ? 'три фазы' : 'две фазы'}, свита и трофей, из которого куётся лучшее оружие.`,
    creatures: [
      withModel({ id: look.id, name: nm(look.name), role: 'boss', health: hp, damage: power === 'epic' ? 16 : 12, speed: 0.3, armor: 10, model: look.m,
        behavior: { ai: 'boss', flies: kind !== 'golem' }, spawn: { biomes: ['minecraft:jagged_peaks'], time: 'any', group: [1, 1], weight: 0, dimension: 'overworld' },
        drops: [{ item: 'boss_heart', min: 1, max: 1 }, { item: 'boss_scale', min: 6, max: 12 }], sounds: { ambient: look.sound, hurt: 'growl', death: 'roar', attack: look.sound },
        boss: { bar: kind === 'wraith' ? 'purple' : kind === 'golem' ? 'white' : 'red', music: 'boss_horn', arena: 'summit_altar', phases: [
          { at: 1, name: 'Пробуждение', attacks: kind === 'golem' ? ['slam', 'rock_throw'] : ['breath', 'swoop'] },
          { at: 0.5, name: 'Ярость', attacks: ['roar', 'summon', 'slam'], summon: { creature: 'ember_imp', count: 3 } },
          ...(power === 'epic' ? [{ at: 0.2, name: 'Последний вздох', attacks: ['meteor', 'roar', 'lunge'] }] : []),
        ] }, lore: 'Его чешуя не горит даже в лаве.' }, true),
      withModel({ id: 'ember_imp', name: nm('Искрёныш'), role: 'hostile', health: 12, damage: 3, speed: 0.4,
        model: model('flyer', '#d0603a', '#3a2a26', '#ffd36b', '#ffd36b', ['glow_eyes', 'horns']), behavior: { ai: 'melee', flies: true },
        spawn: { biomes: ['minecraft:jagged_peaks'], time: 'any', group: [2, 3], weight: 6, dimension: 'overworld' }, drops: [{ item: 'boss_scale', min: 0, max: 1, chance: 0.3 }], sounds: { hurt: 'screech', attack: 'growl' } }),
    ],
    npcs: [withModel({ id: 'summit_keeper', name: nm('Хранитель вершины'), title: 'Сторожит жертвенник',
      model: model('humanoid', '#5a4a3a', '#c8b090', color, '#2a2a2a', ['hood', 'cape', 'staff']),
      dialog: { start: 'n1', nodes: {
        n1: { text: `Ты пришёл будить ${look.name.toLowerCase()}а? Многие приходили.`, mood: 'mystery', choices: [{ text: 'Я готов.', next: 'n2' }, { text: 'Что нужно для ритуала?', next: 'n3' }] },
        n2: { text: 'Тогда положи сердце огня на жертвенник. И не говори, что я не предупреждал.', mood: 'calm', choices: [{ text: 'Начинаем.', action: { type: 'cutscene', ref: 'boss_awake' } }] },
        n3: { text: 'Четыре пепельных камня и сердце огня. Камни — в недрах гор.', mood: 'calm', choices: [{ text: 'Понял.', action: { type: 'end' } }] },
      } } })],
    items: [
      { id: 'boss_heart', name: nm('Сердце ' + look.name.split(' ')[1]?.replace(/ь$/, 'я')), kind: 'trophy', rarity: 'epic', texture: { shape: 'orb', color, glow: true } },
      { id: 'boss_scale', name: nm('Чешуя'), kind: 'material', rarity: 'rare', texture: { shape: 'shard', color } },
      { id: 'fire_heart', name: nm('Сердце огня'), kind: 'misc', rarity: 'uncommon', texture: { shape: 'gem', color: '#f2703c', glow: true } },
    ],
    weapons: [{ id: 'scale_blade', name: nm('Чешуйчатый клинок'), class: 'sword', material: 'minecraft:netherite', tier: 5, damage: 10, attackSpeed: 1.6, rarity: 'epic', texture: { shape: 'sword', color, glow: true }, onHit: [{ type: 'ignite', seconds: 4 }, { type: 'particles', particle: 'flame', count: 10 }] }],
    armor: [{ id: 'scale_armor', name: nm('Чешуйчатая броня'), material: 'boss_scale', tier: 5, pieces: ['helmet', 'chestplate', 'leggings', 'boots'], texture: { color }, setBonus: { requires: 4, effects: [{ type: 'potion', effect: 'fire_resistance' }] } }],
    blocks: [{ id: 'summon_altar', name: nm('Жертвенник'), kind: 'rune', light: 9, texture: { kind: 'rune', color: '#3a3a42', accent: color } }],
    cutscenes: [{ id: 'boss_awake', name: nm('Пробуждение'), trigger: { type: 'boss_spawn', ref: look.id }, letterbox: true, shots: [
      { dur: 2.2, fade: 'in', text: 'Гора вздрагивает.', camera: { move: 'pan' }, shake: 0.3, sound: 'drone' },
      { dur: 2.6, focus: look.id, camera: { move: 'rise' }, shake: 0.5, sound: look.sound },
      { dur: 2.4, focus: look.id, camera: { move: 'pull' }, title: look.name, subtitle: power === 'epic' ? 'Легенда вершин' : 'Хозяин вершины', sound: 'boss_horn' },
    ] }],
    sounds: [{ id: look.sound, name: nm('Голос босса'), preset: look.sound }, { id: 'boss_horn', name: nm('Рог битвы'), preset: 'boss_horn' }, { id: 'drone', name: nm('Гул горы'), preset: 'drone' }],
    recipes: [{ type: 'smithing', template: 'minecraft:netherite_upgrade_smithing_template', base: 'minecraft:netherite_sword', addition: 'boss_scale', result: { item: 'scale_blade' } }],
  };
}

function metal(a: G.Answer[]): G.Project {
  const theme = ans(a, 'theme') || 'frost', tierA = ans(a, 'tier') || 'diamond';
  const t = { iron: 2, diamond: 3, beyond: 5 }[tierA] ?? 3;
  const m = { frost: { id: 'frost_copper', ru: 'Инейная медь', c: '#7fc8e8', hit: { type: 'freeze', seconds: 2, chance: 0.25 }, part: 'snowflake' }, ember: { id: 'ember_iron', ru: 'Тлеющее железо', c: '#e8703c', hit: { type: 'ignite', seconds: 3, chance: 0.3 }, part: 'flame' }, void: { id: 'void_silver', ru: 'Пустотное серебро', c: '#8a6ad8', hit: { type: 'lifesteal', amount: 2, chance: 0.2 }, part: 'portal' } }[theme] ?? { id: 'frost_copper', ru: 'Инейная медь', c: '#7fc8e8', hit: { type: 'freeze', seconds: 2, chance: 0.25 }, part: 'snowflake' };
  const short = m.ru.split(' ')[0].replace(/ая$/, 'ый').replace(/ое$/, 'ый');
  const cls: [string, string, string][] = [['sword', 'меч', 'sword'], ['pickaxe', 'кирка', 'pickaxe'], ['axe', 'топор', 'axe'], ['shovel', 'лопата', 'shovel'], ['hoe', 'мотыга', 'hoe']];
  const adj = (w: string) => (w === 'меч' || w === 'топор' ? short : short.replace(/ый$/, 'ая').replace(/ий$/, 'яя'));
  return {
    format: 'vorda.genesis/2.0', id: m.id, name: m.ru, genre: 'adventure', revision: 1, minecraft: '1.21.1', loader: 'fabric', profile: 'server',
    description: `${m.ru}: руда в глубинах, слиток, пять инструментов и комплект брони с бонусом. Встаёт в прогрессию ${t <= 2 ? 'чуть выше железа' : t === 3 ? 'рядом с алмазом' : 'после незерита'}.`,
    materials: [{ id: m.id, name: nm(m.ru), tier: t, colors: [m.c], trait: theme === 'frost' ? 'keen' : theme === 'ember' ? 'fireproof' : 'arcane' }],
    items: [
      { id: 'raw_' + m.id, name: nm('Сырой ' + short.toLowerCase().replace(/ый$/, 'ый') + ' металл'), kind: 'material', texture: { shape: 'raw', color: m.c } },
      { id: m.id + '_ingot', name: nm('Слиток: ' + m.ru.toLowerCase()), kind: 'material', texture: { shape: 'ingot', color: m.c } },
    ],
    weapons: [{ id: m.id + '_sword', name: nm(adj('меч') + ' меч'), class: 'sword', material: m.id, tier: t, damage: [5, 6, 7, 8, 8, 9][t], attackSpeed: 1.6, texture: { shape: 'sword', color: m.c }, onHit: [m.hit as G.Effect, { type: 'particles', particle: m.part, count: 8 }] }],
    tools: cls.slice(1).map(([c, ru, shape]) => ({ id: m.id + '_' + c, name: nm(adj(ru) + ' ' + ru), class: c, material: m.id, tier: t, texture: { shape, color: m.c }, ...(c === 'pickaxe' && t >= 2 ? { onMine: [{ type: 'autosmelt', chance: 0.15 }] } : {}) })),
    armor: [{ id: m.id + '_armor', name: nm('Доспех: ' + m.ru.toLowerCase()), material: m.id, tier: t, pieces: ['helmet', 'chestplate', 'leggings', 'boots'], texture: { color: m.c }, defense: [3, 7, 5, 3].map((d) => d + (t >= 4 ? 1 : 0)), setBonus: { requires: 4, effects: [{ type: 'potion', effect: theme === 'frost' ? 'speed' : theme === 'ember' ? 'fire_resistance' : 'regeneration' }] } }],
    blocks: [
      { id: m.id + '_ore', name: nm('Руда: ' + m.ru.toLowerCase()), kind: 'ore', hardness: 4.5, texture: { kind: 'deepslate_ore', color: '#4a4a52', accent: m.c }, generation: { dimension: 'overworld', yMin: -64, yMax: t >= 4 ? -40 : -16, veinSize: t >= 4 ? 3 : 5, perChunk: t >= 4 ? 3 : 6 } },
      { id: m.id + '_block', name: nm('Блок: ' + m.ru.toLowerCase()), kind: 'storage', hardness: 5, texture: { kind: 'storage', color: m.c, accent: m.c } },
    ],
    sounds: [{ id: 'forge', name: nm('Удар молота'), preset: 'forge', use: 'Крафт' }, { id: 'copper_hit', name: nm('Медный звон'), preset: 'copper_hit', use: 'Особенность при ударе' }],
    recipes: [{ type: 'smelting', ingredient: 'raw_' + m.id, result: { item: m.id + '_ingot' } }],
  };
}

function weapon(a: G.Answer[], idea: string): G.Project {
  const power = ans(a, 'power') || 'netherite', feel = ans(a, 'feel') || (/молни|гроз|бур/i.test(idea) ? 'storm' : 'storm');
  const f = { storm: { id: 'storm_blade', ru: 'Клинок бури', c: '#5a6aa0', core: 'Ядро бури', cc: '#9cd3ff', hit: [{ type: 'lightning', chance: 0.15, cooldownSec: 10 }, { type: 'particles', particle: 'electric_spark', count: 10 }, { type: 'sound', sound: 'copper_hit' }] }, blood: { id: 'blood_edge', ru: 'Кровавая кромка', c: '#8a2a32', core: 'Капля жизни', cc: '#d84a4a', hit: [{ type: 'lifesteal', amount: 2, chance: 0.25 }, { type: 'particles', particle: 'damage_indicator', count: 6 }] }, frost: { id: 'rime_fang', ru: 'Инейный клык', c: '#9ac8e0', core: 'Осколок инея', cc: '#c9f0ff', hit: [{ type: 'freeze', seconds: 2, chance: 0.25 }, { type: 'particles', particle: 'snowflake', count: 8 }] } }[feel] ?? { id: 'storm_blade', ru: 'Клинок бури', c: '#5a6aa0', core: 'Ядро бури', cc: '#9cd3ff', hit: [{ type: 'lightning', chance: 0.15, cooldownSec: 10 }] };
  const tier = { diamond: 3, netherite: 4, legend: 5 }[power] ?? 4;
  const dmg = { diamond: 7, netherite: 8, legend: 9 }[power] ?? 8;
  return {
    format: 'vorda.genesis/2.0', id: f.id, name: f.ru, genre: 'adventure', revision: 1, minecraft: '1.21.1', loader: 'fabric', profile: 'server',
    description: `${f.ru}: ${power === 'diamond' ? 'алмазный' : 'незеритовый'} меч, улучшенный предметом «${f.core}». Особенность срабатывает с шансом и перезарядкой — честно для сервера.`,
    items: [{ id: f.id + '_core', name: nm(f.core), kind: 'material', rarity: 'rare', stack: 16, texture: { shape: 'orb', color: f.cc, glow: true } }],
    weapons: [{ id: f.id, name: nm(f.ru), class: 'sword', material: power === 'diamond' ? 'minecraft:diamond' : 'minecraft:netherite', tier, damage: dmg, attackSpeed: 1.6, rarity: power === 'legend' ? 'epic' : 'rare', lore: ['Небо отвечает раз в 10 секунд'], texture: { shape: 'sword', color: f.c, glow: true }, onHit: f.hit as G.Effect[] }],
    sounds: [{ id: 'copper_hit', name: nm('Медный звон'), preset: 'copper_hit', use: 'Особенность при ударе' }, { id: 'glass_hit', name: nm('Звон кристалла'), preset: 'glass_hit', use: 'Крафт ядра' }],
    recipes: [
      { type: 'shaped', pattern: [' G ', 'GAG', ' G '], key: { G: 'minecraft:gold_ingot', A: 'minecraft:amethyst_shard' }, result: { item: f.id + '_core' } },
      { type: 'smithing', template: 'minecraft:netherite_upgrade_smithing_template', base: 'minecraft:netherite_sword', addition: f.id + '_core', result: { item: f.id } },
    ],
  };
}

function village(a: G.Answer[]): G.Project {
  const who = ans(a, 'who') || 'alchemist', quest = ans(a, 'quest') !== 'trade';
  const npcLook = { alchemist: model('humanoid', '#2f6f63', '#d8c0a0', '#6be0c4', '#1a1a1a', ['hood', 'beard']), smith: model('humanoid', '#5a3a2a', '#c89070', '#f2a36c', '#1a1a1a', ['beard', 'plates']), monks: model('humanoid', '#8a7a50', '#d8c8a0', '#ffd36b', '#1a1a1a', ['hood', 'staff']) }[who] ?? model('humanoid', '#2f6f63', '#d8c0a0', '#6be0c4', '#1a1a1a', ['hood']);
  const npcName = { alchemist: 'Алхимик Мирон', smith: 'Кузнец Горан', monks: 'Отшельник Илан' }[who] ?? 'Алхимик Мирон';
  return {
    format: 'vorda.genesis/2.0', id: 'glass_village', name: 'Деревня стеклянных крыш', genre: 'magic', revision: 1, minecraft: '1.21.1', loader: 'fabric', profile: 'single',
    description: `Маленькая деревня в лесу: ${npcName.split(' ')[0].toLowerCase()} продаёт зелья, у котла живёт ручной слизень, а у старого колодца начинается история.`,
    npcs: [withModel({ id: 'village_master', name: nm(npcName), title: who === 'alchemist' ? 'Варит то, что не продают в деревнях' : who === 'smith' ? 'Чинит всё, кроме разбитых сердец' : 'Знает, где спрятано', model: npcLook,
      dialog: { start: 'n1', nodes: {
        n1: { text: 'А, путник! Редко кто находит нашу деревню без карты.', mood: 'happy', choices: [{ text: 'Что у тебя есть?', next: 'n2' }, ...(quest ? [{ text: 'Есть работа?', next: 'n3' }] : []), { text: 'Пока.', action: { type: 'end' as const } }] },
        n2: { text: 'Лунный эликсир, настой корней и кое-что погорячее. За изумруды, разумеется.', mood: 'calm', choices: [{ text: 'Покажи.', action: { type: 'trade' } }] },
        n3: { text: 'В колодце кто-то поёт по ночам. Спустись и узнай кто — награжу щедро.', mood: 'mystery', choices: [{ text: 'Берусь.', action: { type: 'quest', ref: 'well_song' } }] },
      } }, trades: [{ give: ['moon_elixir'], take: ['minecraft:emerald*3'] }, { give: ['root_tonic'], take: ['minecraft:emerald*2'] }, { give: ['flask_bomb'], take: ['minecraft:emerald*4'] }], home: 'village_house' })],
    creatures: [withModel({ id: 'cauldron_slime', name: nm('Котловой слизень'), role: 'companion', health: 14, damage: 0, speed: 0.22, model: model('slime', '#6be0c4', '#2f6f63', '#ffd36b', '#0a1a16', ['glow_eyes']), behavior: { ai: 'passive' }, spawn: { biomes: ['minecraft:forest'], time: 'any', group: [1, 2], weight: 3, dimension: 'overworld' }, drops: [{ item: 'minecraft:slime_ball', min: 1, max: 2 }], sounds: { ambient: 'ui_pop' }, lore: 'Любит тёплые котлы. Если накормить светоягодой — пойдёт за тобой.' })],
    potions: [
      { id: 'moon_elixir', name: nm('Лунный эликсир'), color: '#9cd3ff', effects: [{ effect: 'night_vision', level: 1, seconds: 360 }, { effect: 'slow_falling', level: 1, seconds: 60 }], brewing: { base: 'awkward', ingredient: 'minecraft:glow_berries' } },
      { id: 'root_tonic', name: nm('Настой корней'), color: '#6aa84a', effects: [{ effect: 'regeneration', level: 1, seconds: 45 }], brewing: { base: 'awkward', ingredient: 'minecraft:hanging_roots' } },
      { id: 'quiet_step', name: nm('Зелье тихого шага'), color: '#8a7aa0', effects: [{ effect: 'invisibility', level: 1, seconds: 90 }, { effect: 'speed', level: 1, seconds: 90 }], brewing: { base: 'awkward', ingredient: 'minecraft:echo_shard' } },
      { id: 'flask_bomb', name: nm('Взрывная склянка'), color: '#f2703c', effects: [{ effect: 'instant_damage', level: 1, seconds: 1 }], splash: true, brewing: { base: 'thick', ingredient: 'minecraft:blaze_powder' } },
    ],
    items: [{ id: 'glowberry_tart', name: nm('Пирог со светоягодами'), kind: 'food', texture: { shape: 'pie', color: '#e0a040' }, food: { nutrition: 6, saturation: 0.6, effects: [{ type: 'potion', effect: 'night_vision', seconds: 120 }] } }],
    blocks: [{ id: 'glass_roof', name: nm('Стеклянная черепица'), kind: 'glass', light: 0, texture: { kind: 'glass', color: '#6be0c4' } }, { id: 'herb_lamp', name: nm('Травяной фонарь'), kind: 'lamp', light: 14, texture: { kind: 'lamp', color: '#4a3b2f', accent: '#9cf0a0' } }],
    cutscenes: quest ? [{ id: 'well_song', name: nm('Песня из колодца'), trigger: { type: 'npc', ref: 'village_master' }, letterbox: true, shots: [
      { dur: 2.2, fade: 'in', text: 'Ночью у колодца тихо…', camera: { move: 'pan' }, sound: 'ambient_cave' },
      { dur: 2.4, focus: 'cauldron_slime', camera: { move: 'push' }, subtitle: '…почти.', sound: 'chime' },
      { dur: 2.0, fade: 'out', title: 'Песня из колодца', subtitle: 'Новое задание' },
    ] }] : [],
    sounds: [{ id: 'chime', name: nm('Колокольчик'), preset: 'chime' }, { id: 'magic_cast', name: nm('Зелье вскипает'), preset: 'magic_cast' }, { id: 'ambient_cave', name: nm('Эхо колодца'), preset: 'ambient_cave' }],
    recipes: [{ type: 'shapeless', ingredients: ['minecraft:glow_berries', 'minecraft:wheat', 'minecraft:sugar', 'minecraft:egg'], result: { item: 'glowberry_tart' } }],
  };
}

function pet(a: G.Answer[]): G.Project {
  const animal = ans(a, 'animal') || 'fox', help = ans(a, 'help') || 'fight';
  const look = { fox: { id: 'ember_fox', ru: 'Тлеющий лис', m: model('quadruped', '#d0603a', '#f0e0d0', '#ffd36b', '#ffd36b', ['glow_eyes', 'tail']) }, wolf: { id: 'moon_wolf', ru: 'Лунный волк', m: model('quadruped', '#c8d0e0', '#5a6478', '#9cd3ff', '#9cd3ff', ['glow_eyes', 'tail', 'spikes']) }, owl: { id: 'scout_owl', ru: 'Сова-разведчик', m: model('flyer', '#8a6a48', '#e0c8a0', '#ffd36b', '#ffd36b', ['glow_eyes']) } }[animal] ?? { id: 'ember_fox', ru: 'Тлеющий лис', m: model('quadruped', '#d0603a', '#f0e0d0', '#ffd36b', '#ffd36b', ['glow_eyes', 'tail']) };
  return {
    format: 'vorda.genesis/2.0', id: look.id, name: look.ru, genre: 'adventure', revision: 1, minecraft: '1.21.1', loader: 'fabric', profile: 'single',
    description: `${look.ru} — ручной компаньон. Приручи лакомством, и он ${help === 'fight' ? 'будет драться рядом' : help === 'find' ? 'подсветит руду поблизости' : 'понесёт твои вещи'}.`,
    creatures: [withModel({ id: look.id, name: nm(look.ru), role: 'companion', health: help === 'fight' ? 30 : 20, damage: help === 'fight' ? 5 : 1, speed: 0.34, model: look.m, behavior: { ai: 'companion', flies: animal === 'owl' }, spawn: { biomes: animal === 'wolf' ? ['minecraft:snowy_taiga'] : ['minecraft:taiga', 'minecraft:forest'], time: 'night', group: [1, 2], weight: 4, dimension: 'overworld' }, drops: [], sounds: { ambient: 'chime', hurt: 'growl' }, lore: 'Привязывается навсегда.' })],
    items: [
      { id: 'tame_treat', name: nm('Лакомство'), kind: 'food', texture: { shape: 'meat', color: '#c87850' }, food: { nutrition: 2, saturation: 0.2 } },
      { id: 'pet_collar', name: nm('Ошейник с колокольчиком'), kind: 'misc', rarity: 'uncommon', texture: { shape: 'key', color: '#f2a36c' } },
    ],
    sounds: [{ id: 'chime', name: nm('Колокольчик'), preset: 'chime' }, { id: 'growl', name: nm('Рычание'), preset: 'growl' }],
    recipes: [{ type: 'shapeless', ingredients: ['minecraft:cooked_chicken', 'minecraft:sweet_berries'], result: { item: 'tame_treat', count: 2 } }],
  };
}

export function demoProject(idea: string, answers: G.Answer[]): G.Project {
  const s = scenarioOf(idea);
  return s === 'horror' ? horror(answers) : s === 'boss' ? boss(answers) : s === 'metal' ? metal(answers) : s === 'village' ? village(answers) : s === 'pet' ? pet(answers) : weapon(answers, idea);
}

function warnings(p: G.Project): G.Warning[] {
  const w: G.Warning[] = [];
  for (const x of p.weapons ?? []) {
    const dps = (x.damage ?? 0) * (x.attackSpeed ?? 1.6);
    if (dps > 12.8 * 1.1) w.push({ code: 'balance.dps', text: `«${x.name.ru}» сильнее незеритового меча в ${(dps / 12.8).toFixed(1).replace('.', ',')} раза`, fix: 'Снизить урон до полосы тира' });
  }
  for (const c of p.creatures ?? []) if (c.role === 'boss' && c.health > 400) w.push({ code: 'balance.boss', text: `У босса «${c.name.ru}» ${c.health} здоровья — для одного игрока долго`, fix: 'Масштабировать по числу игроков', level: 'info' });
  if (p.atmosphere?.scares?.some((s) => s.type === 'jumpscare')) w.push({ code: 'comfort.jumpscare', text: 'Есть скримеры — в описании будет пометка «пугает внезапно»', level: 'info' });
  return w;
}

const card = (id: string, p: G.Project, status: G.ProjectCard['status'], at: string): G.ProjectCard => {
  const boss = p.creatures?.find((c) => c.role === 'boss') ?? p.creatures?.[0] ?? null;
  const w = p.weapons?.[0], it = p.items?.[0];
  return {
    id, name: p.name, genre: p.genre, revision: p.revision, status, updatedAt: at,
    counts: countsOf(p),
    hero: boss ? { kind: 'creature', model: boss.model } : { kind: 'icon', tex: { ...(w?.texture ?? it?.texture ?? { shape: 'orb' }), ...(w ? { shape: w.texture?.shape ?? 'sword' } : {}) } },
  };
};
export function countsOf(p: G.Project): Record<string, number> {
  const armor = (p.armor ?? []).reduce((n, a) => n + a.pieces.length, 0);
  return {
    items: (p.items?.length ?? 0) + (p.weapons?.length ?? 0) + (p.tools?.length ?? 0) + armor,
    blocks: p.blocks?.length ?? 0, potions: p.potions?.length ?? 0,
    creatures: (p.creatures ?? []).filter((c) => c.role !== 'boss').length, bosses: (p.creatures ?? []).filter((c) => c.role === 'boss').length,
    npcs: p.npcs?.length ?? 0, cutscenes: p.cutscenes?.length ?? 0, sounds: p.sounds?.length ?? 0,
  };
}

const CATALOG: (G.CatalogCard & { idea: string; ans: G.Answer[] })[] = [
  { idea: 'хоррор в пещерах', ans: [{ question: 'fear', choice: 'nightmare' }], author: 'Lumen_', description: 'Высокий бледный силуэт в шахтах. Свечи — единственная защита.', installs: 1840, likes: 412, tags: ['хоррор', 'босс', 'катсцены'] },
  { idea: 'босс дракон', ans: [{ question: 'kind', choice: 'drake' }, { question: 'power', choice: 'epic' }], author: 'kirpich', description: 'Пепельный змей на вершине мира: три фазы, свита и трофей.', installs: 1210, likes: 298, tags: ['босс', 'приключение'] },
  { idea: 'деревня алхимиков', ans: [{ question: 'who', choice: 'alchemist' }], author: 'mira.mc', description: 'Зелья, ручной слизень и песня из колодца.', installs: 760, likes: 205, tags: ['NPC', 'зелья', 'квест'] },
  { idea: 'новый металл ледяной', ans: [{ question: 'theme', choice: 'frost' }], author: 'Denchik', description: 'Руда, пять инструментов и броня с бонусом комплекта.', installs: 2310, likes: 377, tags: ['снаряжение', 'руды'] },
  { idea: 'питомец лис', ans: [{ question: 'animal', choice: 'fox' }], author: 'sonya', description: 'Ручной лис, который светится в темноте.', installs: 640, likes: 190, tags: ['питомец'] },
  { idea: 'босс титан', ans: [{ question: 'kind', choice: 'golem' }], author: 'Grom', description: 'Каменный титан бьёт по площади. Зовите друзей.', installs: 520, likes: 131, tags: ['босс'] },
  { idea: 'меч бури', ans: [{ question: 'feel', choice: 'storm' }], author: 'Tolya', description: 'Незеритовый меч, который иногда зовёт молнию.', installs: 3020, likes: 455, tags: ['оружие'] },
  { idea: 'хоррор ночной лес', ans: [{ question: 'fear', choice: 'scary' }, { question: 'where', choice: 'forest' }], author: 'nocturne', description: 'Ночной лес больше не тихий.', installs: 980, likes: 260, tags: ['хоррор'] },
].map((c, i) => {
  const p = demoProject(c.idea, c.ans);
  return { ...card('cat' + i, p, 'published', new Date(Date.now() - i * 86400e3 * 2).toISOString()), ...c };
});

// Проверка «сайт ещё без Genesis» в браузере: localStorage['vorda.mock.genesis.offline'] = '1' — все вызовы отвечают как прод до обновления.
const offlineMode = () => { try { return localStorage.getItem('vorda.mock.genesis.offline') === '1'; } catch { return false; } };
const raw: Handlers = {
  async genesis_quota() { await wait(150); return quota(); },
  async genesis_chat({ idea, answers, project, edit, pay }) {
    await wait(edit ? 1400 : answers.length ? 900 : 1300);
    const text = (edit || idea).trim();
    if (/пикачу|майнкрафт\s*2|экскалибур|роблокс/i.test(text)) return { kind: 'refuse', say: 'Чужих персонажей и брендов не делаю — придумаем своё. Опиши, каким он должен быть, без названия.', reason: 'scope' };
    if (/урон\s*1000|миллион/i.test(text)) return { kind: 'refuse', say: 'Урон 1000 сломает игру и не пройдёт проверку. Максимум для меча — 24, а честный легендарный — около 9 при перезарядке особенности. Сделать легендарный?', reason: 'scope' };
    if (project && edit) {
      const p: G.Project = structuredClone(project);
      p.revision += 1;
      if (/сильн|урон|мощн/i.test(edit)) p.weapons?.forEach((w) => (w.damage = Math.min(24, (w.damage ?? 7) + 1)));
      if (/страшн|жутк/i.test(edit) && p.atmosphere) p.atmosphere.darkness = Math.min(0.8, (p.atmosphere.darkness ?? 0.3) + 0.15);
      if (/красн|алый/i.test(edit)) p.creatures?.forEach((c) => (c.model.colors.eyes = '#ff2a3a'));
      p.creatures = p.creatures?.map((c) => withModel(c, c.role === 'boss'));
      return { kind: 'project', say: 'Готово — поправил и пересчитал баланс. Изменения видны в превью.', project: p, warnings: warnings(p), quota: quota() };
    }
    const s = scenarioOf(idea), qs = Q[s];
    if (answers.length < qs.length) {
      const next = qs[answers.length];
      return { kind: 'question', say: SAY_Q[s][answers.length] ?? 'Ещё вопрос.', question: { ...next, other: true }, step: answers.length + 1, steps: qs.length, genre: s === 'horror' ? 'horror' : undefined };
    }
    const q = quota();
    if (q.left <= 0 && !pay) return { kind: 'refuse', say: `Бесплатные проекты этой недели закончились. Новый — в понедельник или сейчас за ${q.price} ${q.price % 10 === 1 && q.price % 100 !== 11 ? 'ворд' : [2, 3, 4].includes(q.price % 10) && ![12, 13, 14].includes(q.price % 100) ? 'ворда' : 'вордов'}.`, reason: 'limit', quota: q };
    if (q.left <= 0 && q.vords < q.price) return { kind: 'refuse', say: `Не хватает вордов: нужно ${q.price}.`, reason: 'limit', quota: q };
    const st = load(); st.used += 1; save(st);
    const p = demoProject(idea, answers);
    return { kind: 'project', say: 'Вот что получится. Проверил баланс рядом с ванилью — можно создавать или поправить словами.', project: p, warnings: warnings(p), quota: quota() };
  },
  async genesis_save({ project }) {
    await wait(500);
    const st = load(), id = project.id + '-' + (Date.now() % 100000).toString(36);
    st.projects[id] = { p: project, status: 'private', at: new Date().toISOString() };
    save(st);
    return { id, revision: project.revision };
  },
  async genesis_projects() {
    await wait(200);
    const st = load();
    return Object.entries(st.projects).map(([id, r]) => card(id, r.p, r.status, r.at)).sort((a, b) => b.updatedAt.localeCompare(a.updatedAt));
  },
  async genesis_project({ id }) {
    await wait(200);
    const r = load().projects[id] ?? null;
    const c = CATALOG.find((x) => x.id === id);
    if (r) return r.p;
    if (c) return demoProject(c.idea, c.ans);
    throw new Error('Проект не найден.');
  },
  async genesis_describe({ project }) {
    await wait(1100);
    const c = countsOf(project);
    const bits = [c.bosses && 'босс с фазами', c.creatures && `${c.creatures} существ${c.creatures === 1 ? 'о' : 'а'}`, c.npcs && 'NPC с диалогами', c.cutscenes && 'катсцены', c.items && `${c.items} предметов`, c.potions && 'зелья'].filter(Boolean);
    return { description: `${project.description ?? project.name} Внутри: ${bits.join(', ')}. Ставится в один клик, играется с другом через VORDA Link.`, tags: [project.genre === 'horror' ? 'хоррор' : 'приключение', ...(c.bosses ? ['босс'] : []), ...(c.npcs ? ['NPC'] : [])] };
  },
  async genesis_publish({ id }) {
    await wait(700);
    const st = load();
    if (st.projects[id]) { st.projects[id].status = 'review'; save(st); }
    return { status: 'review' };
  },
  async genesis_catalog({ sort, genre, q }) {
    await wait(300);
    let list = CATALOG.filter((c) => !genre || c.genre === genre).filter((c) => !q || (c.name + c.description + c.tags.join(' ')).toLowerCase().includes(q.toLowerCase()));
    list = [...list].sort((a, b) => (sort === 'new' ? b.updatedAt.localeCompare(a.updatedAt) : b.likes - a.likes));
    return list.map(({ idea: _i, ans: _a, ...c }) => c);
  },
  async genesis_like({ id, on }) { await wait(150); const c = CATALOG.find((x) => x.id === id); if (c) { c.likes += on ? 1 : -1; c.liked = on; } return { likes: c?.likes ?? 0 }; },
  async genesis_report() { await wait(300); },
  async genesis_install({ id }) {
    await wait(1500);
    const name = CATALOG.find((x) => x.id === id)?.name ?? load().projects[id]?.p.name ?? 'Проект';
    return { instance: 'genesis-' + id, name: 'Genesis · ' + name };
  },
  async genesis_invite({ id }) { await wait(400); const code = id.slice(0, 4).toUpperCase() + '-' + Math.random().toString(36).slice(2, 6).toUpperCase(); return { code, url: 'https://playvorda.ru/i/' + code }; },
};

// Фоновые задачи как на сайте (async → {kind:'job'}, опрос {job}): этапы идут по времени, итог — обычный ответ мока.
const JOBS = new Map<string, { started: number; done: G.ChatReply | null; failed: Error | null; build: boolean }>();
const STAGES: [number, string, number][] = [[0, 'think', 6], [900, 'plan', 15], [2200, 'gear', 35], [3600, 'life', 60], [5000, 'check', 82], [6000, 'models', 96]];
const STAGE_TEXT: Record<string, string> = { think: 'Обдумываю идею…', plan: 'Придумываю мир, героев и предметы…', gear: 'Кую предметы, броню и блоки…', life: 'Оживляю существ, NPC и катсцены…', check: 'Проверяю баланс и чиню мелочи…', models: 'Строю модели и анимации…', edit: 'Вношу правку…' };
const plainChat = raw.genesis_chat;
const chatJob: Handlers['genesis_chat'] = async (args) => {
  if (args.job) {
    await wait(120);
    const j = JOBS.get(args.job);
    if (!j) throw new Error('Задача не найдена — начни заново.');
    if (j.failed) throw j.failed;
    const t = Date.now() - j.started;
    if (j.done && (!j.build || t > 6600)) return j.done;
    const st = j.build ? [...STAGES].reverse().find(([at]) => t >= at)! : ([0, args.edit ? 'edit' : 'think', 40] as [number, string, number]);
    return { kind: 'job', job: args.job, stage: st[1], progress: st[2], text: STAGE_TEXT[st[1]] };
  }
  if (!args.async) return plainChat(args);
  const id = 'job-' + Math.random().toString(36).slice(2, 10);
  const j = { started: Date.now(), done: null as G.ChatReply | null, failed: null as Error | null, build: false };
  JOBS.set(id, j);
  plainChat(args).then((r) => { j.done = r; j.build = r.kind === 'project' && !args.edit; }, (e) => (j.failed = e));
  await wait(150);
  return { kind: 'job', job: id, stage: args.edit ? 'edit' : 'think', progress: 4, text: STAGE_TEXT[args.edit ? 'edit' : 'think'] };
};
raw.genesis_chat = chatJob;

export const genesisMock = Object.fromEntries(Object.entries(raw).map(([k, f]) => [k, async (a: never) => { if (offlineMode()) { await wait(400); throw new Error(GENESIS_OFFLINE); } return (f as (x: never) => unknown)(a); }])) as Handlers;
