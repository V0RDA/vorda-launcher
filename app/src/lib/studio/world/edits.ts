// Слой правок в 3D-предпросмотре постройки (ядро: src-tauri/src/studio_world/edits.rs). Без DOM — покрыт vitest.
// Правки хранятся в системе исходной постройки (без поворота): игра поворачивает их сама при `place template`.
// Предпросмотр показан с поворотом, поэтому здесь — перевод «вид ↔ исходник» для мест и состояний блоков.

export interface SlotItem {
  slot: number;
  id: string;
  count: number;
}
export interface EditOp {
  /** углы коробки включительно, в системе исходной постройки */
  from: [number, number, number];
  to: [number, number, number];
  /** состояние блока; '' — убрать (воздух) */
  state: string;
  items: SlotItem[];
  loot: string;
}
export interface EditGroup {
  /** устойчивый ключ (Студия вдвоём: двое правят разные группы без конфликта) */
  key?: string;
  label: string;
  on: boolean;
  ops: EditOp[];
}

export type V3 = [number, number, number];

/** Ключ нового элемента: 12 символов [a-z0-9] (ядро принимает до 32, [A-Za-z0-9_-]). */
export const newKey = () => (Date.now().toString(36) + Math.random().toString(36).slice(2)).slice(-12);
export const MAX_OPS = 5000;
export const MAX_BOX = 64 * 64 * 64;
export const REMOVED = 'minecraft:cave_air';

// --- состояния блоков

export function parseState(s: string): { name: string; props: Record<string, string> } {
  const i = s.indexOf('[');
  if (i < 0) return { name: s, props: {} };
  const props: Record<string, string> = {};
  for (const kv of s.slice(i + 1, -1).split(',')) {
    const [k, v] = kv.split('=');
    if (k && v !== undefined) props[k.trim()] = v.trim();
  }
  return { name: s.slice(0, i), props };
}
export function formatState(name: string, props: Record<string, string>): string {
  const keys = Object.keys(props).sort();
  return keys.length ? `${name}[${keys.map((k) => `${k}=${props[k]}`).join(',')}]` : name;
}
export const nameOfState = (s: string) => parseState(s).name;

const CW = ['north', 'east', 'south', 'west'];
/** Поворот состояния по часовой на q×90° (как CLOCKWISE_90 в игре): facing, axis, rotation (таблички, головы). */
export function rotState(s: string, q: number): string {
  q = ((q % 4) + 4) % 4;
  if (!q || !s.includes('[')) return s;
  const { name, props } = parseState(s);
  const p = { ...props };
  const i = CW.indexOf(p.facing ?? '');
  if (i >= 0) p.facing = CW[(i + q) % 4];
  if (q % 2 && (p.axis === 'x' || p.axis === 'z')) p.axis = p.axis === 'x' ? 'z' : 'x';
  if (p.rotation !== undefined && /^\d+$/.test(p.rotation)) p.rotation = String((Number(p.rotation) + 4 * q) % 16);
  for (const side of ['north', 'east', 'south', 'west']) if (side in props) delete p[side];
  for (const side of ['north', 'east', 'south', 'west']) if (side in props) p[CW[(CW.indexOf(side) + q) % 4]] = props[side];
  return formatState(name, p);
}

/** Место в предпросмотре (повёрнутом) ↔ место в исходнике. `vs` — размеры вида (x, y, z). */
export function toSource(p: V3, q: number, vs: V3): V3 {
  q = ((q % 4) + 4) % 4;
  const [a, y, b] = p;
  // размеры исходника: при нечётном повороте x и z меняются местами
  const [sx, sz] = q % 2 ? [vs[2], vs[0]] : [vs[0], vs[2]];
  if (q === 1) return [b, y, sz - 1 - a];
  if (q === 2) return [sx - 1 - a, y, sz - 1 - b];
  if (q === 3) return [sx - 1 - b, y, a];
  return [a, y, b];
}
export function toView(p: V3, q: number, vs: V3): V3 {
  q = ((q % 4) + 4) % 4;
  const [x, y, z] = p;
  const [sx, sz] = q % 2 ? [vs[2], vs[0]] : [vs[0], vs[2]];
  if (q === 1) return [sz - 1 - z, y, x];
  if (q === 2) return [sx - 1 - x, y, sz - 1 - z];
  if (q === 3) return [z, y, sx - 1 - x];
  return [x, y, z];
}

