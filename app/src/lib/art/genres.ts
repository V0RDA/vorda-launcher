// Сценки жанров: каждая — маленький кусок мира в изометрии со своим небом, светом и одной живой деталью
// (парящий кристалл, огонь костра, дым завода, глаза в тумане). Рисуется GenreArt.svelte.
import { at, box, island, tree, type Vox } from './voxel';

export type GenreArtId = 'magic' | 'tech' | 'adventure' | 'bosses' | 'survival' | 'cozy' | 'horror' | 'space' | 'skyblock' | 'pokemon' | 'building' | 'rpg';

export interface Glow {
  x: number;
  y: number;
  r: number;
  color: string;
}
export interface Scene {
  /** небо сверху вниз */
  sky: [string, string];
  vox: Vox[];
  /** куски, что мягко покачиваются (кристалл, пламя, облака) */
  float?: Vox[];
  glows?: Glow[];
  /** искры/звёзды/угли: точки на экране сцены */
  sparks?: { x: number; y: number; color: string; size?: number }[];
  /** туман у земли (цвет с прозрачностью) */
  fog?: string;
  /** небесное тело в координатах рамки 200×125: [x, y, r, цвет] */
  orb?: [number, number, number, string];
  /** звёзды в координатах рамки 200×125 */
  stars?: [number, number][];
}

const C = {
  grass: '#5fae3c', dirt: '#8a5a32', stone: '#8e9098', dark: '#4a4b57', deep: '#2c2b38', log: '#6e4b2a', plank: '#b8894f',
  leaf: '#3e8e3a', leaf2: '#4fa847', sand: '#e3cf8d', snow: '#eef3f8', water: '#3d86d8', lava: '#ff7a1a', fire: '#ffb02e',
  obsid: '#2e2149', crystal: '#b884ff', iron: '#cfd6de', copper: '#d07a44', red: '#d23b3b', white: '#ecebe7', wheat: '#e2c04c',
  brick: '#9c5a46', glass: '#9fd9ff', moss: '#46633a', bone: '#e7e1cf', teal: '#38c7b0', gold: '#f2c14e', night: '#1d2440',
};

const spark = (p: [number, number], color: string, dx = 0, dy = 0, size?: number) => ({ x: p[0] + dx, y: p[1] + dy, color, size });

function magic(): Scene {
  const v: Vox[] = [];
  island(v, 0, 0, 7, 7, C.grass, C.dirt, 3);
  box(v, 3, 3, 1, 1, 1, 4, C.obsid);
  box(v, 2, 3, 1, 3, 1, 1, C.obsid);
  box(v, 3, 2, 1, 1, 3, 1, C.obsid);
  tree(v, 0, 5, 1, 2, C.log, '#6a4fb0');
  box(v, 5, 1, 1, 1, 1, 1, C.crystal);
  const float: Vox[] = [[3, 3, 6, C.crystal], [3, 3, 7, '#d8b8ff']];
  const c = at(3, 3, 7);
  return {
    sky: ['#1b1036', '#4b2a7a'], vox: v, float, fog: 'rgba(180,140,255,0.16)',
    glows: [{ x: c[0], y: c[1], r: 34, color: 'rgba(190,130,255,0.55)' }],
    sparks: [spark(c, '#e6d2ff', -22, -8), spark(c, '#c9a6ff', 18, 4), spark(c, '#fff', -8, 18, 1.5), spark(c, '#d8b8ff', 26, -18)],
  };
}

