// 3D-предпросмотр постройки с правками: тот же меш Музея (mesh.ts) с текстурами игры и модов сборки на этом ПК
// (ядро: studio_world_preview kind "look" → museum::textures); пока текстуры не пришли или их нет — цвета (colorLook). Сцена
// разбита на куски 32³ — правка перестраивает только задетые куски, а не всю постройку (слабым ПК это важно).
// Выбор блока под курсором — луч по сетке (DDA), без чтения пикселей с видеокарты. Рисуем по запросу, без цикла.
import { buildMesh, FLOATS, type Mesh, type Tile } from '$lib/museum/mesh';
import { colorLook } from '$lib/museum/demo';
import { daylight } from '$lib/museum/renderer';
import { entityParts } from './entity';
import type { BlockLook, Look } from '$lib/museum/api';
import { unify, type WorldPreview } from '$lib/museum/world';
import { paint, rotState, touchedChunks, type EditGroup, type V3 } from './edits';

export const CHUNK = 32;

// Цвета редактора поверх нейтральных цветов Музея: дерево по породе, сундук, бочка, лестница — чтобы их было видно
const TONES: [RegExp, number][] = [
  [/(^|:)(trapped_)?chest$/, 0xb0752e],
  [/(^|:)barrel$/, 0x86603a],
  [/(^|:)ladder$/, 0xb08a52],
  [/(^|:)dark_oak_/, 0x4f3420],
  [/(^|:)oak_/, 0xa8864f],
  [/(^|:)birch_/, 0xc9b77c],
  [/(^|:)jungle_/, 0xa2724b],
  [/(^|:)acacia_/, 0xab5d34],
  [/(^|:)mangrove_/, 0x773731],
  [/(^|:)crimson_/, 0x6b344b],
  [/(^|:)warped_/, 0x2b6963],
  [/(^|:)(furnace|smoker|blast_furnace|dispenser|dropper)$/, 0x6e6e6e],
  [/(^|:)hopper$/, 0x4a4a4e],
];
// Что висит на стене — тонкой формой у той стены, к которой прикреплено (facing — от стены)
const WALL: Record<string, [V3, V3]> = { east: [[0, 0, 0], [1, 16, 16]], west: [[15, 0, 0], [16, 16, 16]], south: [[0, 0, 0], [16, 16, 1]], north: [[0, 0, 15], [16, 16, 16]] };
const TORCH: Record<string, [V3, V3]> = { east: [[0, 3, 6], [5, 13, 10]], west: [[11, 3, 6], [16, 13, 10]], south: [[6, 3, 0], [10, 13, 5]], north: [[6, 3, 11], [10, 13, 16]] };
function looksOf(palette: string[]): BlockLook[] {
  const out = colorLook(palette).blocks;
  palette.forEach((s, i) => {
    const name = s.replace(/\[.*$/, '');
    const t = TONES.find(([re]) => re.test(name));
    if (t && out[i].kind === 'color') out[i] = { ...out[i], color: t[1] };
    const facing = /facing=(\w+)/.exec(s)?.[1] ?? '';
    const box = /(^|:)ladder$/.test(name) ? WALL[facing] : /wall_torch$/.test(name) ? TORCH[facing] : undefined;
    if (box && out[i].kind === 'color') out[i] = { ...out[i], parts: [{ from: box[0], to: box[1], faces: [] }] };
  });
  return out;
}
const AIR = /^minecraft:(air|cave_air|void_air)$/;

const VS = `
attribute vec3 a_pos; attribute vec2 a_loc; attribute vec4 a_rect; attribute vec3 a_col; attribute vec3 a_nrm; attribute float a_flag;
uniform mat4 u_mvp;
varying vec2 v_loc; varying vec4 v_rect; varying vec3 v_col; varying vec3 v_nrm; varying float v_flag;
void main(){ v_loc=a_loc; v_rect=a_rect; v_col=a_col; v_nrm=a_nrm; v_flag=a_flag; gl_Position=u_mvp*vec4(a_pos,1.0); }`;
const FS = `
precision mediump float;
uniform sampler2D u_tex; uniform vec3 u_sun; uniform vec3 u_sunCol; uniform vec3 u_amb; uniform float u_glow; uniform float u_alpha;
varying vec2 v_loc; varying vec4 v_rect; varying vec3 v_col; varying vec3 v_nrm; varying float v_flag;
void main(){
  vec4 c=vec4(v_col,1.0);
  if(v_flag>0.5&&v_flag<2.5){ vec4 t=texture2D(u_tex,v_rect.xy+fract(v_loc)*v_rect.zw); if(t.a<0.1) discard; c*=t; }
  float shade=abs(v_nrm.y)>0.5?(v_nrm.y>0.0?1.0:0.55):(abs(v_nrm.z)>0.5?0.86:0.72);
  vec3 lit=c.rgb*(u_amb+u_sunCol*max(dot(v_nrm,u_sun),0.0))*shade;
  if(v_flag>1.5&&v_flag<3.5) lit=mix(lit,c.rgb*1.15,u_glow);
  if(v_flag>3.5) lit=v_col;
  gl_FragColor=vec4(lit,u_alpha<1.0?c.a*u_alpha:1.0);
}`;

type M4 = Float32Array;
function persp(fov: number, aspect: number, near: number, far: number): M4 {
  const f = 1 / Math.tan(fov / 2),
    nf = 1 / (near - far);
  return new Float32Array([f / aspect, 0, 0, 0, 0, f, 0, 0, 0, 0, (far + near) * nf, -1, 0, 0, 2 * far * near * nf, 0]);
}
function lookAt(e: number[], c: number[]): M4 {
  let [zx, zy, zz] = [e[0] - c[0], e[1] - c[1], e[2] - c[2]];
  let l = Math.hypot(zx, zy, zz) || 1;
  [zx, zy, zz] = [zx / l, zy / l, zz / l];
  let [xx, xy, xz] = [zz, 0, -zx];
  l = Math.hypot(xx, xy, xz) || 1;
  [xx, xy, xz] = [xx / l, xy / l, xz / l];
  const [yx, yy, yz] = [zy * xz - zz * xy, zz * xx - zx * xz, zx * xy - zy * xx];
  return new Float32Array([xx, yx, zx, 0, xy, yy, zy, 0, xz, yz, zz, 0, -(xx * e[0] + xy * e[1] + xz * e[2]), -(yx * e[0] + yy * e[1] + yz * e[2]), -(zx * e[0] + zy * e[1] + zz * e[2]), 1]);
}
function mul(a: M4, b: M4): M4 {
  const o = new Float32Array(16);
  for (let i = 0; i < 4; i++)
    for (let j = 0; j < 4; j++) {
      let s = 0;
      for (let k = 0; k < 4; k++) s += a[k * 4 + j] * b[i * 4 + k];
      o[i * 4 + j] = s;
    }
  return o;
}

interface Gpu {
  solid: WebGLBuffer | null;
  glass: WebGLBuffer | null;
  nSolid: number;
  nGlass: number;
}
export interface Hit {
  /** блок под курсором (y = −1 — земля под постройкой) */
  cell: V3;
  /** нормаль грани, в которую попали */
  normal: V3;
}

/** Сетка постройки в системе вида. Только LOD 1: у крупной постройки превью грубее, и править по нему нельзя. */
export function gridOf(w: WorldPreview): { palette: string[]; grid: Uint16Array; size: V3 } | null {
  const u = unify(w);
  if (u.tiles.some((t) => t.lod !== 1)) return null;
  const size: V3 = [w.ax, w.ay, w.az];
  const grid = new Uint16Array(size[0] * size[1] * size[2]);
  for (const t of u.tiles) {
    const b = t.build;
    for (let y = 0; y < b.sy; y++)
      for (let z = 0; z < b.sz; z++) {
        const src = (y * b.sz + z) * b.sx;
        const dst = ((t.oy + y) * size[2] + t.oz + z) * size[0] + t.ox;
        for (let x = 0; x < b.sx; x++) {
          const v = b.indices[src + x];
          if (v) grid[dst + x] = v;
        }
      }
  }
  return { palette: u.palette, grid, size };
}

export class EditView {
  gl: WebGLRenderingContext;
  private prog: WebGLProgram;
  private chunks = new Map<string, Gpu>();
  private hi: Gpu | null = null;
  size: V3 = [1, 1, 1];
  cam = { yaw: 0.75, pitch: 0.6, dist: 60, pan: [0, 0, 0] as V3 };
  hour = 15;
  /** состояния в системе вида (повёрнутые) — индекс в сетке */
  palette: string[] = [];
  private ids = new Map<string, number>();
  private looks: BlockLook[] = [];
  /** атлас текстур (null — пока цвета) */
  private tex: WebGLTexture | null = null;
  private tiles: Tile[] = [];
  /** сколько первых состояний палитры уже с текстурами */
  textured = 0;
  private base: Uint16Array = new Uint16Array(0);
  grid: Uint16Array = new Uint16Array(0);
  private shown: EditGroup[] = [];
  private q = 0;
  /** сколько миллисекунд ушло на последнюю перестройку (для отчёта о скорости) */
  lastRebuild = { chunks: 0, ms: 0 };
  /** срез по высоте: блоки выше clip не рисуются и не выбираются (правка интерьеров) */
  clip = Infinity;

  static create(canvas: HTMLCanvasElement): EditView | null {
    const gl = canvas.getContext('webgl', { antialias: true, alpha: true, premultipliedAlpha: false, preserveDrawingBuffer: true }) as WebGLRenderingContext | null;
    if (!gl) return null;
    try {
      return new EditView(gl);
    } catch {
      return null;
    }
  }

  private constructor(gl: WebGLRenderingContext) {
    this.gl = gl;
    const sh = (type: number, src: string) => {
      const s = gl.createShader(type)!;
      gl.shaderSource(s, src);
      gl.compileShader(s);
      if (!gl.getShaderParameter(s, gl.COMPILE_STATUS)) throw new Error(gl.getShaderInfoLog(s) || 'shader');
      return s;
    };
    const p = gl.createProgram()!;
    gl.attachShader(p, sh(gl.VERTEX_SHADER, VS));
    gl.attachShader(p, sh(gl.FRAGMENT_SHADER, FS));
    gl.linkProgram(p);
    if (!gl.getProgramParameter(p, gl.LINK_STATUS)) throw new Error('link');
    this.prog = p;
  }

  /** Постройка из превью (уже повёрнутая на q) и слой правок. false — постройка слишком велика для правки. */
  load(w: WorldPreview, q: number, groups: EditGroup[], on: boolean): boolean {
    const g = gridOf(w);
    if (!g) return false;
    this.q = q;
    this.clip = Infinity;
    this.size = g.size;
    // превью ядра поворачивает места, но не состояния — доворачиваем, чтобы ступени и лестницы смотрели верно
    this.palette = g.palette.map((s) => rotState(s, q));
    this.ids = new Map(this.palette.map((s, i) => [s, i]));
    this.looks = looksOf(this.palette);
    this.textured = 0;
    this.tiles = [];
    this.cap = 0;
    this.urls = [];
    this.base = g.grid;
    this.grid = g.grid.slice();
    this.shown = [];
    for (const c of this.chunks.values()) this.free(c);
    this.chunks.clear();
    this.applyEdits(groups, on, true);
    const m = Math.max(...this.size);
    this.cam = { yaw: 0.75, pitch: 0.6, dist: m * 1.5 + 8, pan: [0, 0, 0] };
    return true;
  }

  /** Срез: перестраиваем только слои кусков между старой и новой высотой. */
  setClip(y: number) {
    const t0 = performance.now();
    const next = y >= this.size[1] - 1 ? Infinity : Math.max(0, Math.floor(y));
    if (next === this.clip) return;
    const lo = Math.min(next, this.clip),
      hi = Math.max(next, this.clip);
    this.clip = next;
    let n = 0;
    for (const k of allChunks(this.size)) {
      const [cx, cy, cz] = k.split(',').map(Number);
      if ((cy + 1) * CHUNK <= lo || cy * CHUNK > Math.min(hi, this.size[1])) continue;
      this.rebuild(cx, cy, cz);
      n++;
    }
    this.lastRebuild = { chunks: n, ms: Math.round(performance.now() - t0) };
  }

  private idOf(state: string): number {
    if (!state || AIR.test(state.replace(/\[.*$/, ''))) return 0;
    let i = this.ids.get(state);
    if (i === undefined) {
      i = this.palette.length;
      this.palette.push(state);
      this.ids.set(state, i);
      this.looks.push(looksOf([state])[0]);
    }
    return i;
  }

  /** Новый слой правок: пересчитать клетки и перестроить только задетые куски (all — все куски). */
  applyEdits(groups: EditGroup[], on: boolean, all = false) {
    const t0 = performance.now();
    const [sx, sy, sz] = this.size;
    const dirty = all ? null : new Set([...touchedChunks(this.shown, this.q, this.size, CHUNK), ...touchedChunks(groups, this.q, this.size, CHUNK)]);
    // вернуть исходные клетки там, где были прежние правки, и нарисовать новые
    const reset = (p: V3) => {
      const i = (p[1] * sz + p[2]) * sx + p[0];
      this.grid[i] = this.base[i];
    };
    paint(this.shown, true, this.q, this.size, (p) => inside(p, this.size) && reset(p));
    paint(groups, on, this.q, this.size, (p, s) => {
      if (inside(p, this.size)) this.grid[(p[1] * sz + p[2]) * sx + p[0]] = this.idOf(s);
    });
    this.shown = on ? structuredClone(groups.filter((g) => g.on)) : [];
    const keys = dirty ?? allChunks(this.size);
    for (const k of keys) {
      const [cx, cy, cz] = k.split(',').map(Number);
      if (cx < 0 || cy < 0 || cz < 0 || cx * CHUNK >= sx || cy * CHUNK >= sy || cz * CHUNK >= sz) continue;
      this.rebuild(cx, cy, cz);
    }
    this.lastRebuild = { chunks: keys.size, ms: Math.round(performance.now() - t0) };
  }

  private rebuild(cx: number, cy: number, cz: number) {
    const [sx, sy, sz] = this.size;
    const o: V3 = [cx * CHUNK, cy * CHUNK, cz * CHUNK];
    const d: V3 = [Math.min(CHUNK, sx - o[0]), Math.min(CHUNK, sy - o[1]), Math.min(CHUNK, sz - o[2])];
    const indices = new Uint16Array(d[0] * d[1] * d[2]);
    let blocks = 0;
    for (let y = 0; y < d[1]; y++)
      for (let z = 0; z < d[2]; z++) {
        const src = ((o[1] + y) * sz + o[2] + z) * sx + o[0];
        const dst = (y * d[2] + z) * d[0];
        const cut = o[1] + y > this.clip;
        for (let x = 0; x < d[0]; x++) {
          const v = cut ? 0 : this.grid[src + x];
          indices[dst + x] = v;
          if (v) blocks++;
        }
      }
    const key = `${cx},${cy},${cz}`;
    const old = this.chunks.get(key);
    if (old) this.free(old);
    this.chunks.delete(key);
    if (!blocks) return;
    const look: Look = { textures: [], blocks: this.looks, source: '', missing: 0 };
    const m = buildMesh({ sx: d[0], sy: d[1], sz: d[2], title: '', mc: '', palette: this.palette, indices, blocks }, look, this.tiles);
    shift(m, o);
    this.chunks.set(key, this.upload(m.solid, m.glass));
  }

  /** Текстуры для первых look.blocks.length состояний палитры (palette — та, по которой их просили: если сцена
   *  с тех пор сменилась, ответ не подходит). Атлас новый — перестраиваем все куски (это редко: новый вид блока). */
  async setLook(look: Look, palette: string[]): Promise<boolean> {
    if (palette.length > this.palette.length || palette.some((s, i) => this.palette[i] !== s) || look.blocks.length !== palette.length) return false;
    // атлас с запасом (64, 256, 1024… плиток): новый вид блока не сдвигает старые плитки — перестраиваем только
    // куски, где он стоит. Ядро собирает текстуры по порядку палитры, так что у старых состояний номера те же.
    const cap = Math.max(64, 4 ** Math.ceil(Math.log(Math.max(1, look.textures.length)) / Math.log(4)));
    const same = cap === this.cap && this.urls.every((u, i) => look.textures[i] === u);
    const { canvas, tiles } = await atlasOf([...look.textures, ...Array<string>(cap - look.textures.length).fill('')]);
    if (palette.some((s, i) => this.palette[i] !== s)) return false;
    const was = this.textured;
    this.cap = cap;
    this.urls = look.textures.slice();
    fastLeaves(canvas, tiles, look, palette);
    const gl = this.gl;
    if (this.tex) gl.deleteTexture(this.tex);
    this.tex = gl.createTexture();
    gl.bindTexture(gl.TEXTURE_2D, this.tex);
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, canvas);
    for (const [k, v] of [[gl.TEXTURE_MIN_FILTER, gl.NEAREST], [gl.TEXTURE_MAG_FILTER, gl.NEAREST], [gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE], [gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE]]) gl.texParameteri(gl.TEXTURE_2D, k, v);
    this.tiles = tiles;
    // без текстуры (нет в игре на этом ПК) — остаются цвета редактора с формами лестницы и факела
    const colors = looksOf(this.palette);
    this.looks = this.palette.map((s, i) => {
      const b = look.blocks[i] as (BlockLook & { entity?: number }) | undefined;
      if (!b) return colors[i];
      // сундук и шалкер — форма по текстуре сущности (entity.ts), остальное — модель блока из игры
      const ent = typeof b.entity === 'number' ? entityParts(s, b.entity) : null;
      if (ent) return { ...b, kind: 'model', parts: ent, translucent: false };
      return b.kind !== 'color' ? lighter(b) : colors[i];
    });
    this.textured = palette.length;
    const t0 = performance.now();
    const keys = same && was ? this.chunksWith(was) : allChunks(this.size);
    for (const k of keys) {
      const [cx, cy, cz] = k.split(',').map(Number);
      this.rebuild(cx, cy, cz);
    }
    this.lastRebuild = { chunks: keys.size, ms: Math.round(performance.now() - t0) };
    return true;
  }
  private cap = 0;
  private urls: string[] = [];
  /** Куски, где стоят состояния с номером from и дальше. */
  private chunksWith(from: number): Set<string> {
    const out = new Set<string>();
    const [sx, , sz] = this.size;
    for (let i = 0; i < this.grid.length; i++)
      if (this.grid[i] >= from) {
        const x = i % sx,
          z = Math.floor(i / sx) % sz,
          y = Math.floor(i / (sx * sz));
        out.add(`${Math.floor(x / CHUNK)},${Math.floor(y / CHUNK)},${Math.floor(z / CHUNK)}`);
      }
    return out;
  }

  private upload(solid: Float32Array, glass: Float32Array): Gpu {
    const gl = this.gl;
    const buf = (a: Float32Array) => {
      if (!a.length) return null;
      const b = gl.createBuffer();
      gl.bindBuffer(gl.ARRAY_BUFFER, b);
      gl.bufferData(gl.ARRAY_BUFFER, a, gl.STATIC_DRAW);
      return b;
    };
    return { solid: buf(solid), glass: buf(glass), nSolid: solid.length / FLOATS, nGlass: glass.length / FLOATS };
  }
  private free(g: Gpu | null) {
    if (!g) return;
    this.gl.deleteBuffer(g.solid);
    this.gl.deleteBuffer(g.glass);
  }

  /** Подсветка: коробка от a до b включительно (null — убрать). danger — красная (убрать блок). */
  highlight(a: V3 | null, b: V3 | null = a, danger = false) {
    this.free(this.hi);
    this.hi = a && b ? this.upload(new Float32Array(0), boxMesh(a, b, danger ? [1, 0.35, 0.3] : [1, 0.82, 0.35])) : null;
  }

  private eyeTarget() {
    const [sx, sy, sz] = this.size;
    const { yaw, pitch, dist, pan } = this.cam;
    const target = [sx / 2 + pan[0], sy / 3 + pan[1], sz / 2 + pan[2]];
    const eye = [target[0] + Math.cos(yaw) * Math.cos(pitch) * dist, target[1] + Math.sin(pitch) * dist, target[2] + Math.sin(yaw) * Math.cos(pitch) * dist];
    return { eye, target };
  }
  /** Направление взгляда камеры (для «как ставить»: ступени, двери). */
  forward(): V3 {
    const { eye, target } = this.eyeTarget();
    const f = [target[0] - eye[0], target[1] - eye[1], target[2] - eye[2]];
    const l = Math.hypot(f[0], f[1], f[2]) || 1;
    return [f[0] / l, f[1] / l, f[2] / l];
  }
  /** Навести камеру на клетку (двойной клик): она станет центром вращения. */
  focus(p: V3, dist = 22) {
    const [sx, sy, sz] = this.size;
    this.cam.pan = [p[0] + 0.5 - sx / 2, p[1] + 0.5 - sy / 3, p[2] + 0.5 - sz / 2];
    this.cam.dist = Math.min(this.cam.dist, dist);
  }

  /** Сдвиг камеры (правая кнопка): dx, dy — пиксели. */
  panBy(dx: number, dy: number) {
    const f = this.forward();
    const right = norm([-f[2], 0, f[0]]);
    const up = cross(right, f);
    const k = this.cam.dist * 0.0016;
    for (let i = 0; i < 3; i++) this.cam.pan[i] += (-right[i] * dx + up[i] * dy) * k;
  }

  /** Луч из точки canvas (CSS-пиксели) — первый непустой блок или земля под постройкой. */
  pick(px: number, py: number): Hit | null {
    const c = this.gl.canvas as HTMLCanvasElement;
    const w = c.clientWidth || 1,
      h = c.clientHeight || 1;
    const nx = (px / w) * 2 - 1,
      ny = 1 - (py / h) * 2;
    const { eye } = this.eyeTarget();
    const f = this.forward();
    const right = norm([-f[2], 0, f[0]]);
    const up = cross(right, f);
    const t = Math.tan(0.4);
    const dir = norm([0, 1, 2].map((i) => f[i] + right[i] * nx * t * (w / h) + up[i] * ny * t) as V3);
    return raycast(eye as V3, dir, this.size, (x, y, z) => {
      const v = this.grid[(y * this.size[2] + z) * this.size[0] + x];
      return y <= this.clip && v !== 0 && this.looks[v]?.kind !== 'air';
    });
  }
  /** Состояние блока в клетке вида ('' — пусто). */
  stateAt(p: V3): string {
    if (!inside(p, this.size)) return '';
    const v = this.grid[(p[1] * this.size[2] + p[2]) * this.size[0] + p[0]];
    return v ? this.palette[v] : '';
  }

  get maxDist() {
    return Math.max(...this.size) * 4 + 20;
  }

  draw() {
    const gl = this.gl,
      c = gl.canvas as HTMLCanvasElement;
    const dpr = Math.min(window.devicePixelRatio || 1, 2);
    const w = Math.max(1, Math.round(c.clientWidth * dpr)),
      h = Math.max(1, Math.round(c.clientHeight * dpr));
    if (c.width !== w || c.height !== h) {
      c.width = w;
      c.height = h;
    }
    gl.viewport(0, 0, w, h);
    gl.clearColor(0, 0, 0, 0);
    gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);
    const { eye, target } = this.eyeTarget();
    const dist = this.cam.dist;
    const mvp = mul(persp(0.8, w / h, Math.max(0.1, dist / 300), dist * 4 + Math.max(...this.size) * 2), lookAt(eye, target));
    const L = daylight(this.hour);
    gl.useProgram(this.prog);
    const u = (n: string) => gl.getUniformLocation(this.prog, n);
    gl.uniformMatrix4fv(u('u_mvp'), false, mvp);
    gl.uniform3fv(u('u_sun'), L.sun);
    gl.uniform3fv(u('u_sunCol'), L.sunCol);
    gl.uniform3fv(u('u_amb'), L.amb);
    gl.uniform1f(u('u_glow'), L.glow);
    gl.activeTexture(gl.TEXTURE0);
    gl.bindTexture(gl.TEXTURE_2D, this.tex);
    gl.uniform1i(u('u_tex'), 0);
    gl.enable(gl.DEPTH_TEST);
    const bind = (b: WebGLBuffer) => {
      gl.bindBuffer(gl.ARRAY_BUFFER, b);
      let off = 0;
      for (const [name, n] of [['a_pos', 3], ['a_loc', 2], ['a_rect', 4], ['a_col', 3], ['a_nrm', 3], ['a_flag', 1]] as const) {
        const loc = gl.getAttribLocation(this.prog, name);
        if (loc >= 0) {
          gl.enableVertexAttribArray(loc);
          gl.vertexAttribPointer(loc, n, gl.FLOAT, false, FLOATS * 4, off * 4);
        }
        off += n;
      }
    };
    gl.disable(gl.BLEND);
    gl.depthMask(true);
    gl.uniform1f(u('u_alpha'), 1);
    for (const g of this.chunks.values())
      if (g.solid) {
        bind(g.solid);
        gl.drawArrays(gl.TRIANGLES, 0, g.nSolid);
      }
    gl.enable(gl.BLEND);
    gl.blendFunc(gl.SRC_ALPHA, gl.ONE_MINUS_SRC_ALPHA);
    gl.depthMask(false);
    gl.uniform1f(u('u_alpha'), 0.82);
    for (const g of this.chunks.values())
      if (g.glass) {
        bind(g.glass);
        gl.drawArrays(gl.TRIANGLES, 0, g.nGlass);
      }
    if (this.hi?.glass) {
      gl.uniform1f(u('u_alpha'), 0.42);
      gl.disable(gl.DEPTH_TEST);
      bind(this.hi.glass);
      gl.drawArrays(gl.TRIANGLES, 0, this.hi.nGlass);
      gl.enable(gl.DEPTH_TEST);
    }
    gl.depthMask(true);
  }

  dispose() {
    for (const c of this.chunks.values()) this.free(c);
    this.chunks.clear();
    this.free(this.hi);
    if (this.tex) this.gl.deleteTexture(this.tex);
    this.gl.getExtension('WEBGL_lose_context')?.loseContext();
  }
}