// --- контейнеры и таблицы добычи (тот же белый список, что в ядре)

export function containerSlots(state: string): number {
  const n = nameOfState(state);
  if (/^minecraft:(chest|trapped_chest|barrel)$/.test(n)) return 27;
  if (/^minecraft:(furnace|smoker|blast_furnace)$/.test(n)) return 3;
  if (n === 'minecraft:hopper') return 5;
  if (/^minecraft:(dispenser|dropper)$/.test(n)) return 9;
  return 0;
}
export const FURNACE_SLOTS = ['Что плавить', 'Топливо', 'Готовое'];

export const LOOT: [string, string][] = [
  ['chests/village/village_plains_house', 'Дом в деревне'],
  ['chests/village/village_taiga_house', 'Дом в таёжной деревне'],
  ['chests/village/village_weaponsmith', 'Оружейник'],
  ['chests/village/village_toolsmith', 'Инструментальщик'],
  ['chests/village/village_armorer', 'Бронник'],
  ['chests/village/village_butcher', 'Мясник'],
  ['chests/village/village_cartographer', 'Картограф'],
  ['chests/village/village_temple', 'Храм в деревне'],
  ['chests/simple_dungeon', 'Подземелье'],
  ['chests/abandoned_mineshaft', 'Заброшенная шахта'],
  ['chests/desert_pyramid', 'Пустынный храм'],
  ['chests/jungle_temple', 'Храм в джунглях'],
  ['chests/igloo_chest', 'Иглу'],
  ['chests/shipwreck_supply', 'Затонувший корабль: припасы'],
  ['chests/shipwreck_treasure', 'Затонувший корабль: сокровища'],
  ['chests/buried_treasure', 'Зарытый клад'],
  ['chests/pillager_outpost', 'Аванпост разбойников'],
  ['chests/ruined_portal', 'Разрушенный портал'],
  ['chests/stronghold_corridor', 'Крепость: коридор'],
  ['chests/woodland_mansion', 'Лесной особняк'],
  ['chests/spawn_bonus_chest', 'Бонусный сундук'],
];

const BANNED = /command_block|(^|:)(structure_block|jigsaw|structure_void|debug_stick|knowledge_book)$/;
export const banned = (id: string) => BANNED.test(id);

// --- как ставится блок: состояние по грани и взгляду (как в игре, упрощённо)

export type Dir = 'north' | 'east' | 'south' | 'west' | 'up' | 'down';
const OPP: Record<Dir, Dir> = { north: 'south', south: 'north', east: 'west', west: 'east', up: 'down', down: 'up' };
/** Грань по нормали луча: нормаль (0,1,0) — верх и т. д. */
export function dirOf(n: V3): Dir {
  if (n[1] > 0) return 'up';
  if (n[1] < 0) return 'down';
  if (n[0] > 0) return 'east';
  if (n[0] < 0) return 'west';
  return n[2] > 0 ? 'south' : 'north';
}
/** Куда смотрит камера по горизонтали. */
export function lookDir(forward: V3): Exclude<Dir, 'up' | 'down'> {
  return Math.abs(forward[0]) > Math.abs(forward[2]) ? (forward[0] > 0 ? 'east' : 'west') : forward[2] > 0 ? 'south' : 'north';
}

/** Настенный вариант (факел, табличка, флаг, голова), если он есть среди блоков. */
export function wallVariant(id: string, has: (id: string) => boolean): string | null {
  const [ns, path] = id.includes(':') ? id.split(':') : ['minecraft', id];
  let w: string | null = null;
  if (path === 'torch') w = 'wall_torch';
  else if (/_torch$/.test(path)) w = path.replace(/_torch$/, '_wall_torch');
  else if (/_sign$/.test(path) && !/hanging/.test(path)) w = path.replace(/_sign$/, '_wall_sign');
  else if (/_banner$/.test(path)) w = path.replace(/_banner$/, '_wall_banner');
  else if (/_(head|skull)$/.test(path)) w = path.replace(/_(head|skull)$/, '_wall_$1');
  return w && has(`${ns}:${w}`) ? `${ns}:${w}` : null;
}

