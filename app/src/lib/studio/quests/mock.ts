// Студия: quests — мок для браузерного превью (скриншоты владельцу): Forge 1.20.1, книга с тремя главами,
// одна с проблемами (предмет из отсутствующего мода, квест без награды). Сохранение и откат живут в памяти.
import type { AdvModel, AdvSaveResult, Book, Chapter, DraftOptions, ItemPage, LoadResult, Quest, RegEntry, Registry, SaveResult } from './types';

const ITEMS: [string, string][] = [
  ['minecraft:oak_log', 'Дубовое бревно'],
  ['minecraft:crafting_table', 'Верстак'],
  ['minecraft:wooden_pickaxe', 'Деревянная кирка'],
  ['minecraft:cobblestone', 'Булыжник'],
  ['minecraft:stone_pickaxe', 'Каменная кирка'],
  ['minecraft:furnace', 'Печь'],
  ['minecraft:iron_ore', 'Железная руда'],
  ['minecraft:raw_iron', 'Сырое железо'],
  ['minecraft:iron_ingot', 'Железный слиток'],
  ['minecraft:iron_pickaxe', 'Железная кирка'],
  ['minecraft:iron_sword', 'Железный меч'],
  ['minecraft:bucket', 'Ведро'],
  ['minecraft:diamond', 'Алмаз'],
  ['minecraft:obsidian', 'Обсидиан'],
  ['minecraft:bread', 'Хлеб'],
  ['minecraft:book', 'Книга'],
  ['minecraft:experience_bottle', 'Пузырёк опыта'],
  ['minecraft:ender_eye', 'Око Края'],
  ['minecraft:ender_pearl', 'Жемчуг Края'],
  ['minecraft:gold_ingot', 'Золотой слиток'],
  ['minecraft:copper_ingot', 'Медный слиток'],
  ['create:andesite_alloy', 'Андезитовый сплав'],
  ['create:shaft', 'Вал'],
  ['create:cogwheel', 'Шестерня'],
  ['create:andesite_casing', 'Андезитовый корпус'],
  ['create:mechanical_press', 'Механический пресс'],
  ['create:brass_ingot', 'Латунный слиток'],
  ['create:mechanical_arm', 'Механическая рука'],
  ['mekanism:ingot_osmium', 'Осмиевый слиток'],
  ['mekanism:metallurgic_infuser', 'Металлургический заправщик'],
  ['ae2:certus_quartz_crystal', 'Кристалл истинного кварца'],
  ['ae2:me_controller', 'МЭ-контроллер'],
];
const NAMES: Record<string, string> = Object.fromEntries(ITEMS);
const EN: Record<string, string> = {
  'minecraft:oak_log': 'Oak Log', 'minecraft:iron_ingot': 'Iron Ingot', 'minecraft:iron_pickaxe': 'Iron Pickaxe', 'minecraft:diamond': 'Diamond',
  'minecraft:bread': 'Bread', 'create:mechanical_press': 'Mechanical Press', 'create:shaft': 'Shaft', 'create:cogwheel': 'Cogwheel',
};