function tech(): Scene {
  const v: Vox[] = [];
  box(v, 0, 0, 0, 8, 6, 1, (x, y) => ((x + y) % 2 ? C.stone : '#7e8088'));
  box(v, 1, 1, 1, 3, 3, 3, (_x, _y, z) => (z === 3 ? C.iron : C.copper));
  box(v, 2, 2, 4, 1, 1, 2, C.dark);
  box(v, 5, 1, 1, 2, 2, 2, C.iron);
  box(v, 0, 4, 1, 8, 1, 1, '#3b3d46');
  for (let x = 0; x < 8; x += 2) v.push([x, 4, 2, C.gold]);
  box(v, 6, 3, 1, 1, 1, 1, C.lava);
  const top = at(2, 2, 6), fire = at(6, 3, 1);
  return {
    sky: ['#2a2016', '#6b4a2c'], vox: v, fog: 'rgba(255,190,120,0.12)',
    glows: [{ x: fire[0], y: fire[1], r: 22, color: 'rgba(255,140,40,0.6)' }],
    sparks: [spark(top, 'rgba(220,220,225,0.7)', 0, -10, 3), spark(top, 'rgba(220,220,225,0.5)', 4, -22, 4), spark(top, 'rgba(220,220,225,0.35)', -2, -36, 5)],
  };
}

function adventure(): Scene {
  const v: Vox[] = [];
  island(v, 0, 0, 8, 7, C.grass, C.dirt, 3);
  box(v, 0, 3, 0, 8, 1, 1, C.sand);
  tree(v, 1, 1, 1, 3, C.log, C.leaf);
  tree(v, 6, 5, 1, 2, C.log, C.leaf2);
  box(v, 5, 1, 1, 2, 1, 1, C.plank);
  v.push([5, 1, 2, '#8d6332'], [6, 1, 2, '#8d6332']);
  box(v, 3, 5, 1, 1, 1, 3, C.log);
  const float: Vox[] = [[4, 5, 3, C.red], [4, 5, 4, C.red]];
  const chest = at(5, 1, 2);
  return {
    sky: ['#2d6fb7', '#8fc7ef'], vox: v, float, orb: [150, 26, 12, '#fff2c2'],
    glows: [{ x: chest[0] + 6, y: chest[1], r: 16, color: 'rgba(255,215,110,0.5)' }],
  };
}

function bosses(): Scene {
  const v: Vox[] = [];
  box(v, 0, 0, 0, 8, 8, 1, (x, y) => ((x * 3 + y) % 5 === 0 ? C.lava : (x + y) % 2 ? C.dark : C.deep));
  box(v, 3, 3, 1, 2, 2, 4, C.deep);
  box(v, 2, 3, 3, 1, 2, 2, C.deep);
  box(v, 5, 3, 3, 1, 2, 2, C.deep);
  box(v, 3, 3, 5, 2, 2, 2, '#3a2f4f');
  v.push([3, 5, 6, C.red], [4, 5, 6, C.red]);
  box(v, 0, 7, 1, 1, 1, 3, C.dark);
  box(v, 7, 0, 1, 1, 1, 2, C.dark);
  const eye = at(3.5, 5, 6);
  return {
    sky: ['#120a12', '#4a1612'], vox: v, fog: 'rgba(255,60,30,0.14)',
    glows: [{ x: eye[0], y: eye[1], r: 26, color: 'rgba(255,40,40,0.55)' }, { x: at(1, 1, 0)[0], y: at(1, 1, 0)[1], r: 30, color: 'rgba(255,110,20,0.35)' }],
    sparks: [spark(eye, '#ff8a3a', -30, 30, 1.6), spark(eye, '#ffb26b', 28, 40, 1.4), spark(eye, '#ff6a2a', 10, 54, 1.8)],
  };
}

function survival(): Scene {
  const v: Vox[] = [];
  island(v, 0, 0, 8, 7, C.snow, '#7c6a5a', 2);
  tree(v, 0, 1, 1, 3, C.log, '#2f6b45');
  tree(v, 6, 0, 1, 2, C.log, '#2f6b45');
  box(v, 3, 3, 1, 1, 1, 1, C.log);
  v.push([2, 3, 1, C.log], [4, 3, 1, C.log], [3, 2, 1, C.log]);
  box(v, 5, 4, 1, 2, 2, 2, (_x, _y, z) => (z === 2 ? '#9b3b33' : '#c9c1ad'));
  const float: Vox[] = [[3, 3, 2, C.fire], [3, 3, 3, '#ffe08a']];
  const f = at(3, 3, 2);
  return {
    sky: ['#0f1a33', '#3c4f78'], vox: v, float, fog: 'rgba(220,235,255,0.14)', stars: [[16, 12], [52, 22], [150, 10], [182, 30], [100, 8]],
    glows: [{ x: f[0], y: f[1], r: 30, color: 'rgba(255,150,40,0.55)' }],
    sparks: [spark(f, '#ffc45e', -4, -18, 1.6), spark(f, '#ff9a3a', 6, -28, 1.3), spark(f, '#fff', 30, -50, 1), spark(f, '#fff', -40, -60, 1.2)],
  };
}