/** Блоки, которые ставим со своим состоянием; остальное — как есть. Возвращает [сдвиг, состояние] — у двери два. */
export function placeStates(id: string, face: Dir, look: Exclude<Dir, 'up' | 'down'>, has: (id: string) => boolean, upper = false): [V3, string][] {
  const path = id.split(':')[1] ?? id;
  const toward = OPP[look] as Exclude<Dir, 'up' | 'down'>; // «лицом к игроку»
  const side = face !== 'up' && face !== 'down';
  if (side) {
    const wall = wallVariant(id, has);
    if (wall) return [[[0, 0, 0], formatState(wall, { facing: face })]];
  }
  if (path === 'ladder' || path === 'vine') return side ? [[[0, 0, 0], path === 'ladder' ? formatState(id, { facing: face, waterlogged: 'false' }) : id]] : [];
  if (/_stairs$/.test(path)) return [[[0, 0, 0], formatState(id, { facing: look, half: face === 'down' || upper ? 'top' : 'bottom', shape: 'straight', waterlogged: 'false' })]];
  if (/_slab$/.test(path)) return [[[0, 0, 0], formatState(id, { type: face === 'down' || upper ? 'top' : 'bottom', waterlogged: 'false' })]];
  if (/_door$/.test(path))
    return [
      [[0, 0, 0], formatState(id, { facing: look, half: 'lower', hinge: 'left', open: 'false', powered: 'false' })],
      [[0, 1, 0], formatState(id, { facing: look, half: 'upper', hinge: 'left', open: 'false', powered: 'false' })],
    ];
  if (/_trapdoor$/.test(path)) return [[[0, 0, 0], formatState(id, { facing: toward, half: face === 'down' || upper ? 'top' : 'bottom', open: 'false', powered: 'false', waterlogged: 'false' })]];
  if (/(_log|_wood|_stem|_hyphae|^basalt|pillar|^hay_block|_bone_block|^bone_block|^chain|^iron_chain)$/.test(path) || /^(stripped_|polished_basalt|quartz_pillar|purpur_pillar)/.test(path)) {
    const axis = face === 'up' || face === 'down' ? 'y' : face === 'east' || face === 'west' ? 'x' : 'z';
    return [[[0, 0, 0], formatState(id, path.includes('chain') ? { axis, waterlogged: 'false' } : { axis })]];
  }
  if (/^(chest|trapped_chest)$/.test(path)) return [[[0, 0, 0], formatState(id, { facing: toward, type: 'single', waterlogged: 'false' })]];
  if (/^(furnace|smoker|blast_furnace)$/.test(path)) return [[[0, 0, 0], formatState(id, { facing: toward, lit: 'false' })]];
  if (/^(barrel|dispenser|dropper|observer)$/.test(path)) return [[[0, 0, 0], formatState(id, path === 'barrel' ? { facing: face === 'down' ? 'down' : face === 'up' ? 'up' : face, open: 'false' } : { facing: toward, triggered: 'false' })]];
  if (path === 'hopper') return [[[0, 0, 0], formatState(id, { facing: 'down', enabled: 'true' })]];
  if (/_fence_gate$/.test(path)) return [[[0, 0, 0], formatState(id, { facing: look, in_wall: 'false', open: 'false', powered: 'false' })]];
  if (/(^|_)(carved_pumpkin|jack_o_lantern|anvil|loom|stonecutter|lectern|grindstone|_glazed_terracotta|beehive|bee_nest)$/.test(path)) return [[[0, 0, 0], formatState(id, { facing: toward })]];
  if (/(^lantern|_lantern)$/.test(path)) return [[[0, 0, 0], formatState(id, { hanging: face === 'down' ? 'true' : 'false', waterlogged: 'false' })]];
  if (/_bed$/.test(path)) {
    const d: Record<string, V3> = { north: [0, 0, -1], south: [0, 0, 1], east: [1, 0, 0], west: [-1, 0, 0] };
    return [
      [[0, 0, 0], formatState(id, { facing: look, part: 'foot', occupied: 'false' })],
      [d[look], formatState(id, { facing: look, part: 'head', occupied: 'false' })],
    ];
  }
  return [[[0, 0, 0], id]];
}