const e = (id: string, name: string, en: string, extra: Partial<RegEntry> = {}): RegEntry => ({ id, name, en, mod: id.replace(/^#/, '').split(':')[0], ...extra });
const REGISTRY: Registry = {
  version: 1,
  items: ITEMS.map(([id, ru]) => [id, ru, EN[id] ?? '']),
  entities: [
    e('minecraft:zombie', 'Зомби', 'Zombie', { icon: 'minecraft:zombie_spawn_egg' }),
    e('minecraft:skeleton', 'Скелет', 'Skeleton', { icon: 'minecraft:skeleton_spawn_egg' }),
    e('minecraft:creeper', 'Крипер', 'Creeper', { icon: 'minecraft:creeper_spawn_egg' }),
    e('minecraft:spider', 'Паук', 'Spider', { icon: 'minecraft:spider_spawn_egg' }),
    e('minecraft:enderman', 'Эндермен', 'Enderman', { icon: 'minecraft:enderman_spawn_egg' }),
    e('minecraft:blaze', 'Всполох', 'Blaze', { icon: 'minecraft:blaze_spawn_egg' }),
    e('minecraft:wither_skeleton', 'Визер-скелет', 'Wither Skeleton', { icon: 'minecraft:wither_skeleton_spawn_egg' }),
    e('minecraft:ender_dragon', 'Эндер-дракон', 'Ender Dragon', { icon: 'minecraft:dragon_head' }),
    e('minecraft:cow', 'Корова', 'Cow', { icon: 'minecraft:cow_spawn_egg' }),
  ],
  advancements: [
    e('minecraft:story/root', 'Minecraft', 'Minecraft', { icon: 'minecraft:grass_block', tab: 'Minecraft', desc: 'Сердце и история игры', criteria: ['crafting_table'] }),
    e('minecraft:story/mine_stone', 'Каменный век', 'Stone Age', { icon: 'minecraft:wooden_pickaxe', tab: 'Minecraft', desc: 'Добудьте камень новой киркой', criteria: ['get_stone'] }),
    e('minecraft:story/smelt_iron', 'Куй железо', 'Acquire Hardware', { icon: 'minecraft:iron_ingot', tab: 'Minecraft', desc: 'Выплавьте железный слиток', criteria: ['iron'] }),
    e('minecraft:nether/root', 'Незер', 'Nether', { icon: 'minecraft:red_nether_bricks', tab: 'Незер', desc: 'Возьмите с собой летнюю одежду', criteria: ['entered_nether'] }),
    e('create:andesite_alloy', 'Андезитовый сплав', 'Andesite Alloy', { icon: 'create:andesite_alloy', tab: 'Create', desc: 'Главный материал Create', criteria: ['0'] }),
  ],
  biomes: [
    e('minecraft:plains', 'Равнины', 'Plains'), e('minecraft:jungle', 'Джунгли', 'Jungle'), e('minecraft:desert', 'Пустыня', 'Desert'),
    e('#minecraft:is_forest', 'Любой лес', 'Is Forest', { tag: true }),
  ],
  structures: [
    e('minecraft:village_plains', 'Деревня (равнины)', 'Village Plains'), e('minecraft:fortress', 'Крепость Незера', 'Fortress'),
    e('minecraft:mineshaft', 'Заброшенная шахта', 'Mineshaft'), e('minecraft:stronghold', 'Крепость с порталом в Энд', 'Stronghold'),
  ],
  dimensions: [e('minecraft:overworld', 'Верхний мир', 'Overworld'), e('minecraft:the_nether', 'Незер', 'The Nether'), e('minecraft:the_end', 'Энд', 'The End')],
  stats: [
    e('minecraft:walk_one_cm', 'Преодолено пешком', 'Distance Walked', { unit: 'cm' }),
    e('minecraft:jump', 'Прыжков', 'Jumps', { unit: '' }),
    e('minecraft:fish_caught', 'Поймано рыбы', 'Fish Caught', { unit: '' }),
    e('minecraft:play_time', 'Проведено в игре', 'Time Played', { unit: 'ticks' }),
  ],
  mods: { minecraft: 'Minecraft', create: 'Create', mekanism: 'Mekanism', ae2: 'Applied Energistics 2' },
};

let n = 0;
const hex = () => (0x6d6e07564d8f0000n + BigInt(++n)).toString(16).toUpperCase().padStart(16, '0');

function q(x: number, y: number, item: string, extra: Partial<Quest> = {}, count = 1): Quest {
  const id = hex();
  return {
    id,
    x,
    y,
    size: 1,
    shape: '',
    title: '',
    shown: null,
    subtitle: '',
    description: [],
    deps: [],
    icon: null,
    optional: false,
    hideLines: false,
    tasks: [{ id: hex(), type: 'item', known: true, item: { id: item, count: 1 }, count, target: '', title: '' }],
    rewards: [{ id: hex(), type: 'xp', known: true, item: null, count: 50, command: '', table: '', title: '' }],
    extra: 0,
    ...extra,
  };
}

function seed(): Book {
  n = 0;
  const wood = q(0, 0, 'minecraft:oak_log', { title: 'Первое дерево', description: ['Сруби дерево — с него начинается всё.'] }, 8);
  const table = q(2, 0, 'minecraft:crafting_table', { shape: 'square' });
  const pick = q(3.5, -2, 'minecraft:wooden_pickaxe');
  const cobble = q(5, 0, 'minecraft:cobblestone', {}, 16);
  const stonePick = q(6.5, -2, 'minecraft:stone_pickaxe');
  const furnace = q(6.5, 2, 'minecraft:furnace', { shape: 'square' });
  const ore = q(8.5, -2, 'minecraft:iron_ore', {}, 4);
  const ingot = q(10, 0, 'minecraft:iron_ingot', { title: 'Железный слиток', subtitle: 'первый металл', shape: 'hexagon', size: 1.35, description: ['Переплавь руду в печи. Железо пригодится для инструментов, ведра и первой брони.'] }, 8);
  ingot.rewards = [
    { id: hex(), type: 'item', known: true, item: { id: 'minecraft:raw_iron', count: 1 }, count: 16, command: '', table: '', title: '' },
    { id: hex(), type: 'xp', known: true, item: null, count: 100, command: '', table: '', title: '' },
  ];
  const ironPick = q(12, -2, 'minecraft:iron_pickaxe');
  const bucket = q(12, 2, 'minecraft:bucket');
  const diamonds = q(14.5, -2, 'minecraft:diamond', { shape: 'diamond', rewards: [] });
  const obsidian = q(14.5, 0.5, 'minecraft:obsidian', { shape: 'gear', size: 1.3 });
  const gear = q(14.5, 2.5, 'thermal:copper_gear');
  const bread = q(2, 2.5, 'minecraft:bread', { optional: true, rewards: [] });
  table.deps = [wood.id];
  pick.deps = [table.id];
  cobble.deps = [pick.id];
  stonePick.deps = [cobble.id];
  furnace.deps = [cobble.id];
  ore.deps = [stonePick.id];
  ingot.deps = [ore.id, furnace.id];
  ironPick.deps = [ingot.id];
  bucket.deps = [ingot.id];
  diamonds.deps = [ironPick.id];
  obsidian.deps = [diamonds.id, bucket.id];
  gear.deps = [bucket.id];
  bread.deps = [wood.id];
  const iron: Chapter = {
    id: hex(),
    file: 'config/ftbquests/quests/chapters/iron_age.snbt',
    filename: 'iron_age',
    title: 'Железный век',
    shown: null,
    subtitle: ['От дерева до первого алмаза'],
    group: 'A1B2C3D4E5F60718',
    icon: { id: 'minecraft:iron_ingot', count: 1 },
    order: 1,
    defaultShape: '',
    images: [],
    links: [],
    quests: [wood, table, pick, cobble, stonePick, furnace, ore, ingot, ironPick, bucket, diamonds, obsidian, gear, bread],
  };
  const w1 = q(0, 0, 'minecraft:book', { title: 'Добро пожаловать', shape: 'hexagon', size: 1.5, description: ['Это книга квестов сборки «Железный путь».', 'Открой главу слева и иди по стрелкам.'], tasks: [{ id: hex(), type: 'checkmark', known: true, item: null, count: 1, target: '', title: 'Прочитано' }] });
  const welcome: Chapter = { id: hex(), file: 'config/ftbquests/quests/chapters/welcome.snbt', filename: 'welcome', title: 'Добро пожаловать', shown: null, subtitle: [], group: 'A1B2C3D4E5F60718', icon: { id: 'minecraft:book', count: 1 }, order: 0, defaultShape: '', images: [], links: [], quests: [w1] };
  const a = q(0, 0, 'create:andesite_alloy', {}, 16);
  const s = q(2, -1, 'create:shaft', { deps: [a.id] });
  const c = q(2, 1, 'create:andesite_casing', { deps: [a.id] });
  const p = q(4, 0, 'create:mechanical_press', { deps: [s.id, c.id], shape: 'hexagon', size: 1.25 });
  const create: Chapter = { id: hex(), file: 'config/ftbquests/quests/chapters/create.snbt', filename: 'create', title: 'Create: механизмы', shown: null, subtitle: [], group: 'B1B2C3D4E5F60718', icon: { id: 'create:cogwheel', count: 1 }, order: 2, defaultShape: '', images: [], links: [], quests: [a, s, c, p] };
  return {
    format: 'snbt',
    readOnly: null,
    version: 13,
    langMode: 'inline',
    lang: 'ru_ru',
    languages: ['en_us', 'ru_ru'],
    itemStyle: 'plain',
    title: 'Железный путь',
    defaultShape: 'circle',
    groups: [
      { id: 'A1B2C3D4E5F60718', title: 'Начало', shown: null },
      { id: 'B1B2C3D4E5F60718', title: 'Моды', shown: null },
    ],
    chapters: [welcome, iron, create],
    tables: [{ id: '0C83C7A93ED80A36', title: 'Сундук шахтёра', shown: null, file: 'config/ftbquests/quests/reward_tables/miner.snbt', size: 6, items: [{ id: 'minecraft:iron_ingot', count: 4 }, { id: 'minecraft:diamond', count: 1 }] }],
    revs: {},
    problems: [],
  };
}

function advSeed(): AdvModel {
  return {
    tabs: [
      {
        id: 'iron_path',
        title: 'Железный путь',
        description: 'Достижения сборки',
        icon: { id: 'minecraft:iron_pickaxe' },
        background: 'minecraft:block/stone',
        advs: [
          { id: 'first_log', parent: '', title: 'Первое бревно', description: 'Сруби дерево', icon: { id: 'minecraft:oak_log' }, frame: 'task', criteria: [{ type: 'item', item: 'minecraft:oak_log', count: 1 }], rewards: {} },
          { id: 'fire_stone', parent: '', title: 'Огонь и камень', description: 'Поставь печь', icon: { id: 'minecraft:furnace' }, frame: 'task', criteria: [{ type: 'item', item: 'minecraft:furnace' }], rewards: {} },
          { id: 'iron', parent: 'first_log', title: 'Железо!', description: 'Переплавь руду', icon: { id: 'minecraft:iron_ingot' }, frame: 'task', criteria: [{ type: 'item', item: 'minecraft:iron_ingot', count: 8 }], rewards: { xp: 50 } },
          { id: 'deep_diamonds', parent: 'iron', title: 'Глубже некуда', description: 'Найди алмаз ниже уровня 0.', icon: { id: 'minecraft:diamond' }, frame: 'goal', criteria: [{ type: 'item', item: 'minecraft:diamond' }], rewards: { xp: 50 } },
          { id: 'nether', parent: 'deep_diamonds', title: 'Жаркое место', description: 'Войди в Незер', icon: { id: 'minecraft:obsidian' }, frame: 'challenge', criteria: [{ type: 'dimension', dimension: 'minecraft:the_nether' }], rewards: { xp: 200 } },
        ],
      },
    ],
  };
}

const clone = <T>(v: T): T => JSON.parse(JSON.stringify(v));

export function createMock() {
  let book = seed();
  let saved = clone(book);
  let adv = advSeed();
  let undo: { book: Book; adv: AdvModel } | null = null;
  const uploads: Record<string, string> = {};
  let theme: Record<string, string> = {};
  const wait = (ms = 220) => new Promise((r) => setTimeout(r, ms));
  let next = 0;
  const realId = () => (0x3a000000000000n + BigInt(++next)).toString(16).toUpperCase().padStart(16, '0');
  return {
    async load(_slug: string, lang: string | null = null): Promise<LoadResult> {
      await wait();
      return {
        minecraft: '1.20.1',
        loader: 'forge',
        ftbInstalled: true,
        namespaces: ['minecraft', 'forge', 'c', 'create', 'mekanism', 'ae2', 'ftbquests', 'kubejs'],
        mods: [
          { id: 'create', name: 'Create' },
          { id: 'mekanism', name: 'Mekanism' },
          { id: 'ae2', name: 'Applied Energistics 2' },
          { id: 'ftbquests', name: 'FTB Quests' },
          { id: 'kubejs', name: 'KubeJS' },
        ],
        canUndo: !!undo,
        undoAt: undo ? new Date().toISOString() : '',
        book: { ...clone(book), lang: lang ?? book.lang },
        theme: { place: 'kubejs/assets', values: { ...theme } },
        bookError: '',
        adv: { model: clone(adv), target: 'kubejs', folder: 'advancements', supported: true, kubejs: true, global: null, worlds: ['Новый мир'], files: [] },
      };
    },
    async save(_slug: string, model: Book): Promise<SaveResult> {
      await wait(400);
      undo ??= { book: clone(saved), adv: clone(adv) };
      const ids: Record<string, string> = {};
      const fix = (id: string) => (id.startsWith('new:') ? (ids[id] ??= realId()) : id);
      const m = clone(model);
      if (m.theme) theme = Object.fromEntries(Object.entries(m.theme.values).filter(([, v]) => v));
      delete m.theme;
      for (const c of m.chapters) {
        c.id = fix(c.id);
        if (!c.filename) c.filename = c.title.toLowerCase().replace(/[^a-z0-9а-яё]+/gi, '_');
        for (const x of c.quests) {
          x.id = fix(x.id);
          x.deps = x.deps.map(fix);
          x.tasks.forEach((t) => (t.id = fix(t.id)));
          x.rewards.forEach((r) => (r.id = fix(r.id)));
        }
      }
      const changed = m.chapters.filter((c, i) => JSON.stringify(c) !== JSON.stringify(saved.chapters[i])).map((c) => `config/ftbquests/quests/chapters/${c.filename}.snbt`);
      book = m;
      saved = clone(m);
      return { files: changed, changes: changed.map((f) => `Глава ${f.split('/').pop()}`), ids, snapshotId: 'mock-snapshot' };
    },
    async create(_slug: string): Promise<void> {
      await wait();
    },
    async undo(_slug: string): Promise<string[]> {
      await wait(300);
      if (!undo) throw new Error('Откатывать нечего: Студия ещё ничего не меняла в квестах.');
      book = undo.book;
      saved = clone(book);
      adv = undo.adv;
      undo = null;
      return ['config/ftbquests/quests/chapters/iron_age.snbt'];
    },
    async items(_slug: string, text: string, filter = '', offset = 0, limit = 60): Promise<ItemPage> {
      await wait(120);
      const t = text.trim().toLowerCase();
      const hits = ITEMS.filter(([id, name]) => (!filter || id.startsWith(`${filter}:`)) && (!t || id.includes(t) || name.toLowerCase().includes(t)));
      const tags = t.length >= 2 && 'c:ingots/iron'.includes(t.replace(/^#/, '')) ? [{ id: '#c:ingots/iron', tagSize: 3, items: ['minecraft:iron_ingot'] }] : [];
      const rows = [...hits.map(([id]) => ({ id })), ...tags];
      return { total: rows.length, rows: rows.slice(offset, offset + limit), names: NAMES };
    },
    async names(_slug: string, ids: string[]): Promise<Record<string, string>> {
      return Object.fromEntries(ids.filter((i) => NAMES[i]).map((i) => [i, NAMES[i]]));
    },
    async icons(_slug: string, ids: string[]): Promise<Record<string, string>> {
      await wait(200);
      const up = (i: string) => uploads[i] ?? uploads[i.replace(/^tex:/, '')];
      return Object.fromEntries(ids.filter((i) => up(i)).map((i) => [i, up(i)]));
    },
    async registry(_slug: string): Promise<Registry> {
      await wait(250);
      return REGISTRY;
    },
    async iconPut(_slug: string, title: string, png: Uint8Array, kind = 'icon'): Promise<{ texture?: string; font?: string; place: string }> {
      await wait(150);
      const name = title.toLowerCase().replace(/[^a-z0-9]+/g, '_').slice(0, 24) || 'icon';
      if (kind === 'font') {
        uploads['list:fonts'] = 'data:application/json;base64,' + btoa(JSON.stringify([`vorda_studio:${name}`]));
        return { font: `vorda_studio:${name}`, place: 'kubejs/assets' };
      }
      const texture = `vorda_studio:textures/studio/${name}_${png.length.toString(16)}.png`;
      let bin = '';
      png.forEach((b) => (bin += String.fromCharCode(b)));
      uploads[texture] = `data:image/png;base64,${btoa(bin)}`;
      return { texture, place: 'kubejs/assets' };
    },
    async draft(_slug: string, o: DraftOptions): Promise<Chapter> {
      await wait(500);
      const mod = ITEMS.filter(([id]) => id.startsWith(`${o.namespace}:`));
      if (!mod.length) throw new Error(`У мода «${o.namespace}» в этой сборке нет рецептов с его предметами — черновик собрать не из чего.`);
      const quests: Quest[] = mod.slice(0, o.size).map(([id], i) => ({
        id: `new:d:${id}`,
        x: i * 2,
        y: (i % 2) * 1.5,
        size: 1,
        shape: '',
        title: '',
        subtitle: '',
        description: i + 1 < mod.length ? [`${o.russian ? 'Нужно для' : 'Used for'}: ${NAMES[mod[i + 1][0]]}.`] : [],
        deps: i ? [`new:d:${mod[i - 1][0]}`] : [],
        icon: null,
        optional: false,
        hideLines: false,
        tasks: [{ id: `new:dt${i}`, type: 'item', item: { id, count: 1 }, count: 1, target: '', title: '' }],
        rewards: o.rewards ? [{ id: `new:dr${i}`, type: 'xp', item: null, count: (o.rewards === 1 ? 10 : 25) * (i + 1), command: '', table: '', title: '' }] : [],
      }));
      return { id: 'new:draft', filename: '', title: o.title || o.namespace, subtitle: [], group: '', icon: { id: mod[0][0], count: 1 }, order: 9999, defaultShape: '', quests };
    },
    async advSave(_slug: string, model: AdvModel, target: string): Promise<AdvSaveResult> {
      await wait(300);
      undo ??= { book: clone(saved), adv: clone(adv) };
      adv = clone(model);
      const written = model.tabs.flatMap((t) => [`kubejs/data/vorda_studio/advancements/${t.id}/root.json`, ...t.advs.map((a) => `kubejs/data/vorda_studio/advancements/${t.id}/${a.id}.json`)]);
      return { target: target === 'auto' ? 'kubejs' : target, written, removed: [], snapshotId: 'mock-snapshot' };
    },
  };
}