const inside = (p: V3, s: V3) => p[0] >= 0 && p[1] >= 0 && p[2] >= 0 && p[0] < s[0] && p[1] < s[1] && p[2] < s[2];
const norm = (v: V3): V3 => {
  const l = Math.hypot(v[0], v[1], v[2]) || 1;
  return [v[0] / l, v[1] / l, v[2] / l];
};
const cross = (a: V3, b: V3): V3 => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];

function allChunks(s: V3): Set<string> {
  const out = new Set<string>();
  for (let y = 0; y * CHUNK < s[1]; y++) for (let z = 0; z * CHUNK < s[2]; z++) for (let x = 0; x * CHUNK < s[0]; x++) out.add(`${x},${y},${z}`);
  return out;
}

function shift(m: Mesh, o: V3) {
  for (const a of [m.solid, m.glass])
    for (let v = 0; v < a.length; v += FLOATS) {
      a[v] += o[0];
      a[v + 1] += o[1];
      a[v + 2] += o[2];
    }
}

const TILE = 64;
/** Атлас редактора: плитки 64×64 — текстура сущности (сундук, шалкер) целиком, блоки 16×16 — ×4 без сглаживания;
 *  у анимаций — первый кадр. Полтекселя внутрь — без «швов» соседних плиток. */