/** Повернуть выбранный блок на 90° по часовой (кнопка R) — facing, axis, rotation. */
export const turn = (state: string) => {
  const { props } = parseState(state);
  if (props.facing === 'up' || props.facing === 'down') return formatState(nameOfState(state), { ...props, facing: props.facing === 'up' ? 'down' : 'north' });
  if (props.axis === 'y') return formatState(nameOfState(state), { ...props, axis: 'x' });
  return rotState(state, 1);
};
/** Верх/низ: ступени, плиты, люки. */
export function flip(state: string): string {
  const { name, props } = parseState(state);
  if (props.half === 'top' || props.half === 'bottom') return formatState(name, { ...props, half: props.half === 'top' ? 'bottom' : 'top' });
  if (props.type === 'top' || props.type === 'bottom') return formatState(name, { ...props, type: props.type === 'top' ? 'bottom' : 'top' });
  return state;
}

// --- кисти

/** Линия между двумя клетками (3D Брезенхэм), включая концы. */
export function line(a: V3, b: V3): V3[] {
  const d = [0, 1, 2].map((i) => b[i] - a[i]);
  const n = Math.max(...d.map(Math.abs));
  if (!n) return [[...a] as V3];
  const out: V3[] = [];
  const seen = new Set<string>();
  for (let t = 0; t <= n; t++) {
    const p = [0, 1, 2].map((i) => Math.round(a[i] + (d[i] * t) / n)) as V3;
    const k = p.join(',');
    if (!seen.has(k)) {
      seen.add(k);
      out.push(p);
    }
  }
  return out;
}
export const boxVolume = (a: V3, b: V3) => [0, 1, 2].reduce((s, i) => s * (Math.abs(a[i] - b[i]) + 1), 1);

/** Операции вида (место в предпросмотре) → правка в системе исходника. Заливка — одна операция-коробка. */
export function opFromView(from: V3, to: V3, state: string, q: number, vs: V3, extra: Partial<EditOp> = {}): EditOp {
  const a = toSource(from, q, vs);
  const b = toSource(to, q, vs);
  return { from: a, to: b, state: state ? rotState(state, -q) : '', items: [], loot: '', ...extra };
}

export const opsCount = (groups: EditGroup[]) => groups.reduce((s, g) => s + g.ops.length, 0);

/** Подпись группы для списка правок. */
export function sizeText(a: V3, b: V3) {
  return [0, 2, 1].map((i) => Math.abs(a[i] - b[i]) + 1).join('×');
}

/** Все клетки включённых правок в системе вида: место → состояние ('' — убрать). Позже — поверх раньше. */
export function paint(groups: EditGroup[], on: boolean, q: number, vs: V3, each: (p: V3, state: string) => void) {
  if (!on) return;
  for (const g of groups) {
    if (!g.on) continue;
    for (const op of g.ops) {
      const lo = [0, 1, 2].map((i) => Math.min(op.from[i], op.to[i]));
      const hi = [0, 1, 2].map((i) => Math.max(op.from[i], op.to[i]));
      const st = op.state ? rotState(op.state, q) : '';
      for (let y = lo[1]; y <= hi[1]; y++)
        for (let z = lo[2]; z <= hi[2]; z++) for (let x = lo[0]; x <= hi[0]; x++) each(toView([x, y, z], q, vs), st);
    }
  }
}

/** Какие куски (сторона `chunk`) задевают правки — их и перестраиваем. */
export function touchedChunks(groups: EditGroup[], q: number, vs: V3, chunk: number): Set<string> {
  const out = new Set<string>();
  for (const g of groups)
    for (const op of g.ops) {
      const a = toView(op.from, q, vs);
      const b = toView(op.to, q, vs);
      const lo = [0, 1, 2].map((i) => Math.floor(Math.min(a[i], b[i]) / chunk));
      const hi = [0, 1, 2].map((i) => Math.floor(Math.max(a[i], b[i]) / chunk));
      for (let y = lo[1]; y <= hi[1]; y++) for (let z = lo[2]; z <= hi[2]; z++) for (let x = lo[0]; x <= hi[0]; x++) out.add(`${x},${y},${z}`);
    }
  return out;
}