function cozy(): Scene {
  const v: Vox[] = [];
  island(v, 0, 0, 8, 7, C.grass, C.dirt, 2);
  box(v, 1, 1, 1, 3, 3, 2, (x, y, z) => (z === 1 && x === 2 && y === 3 ? '#6b4423' : C.plank));
  box(v, 1, 1, 3, 3, 3, 1, C.brick);
  box(v, 2, 1, 4, 1, 3, 1, C.brick);
  box(v, 5, 3, 1, 3, 3, 1, (x, y) => ((x + y) % 2 ? C.wheat : '#7fbf3f'));
  box(v, 0, 5, 1, 1, 1, 1, '#e86fa4');
  v.push([1, 6, 1, '#f4d03f']);
  const win = at(2, 3, 2);
  return {
    sky: ['#f08a4b', '#ffd59a'], vox: v, orb: [36, 30, 14, '#fff1c9'],
    glows: [{ x: win[0], y: win[1], r: 14, color: 'rgba(255,210,120,0.6)' }],
  };
}

function horror(): Scene {
  const v: Vox[] = [];
  island(v, 0, 0, 8, 8, C.moss, '#3a2e24', 2);
  box(v, 1, 1, 1, 1, 1, 4, '#3b2f26');
  v.push([0, 1, 4, '#3b2f26'], [2, 1, 3, '#3b2f26']);
  box(v, 6, 2, 1, 1, 1, 3, '#3b2f26');
  v.push([6, 3, 3, '#3b2f26']);
  box(v, 3, 5, 1, 1, 1, 1, C.bone);
  v.push([4, 6, 1, C.stone], [4, 6, 2, C.stone]);
  const eyes = at(4, 2, 2);
  return {
    sky: ['#05070b', '#1d2a2a'], vox: v, fog: 'rgba(170,200,190,0.22)', orb: [168, 22, 10, '#d9e4e0'], stars: [[20, 18], [60, 10], [120, 16], [186, 40]],
    glows: [{ x: eyes[0], y: eyes[1], r: 12, color: 'rgba(255,40,40,0.45)' }],
    sparks: [spark(eyes, '#ff3b3b', -3, 0, 1.4), spark(eyes, '#ff3b3b', 3, 0, 1.4)],
  };
}

function space(): Scene {
  const v: Vox[] = [];
  box(v, 0, 0, 0, 6, 6, 1, (x, y) => ((x + y) % 2 ? '#9aa0ab' : '#80868f'));
  box(v, 2, 2, 1, 2, 2, 1, C.iron);
  box(v, 2, 2, 2, 1, 1, 5, C.white);
  v.push([2, 2, 7, C.red], [1, 2, 2, C.red], [3, 2, 2, C.red], [2, 1, 2, C.red], [2, 3, 2, C.red], [2, 2, 5, C.glass]);
  const base = at(2, 2, 2);
  return {
    sky: ['#03050f', '#141b3d'], vox: v, orb: [164, 34, 18, '#d8794a'],
    stars: [[12, 14], [40, 8], [70, 18], [120, 10], [184, 70], [24, 56], [104, 28], [190, 14], [8, 92]],
    glows: [{ x: base[0], y: base[1] + 12, r: 22, color: 'rgba(120,170,255,0.35)' }],
  };
}

