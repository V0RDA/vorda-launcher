// Свой WebGL 1-рендер постройки (без three.js): атлас из текстур игры на ПК смотрящего, два прохода
// (непрозрачное и стекло/вода), освещение Ламберта + «время суток», светящиеся блоки ночью, LOD на дальнем плане.
import { buildMesh, FLOATS, type Mesh, type Tile } from './mesh';
import type { Build } from './vmus';
import type { Look } from './api';
import { worldMesh, type WorldPreview } from './world';

const TILE = 16;

/** Атлас: первая квадратная «кадр»-плитка каждой текстуры, 16×16, с пометкой «без прозрачных пикселей». */
export async function buildAtlas(urls: string[]): Promise<{ canvas: HTMLCanvasElement; tiles: Tile[] }> {
  const cols = Math.max(1, Math.ceil(Math.sqrt(urls.length)));
  const side = cols * TILE;
  const canvas = document.createElement('canvas');
  canvas.width = canvas.height = side;
  const g = canvas.getContext('2d', { willReadFrequently: true })!;
  g.imageSmoothingEnabled = false;
  const tiles: Tile[] = [];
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
  imgs.forEach((img, n) => {
    const x = (n % cols) * TILE,
      y = Math.floor(n / cols) * TILE;
    let opaque = false;
    if (img) {
      // Анимация — полоса кадров сверху вниз: берём первый квадрат.
      g.drawImage(img, 0, 0, img.width, Math.min(img.width, img.height), x, y, TILE, TILE);
      const px = g.getImageData(x, y, TILE, TILE).data;
      opaque = true;
      for (let i = 3; i < px.length; i += 4) if (px[i] < 250) { opaque = false; break; }
    }
    // Полтекселя внутрь — без «швов» соседних плиток.
    const h = 0.5 / side;
    tiles.push({ x: x / side + h, y: y / side + h, w: TILE / side - 2 * h, h: TILE / side - 2 * h, opaque: img ? opaque : false });
  });
  return { canvas, tiles };
}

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
  if(v_flag>1.5) lit=mix(lit,c.rgb*1.15,u_glow);
  gl_FragColor=vec4(lit,u_alpha<1.0?c.a*u_alpha:1.0);
}`;

/** Время суток 0..24 → солнце, свет, небо. */
export function daylight(hour: number) {
  const t = (((hour % 24) + 24) % 24) / 24;
  const el = Math.sin((t - 0.25) * Math.PI * 2); // −1 полночь … 1 полдень
  const az = t * Math.PI * 2;
  const day = Math.max(0, el);
  const dusk = Math.max(0, 1 - Math.abs(el) * 3.2); // рассвет/закат
  const night = Math.max(0, -el);
  const sunUp = el > -0.05;
  const dir = sunUp ? [Math.cos(az) * 0.8, Math.max(0.15, el), Math.sin(az) * 0.6 + 0.3] : [-Math.cos(az) * 0.6, Math.max(0.2, night), 0.4]; // ночью — луна
  const len = Math.hypot(dir[0], dir[1], dir[2]);
  const sun = dir.map((v) => v / len) as [number, number, number];
  const sunCol: [number, number, number] = sunUp ? [0.62 + dusk * 0.35, 0.6 + dusk * 0.08, 0.55 - dusk * 0.2].map((v) => v * (0.35 + day * 0.65)) as [number, number, number] : [0.12, 0.15, 0.25];
  const amb: [number, number, number] = [0.25 + day * 0.32 + dusk * 0.06, 0.27 + day * 0.32, 0.36 + day * 0.28].map((v) => v * (1 - night * 0.45)) as [number, number, number];
  const sky = sunUp
    ? dusk > 0.35
      ? ['#f2a265', '#6b5c8e']
      : ['#8ec8ff', '#3d7fd0']
    : ['#1a2342', '#05070f'];
  return { sun, sunCol, amb, glow: Math.min(1, 0.25 + night * 1.6 + dusk * 0.3), sky, night: night > 0.15 };
}

type M4 = Float32Array;
function persp(fov: number, aspect: number, near: number, far: number): M4 {
  const f = 1 / Math.tan(fov / 2),
    nf = 1 / (near - far);
  return new Float32Array([f / aspect, 0, 0, 0, 0, f, 0, 0, 0, 0, (far + near) * nf, -1, 0, 0, 2 * far * near * nf, 0]);
}
function lookAt(e: number[], c: number[]): M4 {
  let zx = e[0] - c[0],
    zy = e[1] - c[1],
    zz = e[2] - c[2];
  let l = Math.hypot(zx, zy, zz) || 1;
  zx /= l; zy /= l; zz /= l;
  let xx = zz,
    xy = 0,
    xz = -zx; // up (0,1,0) × z
  l = Math.hypot(xx, xy, xz) || 1;
  xx /= l; xy /= l; xz /= l;
  const yx = zy * xz - zz * xy,
    yy = zz * xx - zx * xz,
    yz = zx * xy - zy * xx;
  return new Float32Array([xx, yx, zx, 0, xy, yy, zy, 0, xz, yz, zz, 0, -(xx * e[0] + xy * e[1] + xz * e[2]), -(yx * e[0] + yy * e[1] + yz * e[2]), -(zx * e[0] + zy * e[1] + zz * e[2]), 1]);
}
function mul(a: M4, b: M4): M4 {
  const o = new Float32Array(16);
  for (let i = 0; i < 4; i++) for (let j = 0; j < 4; j++) { let s = 0; for (let k = 0; k < 4; k++) s += a[k * 4 + j] * b[i * 4 + k]; o[i * 4 + j] = s; }
  return o;
}

export interface Camera {
  yaw: number;
  pitch: number;
  dist: number;
  pan: [number, number, number];
}

interface Gpu {
  solid: WebGLBuffer | null;
  glass: WebGLBuffer | null;
  nSolid: number;
  nGlass: number;
}

/** Рендер одной постройки на canvas. Рисует по запросу (draw), без постоянного цикла. */
export class BuildRenderer {
  gl: WebGLRenderingContext;
  private prog: WebGLProgram;
  private tex: WebGLTexture | null = null;
  private near: Gpu | null = null;
  private far: Gpu | null = null;
  private farMesh: (() => Mesh) | null = null;
  size: [number, number, number] = [1, 1, 1];
  cam: Camera = { yaw: 0.75, pitch: 0.5, dist: 30, pan: [0, 0, 0] };
  hour = 12;
  stats = { quads: 0, saved: 0, lod: false };

  /** null — WebGL на этом ПК недоступен (тогда — запасной вид). */
  static create(canvas: HTMLCanvasElement, opts: { keep?: boolean } = {}): BuildRenderer | null {
    const gl = canvas.getContext('webgl', { antialias: true, alpha: true, premultipliedAlpha: false, preserveDrawingBuffer: !!opts.keep }) as WebGLRenderingContext | null;
    if (!gl) return null;
    try {
      return new BuildRenderer(gl);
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

  private upload(m: Mesh): Gpu {
    const gl = this.gl;
    const buf = (a: Float32Array) => {
      if (!a.length) return null;
      const b = gl.createBuffer();
      gl.bindBuffer(gl.ARRAY_BUFFER, b);
      gl.bufferData(gl.ARRAY_BUFFER, a, gl.STATIC_DRAW);
      return b;
    };
    return { solid: buf(m.solid), glass: buf(m.glass), nSolid: m.solid.length / FLOATS, nGlass: m.glass.length / FLOATS };
  }

  private free(g: Gpu | null) {
    if (!g) return;
    this.gl.deleteBuffer(g.solid);
    this.gl.deleteBuffer(g.glass);
  }

  /** Загрузить постройку: атлас из текстур игры и геометрию (ближний план сразу, LOD — по требованию). */
  async load(build: Build, look: Look) {
    const gl = this.gl;
    const { canvas, tiles } = await buildAtlas(look.textures);
    if (this.tex) gl.deleteTexture(this.tex);
    this.tex = gl.createTexture();
    gl.bindTexture(gl.TEXTURE_2D, this.tex);
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, canvas);
    for (const [k, v] of [[gl.TEXTURE_MIN_FILTER, gl.NEAREST], [gl.TEXTURE_MAG_FILTER, gl.NEAREST], [gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE], [gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE]]) gl.texParameteri(gl.TEXTURE_2D, k, v);
    const mesh = buildMesh(build, look, tiles);
    this.free(this.near);
    this.free(this.far);
    this.near = this.upload(mesh);
    this.far = null;
    this.farMesh = Math.max(build.sx, build.sy, build.sz) > 24 ? () => buildMesh(build, look, tiles, { lod: true }) : null;
    this.size = [build.sx, build.sy, build.sz];
    this.stats = { quads: mesh.quads, saved: mesh.saved, lod: false };
    this.reset();
  }

  /** Мир Витрины (world.ts): плитки VMUW в общей палитре; LOD уже в самих плитках, дальний план не нужен. */
  async loadWorld(w: WorldPreview, look: Look) {
    const gl = this.gl;
    const { canvas, tiles } = await buildAtlas(look.textures);
    if (this.tex) gl.deleteTexture(this.tex);
    this.tex = gl.createTexture();
    gl.bindTexture(gl.TEXTURE_2D, this.tex);
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, canvas);
    for (const [k, v] of [[gl.TEXTURE_MIN_FILTER, gl.NEAREST], [gl.TEXTURE_MAG_FILTER, gl.NEAREST], [gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE], [gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE]]) gl.texParameteri(gl.TEXTURE_2D, k, v);
    const mesh = worldMesh(w, look, tiles);
    this.free(this.near);
    this.free(this.far);
    this.near = this.upload(mesh);
    this.far = null;
    this.farMesh = null;
    this.size = [w.ax, w.ay, w.az];
    this.stats = { quads: mesh.quads, saved: mesh.saved, lod: false };
    this.reset();
    this.cam.pitch = 0.62;
  }

  reset() {
    const m = Math.max(...this.size);
    this.cam = { yaw: 0.75, pitch: 0.5, dist: m * 1.9 + 6, pan: [0, 0, 0] };
  }

  get maxDist() {
    return Math.max(...this.size) * 5 + 20;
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
    if (!this.near || !this.tex) return;
    const [sx, sy, sz] = this.size;
    const { yaw, pitch, dist, pan } = this.cam;
    const target = [sx / 2 + pan[0], sy / 2.4 + pan[1], sz / 2 + pan[2]];
    const eye = [target[0] + Math.cos(yaw) * Math.cos(pitch) * dist, target[1] + Math.sin(pitch) * dist, target[2] + Math.sin(yaw) * Math.cos(pitch) * dist];
    const mvp = mul(persp(0.8, w / h, Math.max(0.1, dist / 200), dist * 4 + Math.max(sx, sy, sz) * 2), lookAt(eye, target));
    // Дальний план: постройка крупнее 24 блоков и камера далеко — геометрия в половинном разрешении.
    const lod = !!this.farMesh && dist > Math.max(sx, sy, sz) * 2.8;
    if (lod && !this.far && this.farMesh) this.far = this.upload(this.farMesh());
    const g = lod && this.far ? this.far : this.near;
    this.stats.lod = g === this.far;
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
    // 1) непрозрачное (с вырезом по альфе — листва, цветы); 2) стекло и вода — со смешиванием, без записи глубины.
    gl.disable(gl.BLEND);
    gl.depthMask(true);
    gl.uniform1f(u('u_alpha'), 1);
    if (g.solid) {
      bind(g.solid);
      gl.drawArrays(gl.TRIANGLES, 0, g.nSolid);
    }
    if (g.glass) {
      gl.enable(gl.BLEND);
      gl.blendFunc(gl.SRC_ALPHA, gl.ONE_MINUS_SRC_ALPHA);
      gl.depthMask(false);
      gl.uniform1f(u('u_alpha'), 0.82);
      bind(g.glass);
      gl.drawArrays(gl.TRIANGLES, 0, g.nGlass);
      gl.depthMask(true);
    }
  }

  dispose() {
    this.free(this.near);
    this.free(this.far);
    if (this.tex) this.gl.deleteTexture(this.tex);
    this.near = this.far = null;
    this.gl.getExtension('WEBGL_lose_context')?.loseContext();
  }
}

/** Запасной вид без WebGL: изометрия на canvas 2D (только внешние грани, нейтральные цвета). */
export function drawIsometric(canvas: HTMLCanvasElement, build: Build, look: Look) {
  const g = canvas.getContext('2d');
  if (!g) return;
  const dpr = Math.min(window.devicePixelRatio || 1, 2);
  canvas.width = Math.round(canvas.clientWidth * dpr) || 320;
  canvas.height = Math.round(canvas.clientHeight * dpr) || 200;
  const { sx, sy, sz, indices } = build;
  const s = Math.min(canvas.width / ((sx + sz) * 0.9 + 2), canvas.height / ((sx + sz) * 0.45 + sy + 2));
  const ox = canvas.width / 2 - ((sx - sz) * s * 0.9) / 2,
    oy = canvas.height / 2 + (sy * s) / 2 - ((sx + sz) * s * 0.45) / 2;
  const P = (x: number, y: number, z: number): [number, number] => [ox + (x - z) * s * 0.9, oy + (x + z) * s * 0.45 - y * s];
  const at = (x: number, y: number, z: number) => (x < 0 || y < 0 || z < 0 || x >= sx || y >= sy || z >= sz ? 0 : indices[(y * sz + z) * sx + x]);
  const hex = (c: number, k: number) => `rgb(${(((c >> 16) & 255) * k) | 0},${(((c >> 8) & 255) * k) | 0},${((c & 255) * k) | 0})`;
  let drawn = 0;
  for (let sum = 0; sum < sx + sy + sz && drawn < 60000; sum++)
    for (let y = 0; y < sy; y++)
      for (let x = 0; x < sx; x++) {
        const z = sum - x - y;
        if (z < 0 || z >= sz) continue;
        const v = at(x, y, z);
        const b = look.blocks[v];
        if (!v || !b || b.kind === 'air') continue;
        if (at(x, y + 1, z) && at(x + 1, y, z) && at(x, y, z + 1)) continue;
        const poly = (pts: [number, number][], k: number) => {
          g.beginPath();
          pts.forEach(([px, py], i) => (i ? g.lineTo(px, py) : g.moveTo(px, py)));
          g.closePath();
          g.fillStyle = hex(b.color, k);
          g.fill();
        };
        poly([P(x, y + 1, z), P(x + 1, y + 1, z), P(x + 1, y + 1, z + 1), P(x, y + 1, z + 1)], 1);
        poly([P(x + 1, y, z), P(x + 1, y + 1, z), P(x + 1, y + 1, z + 1), P(x + 1, y, z + 1)], 0.72);
        poly([P(x, y, z + 1), P(x + 1, y, z + 1), P(x + 1, y + 1, z + 1), P(x, y + 1, z + 1)], 0.84);
        drawn++;
      }
}