async function atlasOf(urls: string[]): Promise<{ canvas: HTMLCanvasElement; tiles: Tile[] }> {
  const cols = Math.max(1, Math.ceil(Math.sqrt(urls.length)));
  const side = cols * TILE;
  const canvas = document.createElement('canvas');
  canvas.width = canvas.height = side;
  const g = canvas.getContext('2d', { willReadFrequently: true })!;
  g.imageSmoothingEnabled = false;
  const imgs = await Promise.all(
    urls.map(
      (u) =>
        new Promise<HTMLImageElement | null>((res) => {
          if (!u.startsWith('data:image/png;base64,')) return res(null);
          const i = new Image();
          i.onload = () => res(i.width > 0 && i.width <= 512 && i.height <= 8192 ? i : null);
          i.onerror = () => res(null);
          i.src = u;
        }),
    ),
  );
  const h = 0.5 / side;
  const tiles = imgs.map((img, n) => {
    const x = (n % cols) * TILE,
      y = Math.floor(n / cols) * TILE;
    let opaque = false;
    if (img) {
      g.drawImage(img, 0, 0, img.width, Math.min(img.width, img.height), x, y, TILE, TILE);
      const px = g.getImageData(x, y, TILE, TILE).data;
      opaque = true;
      for (let i = 3; i < px.length; i += 4)
        if (px[i] < 250) {
          opaque = false;
          break;
        }
    }
    return { x: x / side + h, y: y / side + h, w: TILE / side - 2 * h, h: TILE / side - 2 * h, opaque };
  });
  return { canvas, tiles };
}