function skyblock(): Scene {
  const v: Vox[] = [];
  island(v, 2, 2, 3, 3, C.grass, C.dirt, 1);
  box(v, 2, 2, -2, 3, 3, 1, (x, y) => (x === 3 && y === 3 ? C.stone : null));
  tree(v, 3, 3, 1, 3, C.log, C.leaf2);
  v.push([4, 2, 1, '#e0c060']);
  const float: Vox[] = [];
  box(float, 0, 6, 4, 3, 2, 1, '#f4f6fa');
  box(float, 6, 0, 6, 2, 2, 1, '#f4f6fa');
  return { sky: ['#4a8fe0', '#b7dcff'], vox: v, float, orb: [30, 24, 11, '#fff7d6'] };
}

function pokemon(): Scene {
  const v: Vox[] = [];
  island(v, 0, 0, 7, 7, C.grass, C.dirt, 2);
  box(v, 2, 2, 1, 3, 3, 1, (x, y) => (x === 3 && y === 3 ? null : '#9a6b3a'));
  v.push([1, 5, 1, '#f15b8a'], [5, 0, 1, '#ffd54a'], [6, 4, 1, '#7ad0ff']);
  tree(v, 0, 0, 1, 2, C.log, C.leaf2);
  const float: Vox[] = [[3, 3, 1, '#f3efe4'], [3, 3, 2, C.teal]];
  const egg = at(3, 3, 2);
  return {
    sky: ['#58b6e8', '#c9f0ff'], vox: v, float, orb: [146, 26, 11, '#fff6cf'],
    glows: [{ x: egg[0], y: egg[1], r: 16, color: 'rgba(120,255,220,0.45)' }],
    sparks: [spark(egg, '#b9fff0', -14, -12, 1.4), spark(egg, '#fff', 14, -6, 1.2)],
  };
}

function building(): Scene {
  const v: Vox[] = [];
  box(v, 0, 0, 0, 8, 7, 1, C.grass);
  box(v, 1, 1, 1, 4, 4, 3, (x, y, z) => ((x === 1 || x === 4 || y === 1 || y === 4) && !(z === 3 && x > 2 && y === 4) ? ((x + z) % 2 ? '#a7a9b2' : '#9496a0') : null));
  box(v, 6, 1, 1, 1, 1, 5, C.plank);
  box(v, 6, 4, 1, 1, 1, 5, C.plank);
  box(v, 6, 2, 5, 1, 2, 1, C.plank);
  const float: Vox[] = [[3, 4, 5, '#a7a9b2']];
  const p = at(3, 4, 5);
  return { sky: ['#3b7bc8', '#a9d3f5'], vox: v, float, glows: [{ x: p[0], y: p[1], r: 12, color: 'rgba(255,255,255,0.4)' }], orb: [150, 22, 10, '#fff4cf'] };
}

function rpg(): Scene {
  const v: Vox[] = [];
  island(v, 0, 0, 7, 7, C.grass, C.dirt, 2);
  box(v, 3, 3, 1, 1, 1, 1, C.stone);
  box(v, 3, 3, 2, 1, 1, 3, C.iron);
  v.push([2, 3, 3, C.gold], [4, 3, 3, C.gold], [3, 3, 5, '#dfe7f0']);
  box(v, 0, 5, 1, 1, 1, 4, C.log);
  box(v, 1, 5, 3, 1, 1, 2, '#3b6ed6');
  tree(v, 5, 0, 1, 2, C.log, C.leaf);
  const tip = at(3, 3, 5);
  return {
    sky: ['#284a7a', '#e8a35c'], vox: v, glows: [{ x: tip[0], y: tip[1], r: 24, color: 'rgba(200,230,255,0.5)' }],
    sparks: [spark(tip, '#fff', -12, -6, 1.3), spark(tip, '#e8f2ff', 10, -14, 1.1)],
  };
}

const MAKERS: Record<GenreArtId, () => Scene> = { magic, tech, adventure, bosses, survival, cozy, horror, space, skyblock, pokemon, building, rpg };
export const GENRE_ART_IDS = Object.keys(MAKERS) as GenreArtId[];

const cache = new Map<GenreArtId, Scene>();
export function sceneOf(id: GenreArtId): Scene {
  let s = cache.get(id);
  if (!s) cache.set(id, (s = MAKERS[id]()));
  return s;
}
