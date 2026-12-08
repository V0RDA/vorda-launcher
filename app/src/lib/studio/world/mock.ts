// Студия: world — мок для браузерного превью (скриншоты владельцу). Сборка «Мельница в тумане», Fabric 1.21.1.
// Рельеф и мельница — процедурные (без картинок): тот же VMUW-вид, что даёт ядро, только собранный здесь.
import { decodeVmuw, type WorldPreview, type WorldTile } from '$lib/museum/world';
import { colorLook } from '$lib/museum/demo';
import type { BlockLook, Look } from '$lib/museum/api';
import type { ItemPage, MuseumItem, Picked, PlayPrep, SaveReport, SaveInfo, WorldConfig, WorldState } from './types';
import { DEFAULT_CONFIG } from './types';
import { footprint } from './map';

const wait = (ms: number) => new Promise((r) => setTimeout(r, ms));

/** Названия правил из ru_ru 1.21.1 — как их отдаёт ядро */
const RULE_NAMES: Record<string, string> = {
  doDaylightCycle: 'Смена дня и ночи',
  doWeatherCycle: 'Изменения погоды',
  keepInventory: 'Сохранение инвентаря при смерти',
  doMobSpawning: 'Появление мобов',
  mobGriefing: 'Разрушительные действия мобов',
  doFireTick: 'Распространение огня',
  doInsomnia: 'Появление фантомов',
  doImmediateRespawn: 'Мгновенное возрождение',
  announceAdvancements: 'Оповещения о достижениях',
  naturalRegeneration: 'Регенерация здоровья',
  randomTickSpeed: 'Частота случайных тактов',
};

/** Каталог предметов сборки для превью: id, русское и английское название */
const ITEMS: [string, string, string][] = [
  ['minecraft:bread', 'Хлеб', 'Bread'],
  ['minecraft:lantern', 'Фонарь', 'Lantern'],
  ['minecraft:compass', 'Компас', 'Compass'],
  ['minecraft:torch', 'Факел', 'Torch'],
  ['minecraft:wooden_hoe', 'Деревянная мотыга', 'Wooden Hoe'],
  ['minecraft:wheat_seeds', 'Семена пшеницы', 'Wheat Seeds'],
  ['minecraft:iron_pickaxe', 'Железная кирка', 'Iron Pickaxe'],
  ['minecraft:diamond', 'Алмаз', 'Diamond'],
  ['minecraft:diamond_sword', 'Алмазный меч', 'Diamond Sword'],
  ['minecraft:oak_log', 'Дубовое бревно', 'Oak Log'],
  ['minecraft:cooked_beef', 'Стейк', 'Steak'],
  ['minecraft:map', 'Пустая карта', 'Empty Map'],
  ['farmersdelight:flint_knife', 'Кремнёвый нож', 'Flint Knife'],
  ['farmersdelight:cooking_pot', 'Кастрюля', 'Cooking Pot'],
  ['farmersdelight:straw', 'Солома', 'Straw'],
  ['tallcrops:tall_wheat', '', 'Tall Wheat'],
  ['minecraft:chest', 'Сундук', 'Chest'],
  ['minecraft:barrel', 'Бочка', 'Barrel'],
  ['minecraft:furnace', 'Печь', 'Furnace'],
  ['minecraft:ladder', 'Лестница', 'Ladder'],
  ['minecraft:oak_planks', 'Дубовые доски', 'Oak Planks'],
  ['minecraft:spruce_planks', 'Еловые доски', 'Spruce Planks'],
  ['minecraft:oak_stairs', 'Дубовые ступени', 'Oak Stairs'],
  ['minecraft:oak_slab', 'Дубовая плита', 'Oak Slab'],
  ['minecraft:spruce_door', 'Еловая дверь', 'Spruce Door'],
  ['minecraft:glass', 'Стекло', 'Glass'],
  ['minecraft:stone_bricks', 'Каменные кирпичи', 'Stone Bricks'],
  ['minecraft:cobblestone', 'Булыжник', 'Cobblestone'],
  ['minecraft:hay_block', 'Сноп сена', 'Hay Bale'],
  ['minecraft:white_wool', 'Белая шерсть', 'White Wool'],
  ['farmersdelight:rice_bale', 'Тюк риса', 'Rice Bale'],
];
/** Блоки сборки (ядро: kind blocks — blockstates игры и модов) */
const BLOCKS = ['minecraft:chest', 'minecraft:barrel', 'minecraft:furnace', 'minecraft:ladder', 'minecraft:oak_planks', 'minecraft:spruce_planks', 'minecraft:oak_stairs', 'minecraft:oak_slab', 'minecraft:spruce_door', 'minecraft:glass', 'minecraft:stone_bricks', 'minecraft:cobblestone', 'minecraft:hay_block', 'minecraft:white_wool', 'minecraft:torch', 'minecraft:wall_torch', 'minecraft:lantern', 'minecraft:oak_log', 'minecraft:stone', 'minecraft:dirt', 'minecraft:grass_block', 'minecraft:spruce_log', 'minecraft:dark_oak_planks', 'farmersdelight:rice_bale', 'farmersdelight:cooking_pot'];
const NAMES = Object.fromEntries(ITEMS.filter((i) => i[1]).map(([id, ru]) => [id, ru]));