/** Та же картинка меньшим числом граней — блок, который выглядит кубом, должен и закрывать соседей как куб
 *  (мельница: трава, пашня и пшеница давали 70 % треугольников):
 *  • куб с накладками того же размера (трава: «бок» + окрашенная накладка) — только основной куб, зелень уже в
 *    текстуре бока; • почти куб (пашня, тропинка — 15/16) — полный куб; • плоскость (посевы) — одна сторона из двух:
 *    отсечения задних граней в редакторе нет, её и так видно с обеих сторон. */
export function lighter(b: BlockLook): BlockLook {
  if (b.kind !== 'model' || b.translucent || !b.parts.length) return b;
  const all = (p: BlockLook['parts'][number]) => p.faces.length === 6 && p.faces.every(Boolean);
  const cube = (p: BlockLook['parts'][number], lo: number, hi: number) => p.from.every((v) => v <= lo) && p.to.every((v) => v >= hi);
  const [first] = b.parts;
  if (b.parts.length > 1 && all(first) && b.parts.every((p) => cube(p, 0.01, 15.99))) return { ...b, parts: [first] };
  if (b.parts.length === 1 && all(first) && cube(first, 1, 15) && !cube(first, 0.01, 15.99)) return { ...b, parts: [{ ...first, from: [0, 0, 0], to: [16, 16, 16] }] };
  let flat = false;
  const parts = b.parts.map((p) => {
    const axis = [0, 1, 2].find((a) => Math.abs(p.to[a] - p.from[a]) < 0.01);
    if (axis === undefined) return p;
    // грани по оси плоскости: y — 0/1, z — 2/3, x — 4/5; вторую убираем, если есть первая
    const [a, c] = axis === 1 ? [0, 1] : axis === 2 ? [2, 3] : [4, 5];
    if (!p.faces[a] || !p.faces[c]) return p;
    flat = true;
    return { ...p, faces: p.faces.map((f, i) => (i === c ? null : f)) };
  });
  return flat ? { ...b, parts } : b;
}

/** Листва как в игре на «быстрой» графике: текстура без прозрачности, блок закрывает соседей. Иначе крона из тысяч
 *  блоков рисует все внутренние грани (у мельницы ИИ-строителя — больше половины всех треугольников сцены). */
function fastLeaves(canvas: HTMLCanvasElement, tiles: Tile[], look: Look, palette: string[]) {
  const ids = new Set<number>();
  palette.forEach((s, i) => {
    if (/leaves/.test(s.replace(/\[.*$/, ''))) for (const p of look.blocks[i]?.parts ?? []) for (const f of p.faces) if (f) ids.add(f.tex);
  });
  if (!ids.size) return;
  const g = canvas.getContext('2d', { willReadFrequently: true });
  if (!g) return;
  const side = canvas.width;
  for (const i of ids) {
    const t = tiles[i];
    if (!t) continue;
    const x = Math.round(t.x * side - 0.5),
      y = Math.round(t.y * side - 0.5),
      w = Math.round(t.w * side + 1),
      h = Math.round(t.h * side + 1);
    const img = g.getImageData(x, y, w, h);
    for (let k = 3; k < img.data.length; k += 4) img.data[k] = 255;
    g.putImageData(img, x, y);
    t.opaque = true;
  }
}

/** Полупрозрачная коробка подсветки (формат вершин меша Музея, flag 4 — цвет без света). */
export function boxMesh(a: V3, b: V3, col: [number, number, number]): Float32Array {
  const lo = [0, 1, 2].map((i) => Math.min(a[i], b[i]) - 0.02);
  const hi = [0, 1, 2].map((i) => Math.max(a[i], b[i]) + 1.02);
  const faces: [V3, V3[]][] = [
    [[0, 1, 0], [[lo[0], hi[1], hi[2]], [hi[0], hi[1], hi[2]], [hi[0], hi[1], lo[2]], [lo[0], hi[1], lo[2]]]],
    [[0, -1, 0], [[lo[0], lo[1], lo[2]], [hi[0], lo[1], lo[2]], [hi[0], lo[1], hi[2]], [lo[0], lo[1], hi[2]]]],
    [[0, 0, -1], [[hi[0], lo[1], lo[2]], [lo[0], lo[1], lo[2]], [lo[0], hi[1], lo[2]], [hi[0], hi[1], lo[2]]]],
    [[0, 0, 1], [[lo[0], lo[1], hi[2]], [hi[0], lo[1], hi[2]], [hi[0], hi[1], hi[2]], [lo[0], hi[1], hi[2]]]],
    [[1, 0, 0], [[hi[0], lo[1], hi[2]], [hi[0], lo[1], lo[2]], [hi[0], hi[1], lo[2]], [hi[0], hi[1], hi[2]]]],
    [[-1, 0, 0], [[lo[0], lo[1], lo[2]], [lo[0], lo[1], hi[2]], [lo[0], hi[1], hi[2]], [lo[0], hi[1], lo[2]]]],
  ];
  const out = new Float32Array(6 * 6 * FLOATS);
  let o = 0;
  for (const [n, q] of faces)
    for (const k of [0, 1, 2, 0, 2, 3]) {
      out.set([...q[k], 0, 0, 0, 0, 0, 0, ...col, ...n, 4], o);
      o += FLOATS;
    }
  return out;
}

/** Луч по сетке (Amanatides–Woo). Промах по блокам — попадание в землю y = 0 внутри постройки. */
export function raycast(o: V3, d: V3, s: V3, solid: (x: number, y: number, z: number) => boolean): Hit | null {
  // вход в коробку сетки
  let t0 = 0,
    t1 = Infinity;
  for (let i = 0; i < 3; i++) {
    if (Math.abs(d[i]) < 1e-9) {
      if (o[i] < 0 || o[i] > s[i]) return ground(o, d, s);
      continue;
    }
    const a = (0 - o[i]) / d[i],
      b = (s[i] - o[i]) / d[i];
    t0 = Math.max(t0, Math.min(a, b));
    t1 = Math.min(t1, Math.max(a, b));
  }
  if (t0 > t1) return ground(o, d, s);
  const p = [0, 1, 2].map((i) => o[i] + d[i] * (t0 + 1e-6));
  const cell = p.map((v, i) => Math.min(s[i] - 1, Math.max(0, Math.floor(v)))) as V3;
  const step = d.map((v) => (v > 0 ? 1 : -1));
  const tMax = [0, 1, 2].map((i) => (Math.abs(d[i]) < 1e-9 ? Infinity : ((d[i] > 0 ? cell[i] + 1 : cell[i]) - o[i]) / d[i]));
  const tDelta = d.map((v) => (Math.abs(v) < 1e-9 ? Infinity : Math.abs(1 / v)));
  // нормаль входа: ось, по которой вошли
  let axis = [0, 1, 2].reduce((best, i) => (Math.abs(d[i]) > 1e-9 && Math.abs(((d[i] > 0 ? 0 : s[i]) - o[i]) / d[i] - t0) < 1e-6 ? i : best), 1);
  for (let n = 0; n < 4 * (s[0] + s[1] + s[2]); n++) {
    if (solid(cell[0], cell[1], cell[2])) {
      const normal: V3 = [0, 0, 0];
      normal[axis] = -step[axis];
      return { cell: [...cell] as V3, normal };
    }
    axis = tMax[0] < tMax[1] ? (tMax[0] < tMax[2] ? 0 : 2) : tMax[1] < tMax[2] ? 1 : 2;
    cell[axis] += step[axis];
    if (cell[axis] < 0 || cell[axis] >= s[axis]) return ground(o, d, s);
    tMax[axis] += tDelta[axis];
  }
  return ground(o, d, s);
}

function ground(o: V3, d: V3, s: V3): Hit | null {
  if (d[1] >= -1e-6 || o[1] <= 0) return null;
  const t = -o[1] / d[1];
  const x = Math.floor(o[0] + d[0] * t),
    z = Math.floor(o[2] + d[2] * t);
  if (x < 0 || z < 0 || x >= s[0] || z >= s[2]) return null;
  return { cell: [x, -1, z], normal: [0, 1, 0] };
}