function rng(seed: number) {
  let s = seed | 0;
  return () => {
    s = (s + 0x6d2b79f5) | 0;
    let t = Math.imul(s ^ (s >>> 15), 1 | s);
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}
function noise(seed: number) {
  const r = rng(seed);
  const g = new Float32Array(257 * 257).map(() => r());
  const vn = (x: number, y: number) => {
    const xi = Math.floor(x), yi = Math.floor(y), fx = x - xi, fy = y - yi;
    const at = (a: number, b: number) => g[((yi + b) & 255) * 257 + ((xi + a) & 255)];
    const u = fx * fx * (3 - 2 * fx), v = fy * fy * (3 - 2 * fy);
    return (at(0, 0) * (1 - u) + at(1, 0) * u) * (1 - v) + (at(0, 1) * (1 - u) + at(1, 1) * u) * v;
  };
  return (x: number, y: number) => {
    let s = 0, a = 0.5, f = 1;
    for (let o = 0; o < 4; o++) {
      s += a * vn(x * f, y * f);
      a *= 0.5;
      f *= 2;
    }
    return s;
  };
}

/** Воксели (палитра + индексы) → WorldPreview плитками 64. */
function toPreview(sx: number, sy: number, sz: number, palette: string[], at: (x: number, y: number, z: number) => number, mc = '1.21.1'): WorldPreview {
  const tiles: WorldTile[] = [];
  for (let oz = 0; oz < sz; oz += 64)
    for (let ox = 0; ox < sx; ox += 64) {
      const [tx, tz] = [Math.min(64, sx - ox), Math.min(64, sz - oz)];
      const ty = Math.min(64, sy);
      const indices = new Uint16Array(tx * ty * tz);
      let blocks = 0;
      for (let y = 0; y < ty; y++)
        for (let z = 0; z < tz; z++)
          for (let x = 0; x < tx; x++) {
            const v = at(ox + x, y, oz + z);
            if (v) blocks++;
            indices[(y * tz + z) * tx + x] = v;
          }
      if (blocks) tiles.push({ ox, oy: 0, oz, lod: 1, build: { sx: tx, sy: ty, sz: tz, title: '', mc, palette, indices, blocks } });
    }
  return { ax: sx, ay: sy, az: sz, spawn: [sx >> 1, sy - 1, sz >> 1], tiles };
}

const PAL = ['minecraft:air', 'minecraft:grass_block', 'minecraft:dirt', 'minecraft:stone', 'minecraft:wheat[age=7]', 'minecraft:dirt_path', 'minecraft:spruce_log[axis=y]', 'minecraft:spruce_leaves', 'minecraft:water', 'minecraft:stone_bricks', 'minecraft:dark_oak_planks', 'minecraft:white_wool', 'minecraft:farmland', 'minecraft:cobblestone'];
const I = Object.fromEntries(PAL.map((p, i) => [p.replace(/\[.*$/, '').replace('minecraft:', ''), i])) as Record<string, number>;

/** «Мельница в тумане»: 96×40×96 — поле, тропа, ели, мельница в центре (как сцена ИИ-строителя). */
function millScene(): WorldPreview {
  const S = 96, H = 40, n = noise(7);
  const hm = (x: number, z: number) => {
    const d = Math.hypot(x - S / 2, z - S / 2);
    return Math.round(10 + n(x / 30, z / 30) * 8 + Math.max(0, 5 - d / 6));
  };
  const tree = new Set<number>();
  const r = rng(3);
  for (let i = 0; i < 40; i++) {
    const x = Math.floor(r() * S), z = Math.floor(r() * S);
    if (Math.hypot(x - S / 2, z - S / 2) > 36) tree.add(z * S + x);
  }
  return toPreview(S, H, S, PAL, (x, y, z) => {
    const h = hm(x, z);
    const d = Math.hypot(x - S / 2, z - S / 2);
    const [mx, mz] = [x - S / 2, z - S / 2];
    // мельница: башня 9×9, кровля, крылья на южной стене
    if (Math.abs(mx) <= 4 && Math.abs(mz) <= 4 && y > h && y <= h + 14 && (Math.abs(mx) === 4 || Math.abs(mz) === 4)) return y % 5 === 0 ? I.dark_oak_planks : I.stone_bricks;
    if (y > h + 14 && y <= h + 18) {
      const k = y - h - 14;
      if (Math.abs(mx) <= 4 - k && Math.abs(mz) <= 4 - k) return I.dark_oak_planks;
    }
    if (mz === 5 && y > h + 3 && y < h + 22 && (mx === 0 || y === h + 12) && Math.abs(mx) < 10) return I.white_wool;
    if (y < h - 3) return I.stone;
    if (y < h) return I.dirt;
    const path = Math.abs(z - 70 + Math.sin(x / 9) * 4) < 1.6 && x < 60;
    if (y === h) return h < 9 ? I.water : path ? I.dirt_path : d > 10 && d < 34 && Math.abs(mx) < 34 ? I.farmland : I.grass_block;
    if (y === h + 1 && d > 10 && d < 34 && Math.abs(mx) < 34 && !path && h >= 9) return I.wheat;
    if (tree.has(z * S + x) && y > h && y < h + 5) return I.spruce_log;
    for (const t of tree) {
      const tx = t % S, tz = Math.floor(t / S);
      if (Math.abs(tx - x) + Math.abs(tz - z) <= 2 - (y - hm(tx, tz) - 4) / 2 && y >= hm(tx, tz) + 4 && y < hm(tx, tz) + 8) return I.spruce_leaves;
    }
    return 0;
  });
}

/** «Остров» — свой мир автора: песок, вода и холм. */
function islandWorld(): WorldPreview {
  const S = 128, H = 48, n = noise(11);
  const P = ['minecraft:air', 'minecraft:grass_block', 'minecraft:sand', 'minecraft:water', 'minecraft:stone', 'minecraft:oak_log[axis=y]', 'minecraft:oak_leaves'];
  return toPreview(S, H, S, P, (x, z0, z) => {
    const y = z0;
    const d = Math.hypot(x - S / 2, z - S / 2) / (S / 2);
    const h = Math.round(14 + (1 - d) * 18 + n(x / 20, z / 20) * 6 - 6);
    if (y <= 14 && y > h) return 3;
    if (y < h - 2) return 4;
    if (y <= h) return h <= 16 ? 2 : 1;
    if ((x * 7 + z * 13) % 97 === 0 && h > 18 && y < h + 5) return 5;
    return 0;
  });
}

const MOD_WARN = 'В постройке блоки мода tallcrops — в сборке его нет, игра заменит их воздухом.';

export function createMock() {
  const worlds: SaveInfo[] = [
    { folder: 'Остров', name: 'Остров', bytes: 84e6, studio: false },
    { folder: 'redstone-test', name: 'Тест редстоуна', bytes: 12e6, studio: false },
  ];
  const museum: MuseumItem[] = [
    { id: 'mill-pack/chapel', title: 'Часовня', size: [31, 40, 22], blocks: 9120 },
    { id: 'mill-pack/lighthouse', title: 'Маяк на скале', size: [18, 52, 18], blocks: 6100 },
  ];
  let config: WorldConfig | null = {
    ...DEFAULT_CONFIG,
    version: 3,
    name: 'Мельница в тумане',
    source: { kind: 'ai', reference: 'mill.zip', title: 'Мельница в тумане', size: [96, 40, 96], blocks: 112_400 },
    place: [-48, 52, -48],
    spawn: [4, 63, 22],
    yaw: 180,
    seed: '-4172144997902289642',
    dayTime: 13000,
    rules: { doDaylightCycle: false, doWeatherCycle: false, keepInventory: true },
    kit: [
      { id: 'minecraft:lantern', count: 1 },
      { id: 'minecraft:bread', count: 8 },
      { id: 'minecraft:compass', count: 1 },
    ],
  };
  let played = { folder: 'melnitsa-v-tumane', version: 2, exists: true };
  // настоящая мельница ИИ-строителя 192×62×192 и слой правок из проверки в игре (кадр «предпросмотр / игра»):
  // localStorage vorda.mock.world.mill = 1, файлы public/mock/studio-mill.vmuw и studio-mill-edits.json (в сборку не идут)
  const realMill = !!globalThis.localStorage?.getItem('vorda.mock.world.mill');
  // пустая карта сборки (первый вход): localStorage vorda.mock.world.empty = 1
  if (globalThis.localStorage?.getItem('vorda.mock.world.empty')) config = null;
  let cache: { mill?: WorldPreview; island?: WorldPreview } = {};
  return {
    async get(): Promise<WorldState> {
      await wait(120);
      if (realMill && config && !config.edits.length) {
        const r = await fetch('/mock/studio-mill-edits.json').catch(() => null);
        if (r?.ok) config = { ...config, source: { ...config.source, size: [192, 62, 192], blocks: 438_528 }, place: [-96, 64, -96], edits: await r.json() };
      }
      return { config, mc: '1.21.1', loader: 'fabric', supportsStructure: true, supportsSurface: true, supportsRules: true, worlds, museum, templateBytes: config ? 1_420_000 : null, played, canUndo: true, ruleNames: RULE_NAMES };
    },
    async pick(_slug: string, kind: string, reference: string, name: string, _data: string | null = null): Promise<Picked> {
      await wait(400);
      if (kind === 'world') return { source: { kind: 'world', reference, title: worlds.find((w) => w.folder === reference)?.name ?? reference, size: [0, 0, 0], blocks: 0 }, mode: 'template', place: [0, 64, 0], spawn: [2, 33, -6], yaw: 180, parts: 0, warnings: [] };
      const m = museum.find((b) => b.id === reference);
      const size: [number, number, number] = m?.size ?? [96, 40, 96];
      const title = m?.title ?? (name.replace(/\.[^.]+$/, '') || 'Постройка');
      return { source: { kind: kind as Picked['source']['kind'], reference: reference || name, title, size, blocks: m?.blocks ?? 112_400 }, mode: 'structure', place: [-(size[0] >> 1), 64, -(size[2] >> 1)], spawn: [0, 64, (size[2] >> 1) + 3], yaw: 180, parts: Math.ceil(size[0] / 48) * Math.ceil(size[1] / 48) * Math.ceil(size[2] / 48), warnings: kind === 'ai' ? [MOD_WARN] : [] };
    },
    async preview(_slug: string, kind: string, _world: string | null, rotation: number) {
      await wait(200);
      if (kind === 'world') {
        const world = (cache.island ??= islandWorld());
        return { world, origin: [-64, 0, -64] as [number, number, number], size: [world.ax, world.ay, world.az] as [number, number, number] };
      }
      if (realMill && !cache.mill) {
        const r = await fetch('/mock/studio-mill.vmuw').catch(() => null);
        if (r?.ok) cache.mill = await decodeVmuw(new Uint8Array(await r.arrayBuffer()));
      }
      const world = (cache.mill ??= millScene());
      const [w, l] = footprint([world.ax, world.ay, world.az], rotation);
      return { world, origin: [0, 0, 0] as [number, number, number], size: [w, world.ay, l] as [number, number, number] };
    },
    /** Вид блоков: в браузере игры нет — цвета; для кадров разработки — public/mock/studio-look.json
     *  (снят с client.jar 1.20.1 скриптом из docs/reports/studio-world, в сборку не идёт). */
    async look(_slug: string, palette: string[]): Promise<Look> {
      await wait(120);
      const r = await fetch('/mock/studio-look.json').catch(() => null);
      const ct = r?.headers.get('content-type') ?? '';
      if (!r?.ok || !ct.includes('json')) return colorLook(palette) as Look;
      const d = (await r.json()) as { textures: string[]; looks: Record<string, BlockLook> };
      const colors = colorLook(palette).blocks;
      return { textures: d.textures, blocks: palette.map((s, i) => d.looks[s] ?? d.looks[s.replace(/\[.*$/, '')] ?? colors[i]), source: '1.20.1', missing: 0 };
    },
    async blocks(): Promise<string[]> {
      await wait(150);
      return BLOCKS;
    },
    async save(_slug: string, cfg: WorldConfig): Promise<SaveReport> {
      await wait(700);
      config = { ...cfg, version: (config?.version ?? 0) + 1, seed: cfg.seed || '-4172144997902289642' };
      return {
        config,
        templateBytes: cfg.mode === 'template' ? 61_300_000 : 1_420_000,
        parts: cfg.mode === 'template' ? 0 : 8,
        warnings: cfg.mode === 'structure' && cfg.source.kind === 'ai' ? [MOD_WARN] : [],
        snapshotId: 'pack-1765100000000',
        changed: [`vorda-studio/world/config.json — настройки мира, версия карты ${config.version}`, `vorda-studio/world/template.zip — стартовый мир`],
      };
    },
    async play(_slug: string, choice: 'keep' | 'new' | null): Promise<PlayPrep> {
      await wait(300);
      const v = config?.version ?? 1;
      if (played.version < v && !choice) return { status: 'update', world: played.folder, name: config?.name ?? '', created: false, haveVersion: played.version, newVersion: v };
      if (choice === 'new') played = { folder: `${played.folder}-2`, version: v, exists: true };
      else played = { ...played, version: v };
      return { status: 'ready', world: played.folder, name: config?.name ?? '', created: choice === 'new', haveVersion: played.version, newVersion: v };
    },
    async undo() {
      await wait(400);
      return 'pack-1765100000000';
    },
    async remove() {
      await wait(300);
      config = null;
      return 'pack-1765100000000';
    },
    async items(_slug: string, text: string, offset = 0, limit = 40): Promise<ItemPage> {
      await wait(120);
      const q = text.trim().toLowerCase();
      const rows = ITEMS.filter(([id, ru, en]) => !q || id.includes(q) || ru.toLowerCase().includes(q) || en.toLowerCase().includes(q)).map(([id]) => ({ id }));
      return { total: rows.length, rows: rows.slice(offset, offset + limit), names: NAMES };
    },
    async names(_slug: string, ids: string[]): Promise<Record<string, string>> {
      return Object.fromEntries(ids.filter((id) => NAMES[id]).map((id) => [id, NAMES[id]]));
    },
    async icons(_slug: string, _ids: string[]): Promise<Record<string, string>> {
      // в превью без JAR игры — серые слоты
      await wait(300);
      return {};
    },
  };
}
