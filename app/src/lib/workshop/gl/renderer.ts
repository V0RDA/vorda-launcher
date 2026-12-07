// Рендер WebGL2-манекена (cosmetics-hd): одна программа на всё, по draw call на материал. Матрицы костей — в
// float-текстуре (texelFetch), поэтому вещей и узлов сколько угодно. Свет — студия как в гардеробе игры (NexusStudio):
// тёплый ключ сверху-слева, холодная заливка справа, контровой сзади; мягкая тень под ногами; частицы ауры — тем же
// шейдером (атлас ×цвет), обычные и со сложением. В кадре — только загрузка матриц и частиц в готовые буферы.
import { MATS, STRIDE, type Builder, type Mat } from './mesh';
import { m4, perspective, scale, translate } from './mat';
import type { Scene } from './scene';

const VS = `#version 300 es
layout(location=0) in vec3 aPos;
layout(location=1) in vec3 aNrm;
layout(location=2) in vec2 aUv;
layout(location=3) in vec4 aCol;
layout(location=4) in float aBone;
uniform highp sampler2D uBones;
uniform mat4 uViewProj;
out vec3 vN; out vec2 vUv; out vec4 vCol;
mat4 boneMat(int i) {
  int x = (i * 4) % 1024, y = (i * 4) / 1024;
  return mat4(texelFetch(uBones, ivec2(x, y), 0), texelFetch(uBones, ivec2(x + 1, y), 0), texelFetch(uBones, ivec2(x + 2, y), 0), texelFetch(uBones, ivec2(x + 3, y), 0));
}
void main() {
  mat4 M = boneMat(int(aBone + 0.5));
  vN = mat3(M) * aNrm;
  vUv = aUv;
  vCol = aCol;
  gl_Position = uViewProj * (M * vec4(aPos, 1.0));
}`;
// uMode: 0 — цвет со светом; 1 — текстура со светом и вырезом; 2 — цвет без света (свечение); 3 — текстура без света;
// 4 — частица (атлас × цвет); 5 — тень (круг по UV); 6 — ореол (цвет, сложение); 7 — картинка без света с прозрачностью
// (SVG-крылья). След предмета танца — режимом 6.
const FS = `#version 300 es
precision mediump float;
in vec3 vN; in vec2 vUv; in vec4 vCol;
uniform sampler2D uTex;
uniform int uMode;
uniform float uFade;
uniform vec3 uKey, uKeyC, uFill, uFillC, uRim, uRimC, uAmb;
out vec4 o;
vec3 light(vec3 n) {
  n = normalize(n);
  if (!gl_FrontFacing) n = -n;
  return uAmb + max(dot(n, uKey), 0.0) * uKeyC + max(dot(n, uFill), 0.0) * uFillC + max(dot(n, uRim), 0.0) * uRimC;
}
void main() {
  vec4 c = vCol;
  if (uMode == 1 || uMode == 3) {
    vec4 t = texture(uTex, vUv);
    if (t.a < 0.5) discard;
    c *= t;
  }
  if (uMode == 0 || uMode == 1) c.rgb *= light(vN);
  if (uMode == 7) {
    vec4 t = texture(uTex, vUv);
    if (t.a < 0.02) discard;
    c *= t;
  }
  if (uMode == 4) {
    vec4 t = texture(uTex, vUv);
    c = vec4(t.rgb * c.rgb, t.a * c.a);
  }
  if (uMode == 5) {
    float d = length(vUv * 2.0 - 1.0);
    c = vec4(0.0, 0.0, 0.0, 0.55 * (1.0 - smoothstep(0.15, 1.0, d)));
  }
  c.a *= uFade;
  if (uMode >= 4) c.rgb *= c.a; // смешение премультиплированным цветом (сложение и обычное — одной формулой)
  o = c;
}`;

/** Свет студии (оси манекена: y вниз, z к зрителю) — направления к источникам, цвета, рассеянный */
const LIGHT = {
  key: norm([-0.45, -0.75, 0.55]), keyC: [0.52, 0.49, 0.45],
  fill: norm([0.75, -0.05, 0.4]), fillC: [0.16, 0.19, 0.24],
  rim: norm([0.15, -0.35, -0.92]), rimC: [0.26, 0.28, 0.32],
  amb: [0.6, 0.6, 0.62],
};
function norm(v: number[]) {
  const l = Math.hypot(v[0], v[1], v[2]);
  return v.map((x) => x / l);
}

export type TexSlot = 'skin' | 'cape' | 'pet' | 'atlas' | 'sptex' | 'face' | 'wing';
const MAT_TEX: Partial<Record<Mat, TexSlot>> = { skin: 'skin', cape: 'cape', pet: 'pet', petGlow: 'pet', petGlass: 'pet', spskin: 'sptex', face: 'face', wing: 'wing' };
const MAT_MODE: Record<Mat, number> = { color: 0, skin: 1, cape: 1, pet: 1, petGlow: 3, glow: 2, glass: 0, petGlass: 1, halo: 6, spskin: 1, face: 1, wing: 7 };
const BLENDED = new Set<Mat>(['glass', 'petGlass', 'halo', 'wing']);

interface Part {
  vao: WebGLVertexArrayObject;
  vbo: WebGLBuffer;
  ibo: WebGLBuffer;
  count: number;
}

/** Есть ли WebGL2 (без него — статичный снимок CSS-манекена) */
export function hasWebGL2(): boolean {
  try {
    if (typeof document === 'undefined') return false;
    return !!document.createElement('canvas').getContext('webgl2');
  } catch {
    return false;
  }
}

let kind: 'hw' | 'sw' | null | undefined;
/**
 * Чем рисует браузер: видеокарта ('hw') или программно ('sw' — SwiftShader/WARP/llvmpipe: ПК без видеокарты или
 * со старым драйвером). Один пробный контекст за запуск. Программной отрисовке — без сглаживания и меньшая чёткость.
 */
/**
 * Во сколько раз холст плотнее CSS-пикселей (07.12, владелец: «примерка мыльная и зубчатая»). Никогда не ниже плотности
 * экрана (растянутый холст и есть «мыло»), не выше 2×. С видеокартой сглаживает MSAA контекста; без неё (SwiftShader,
 * MSAA дорог) неподвижный кадр рисуется с запасом 2× — браузер сжимает его, это и сглаживание; в движении — плотность
 * экрана, но не больше 1,25 (заливка пикселей — главная цена кадра без видеокарты). tier — ступень GlMannequin:
 * 0 — без видеокарты, 1 — встроенная или слабый ПК, 2 — полная.
 */
export function canvasScale(tier: number, moving: boolean, dpr = typeof window === 'undefined' ? 1 : window.devicePixelRatio || 1): number {
  const d = Math.max(1, dpr);
  if (!moving) return Math.min(2, tier === 0 ? Math.max(2, d) : d);
  return Math.min(tier === 2 ? 2 : tier === 1 ? 1.5 : 1.25, d);
}
/** Миниатюры (общий контекст, рисуются один раз и кэшируются): 2–3× — чётко на любом экране и сглажено сжатием. */
export const thumbScale = (dpr = typeof window === 'undefined' ? 1 : window.devicePixelRatio || 1) => Math.min(3, Math.max(2, dpr));

export function glKind(): 'hw' | 'sw' | null {
  if (kind !== undefined) return kind;
  try {
    const gl = document.createElement('canvas').getContext('webgl2');
    if (!gl) return (kind = null);
    const dbg = gl.getExtension('WEBGL_debug_renderer_info');
    const name = String(dbg ? gl.getParameter(dbg.UNMASKED_RENDERER_WEBGL) : gl.getParameter(gl.RENDERER));
    gl.getExtension('WEBGL_lose_context')?.loseContext();
    return (kind = /swiftshader|basic render|llvmpipe|software|warp/i.test(name) ? 'sw' : 'hw');
  } catch {
    return (kind = null);
  }
}

export class GlRenderer {
  /** программная отрисовка: без сглаживания (MSAA в SwiftShader дорог) */
  readonly software = glKind() === 'sw';
  /** ореолы светящихся частей (на слабом — выключены) */
  halos = true;
  gl: WebGL2RenderingContext;
  private prog: WebGLProgram;
  private u: Record<string, WebGLUniformLocation | null> = {};
  private parts = new Map<Mat, Part>();
  private tex: Partial<Record<TexSlot, WebGLTexture>> = {};
  private bones: WebGLTexture;
  private boneData = new Float32Array(1024 * 4 * 4);
  private boneRows = 4;
  private viewProj = m4();
  private proj = m4();
  private white: WebGLTexture;
  // частицы и тень: динамический буфер на cap спрайтов
  private fx: Part;
  private fxF = new Float32Array(0);
  private fxU = new Uint8Array(0);
  private fxCap = 0;
  lost = false;

  constructor(public canvas: HTMLCanvasElement | OffscreenCanvas, opts: { preserve?: boolean } = {}) {
    const gl = canvas.getContext('webgl2', { antialias: glKind() !== 'sw', alpha: true, premultipliedAlpha: true, preserveDrawingBuffer: !!opts.preserve, powerPreference: 'low-power' }) as WebGL2RenderingContext | null;
    if (!gl) throw new Error('webgl2');
    this.gl = gl;
    if ('addEventListener' in canvas) canvas.addEventListener('webglcontextlost', (e) => ((this.lost = true), e.preventDefault()));
    this.prog = program(gl, VS, FS);
    for (const n of ['uBones', 'uViewProj', 'uTex', 'uMode', 'uFade', 'uKey', 'uKeyC', 'uFill', 'uFillC', 'uRim', 'uRimC', 'uAmb']) this.u[n] = gl.getUniformLocation(this.prog, n);
    this.bones = gl.createTexture()!;
    gl.bindTexture(gl.TEXTURE_2D, this.bones);
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA32F, 1024, this.boneRows, 0, gl.RGBA, gl.FLOAT, this.boneData);
    nearest(gl);
    this.white = gl.createTexture()!;
    gl.bindTexture(gl.TEXTURE_2D, this.white);
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, 1, 1, 0, gl.RGBA, gl.UNSIGNED_BYTE, new Uint8Array([255, 255, 255, 255]));
    nearest(gl);
    this.fx = this.part();
    gl.useProgram(this.prog);
    gl.uniform3fv(this.u.uKey, LIGHT.key);
    gl.uniform3fv(this.u.uKeyC, LIGHT.keyC);
    gl.uniform3fv(this.u.uFill, LIGHT.fill);
    gl.uniform3fv(this.u.uFillC, LIGHT.fillC);
    gl.uniform3fv(this.u.uRim, LIGHT.rim);
    gl.uniform3fv(this.u.uRimC, LIGHT.rimC);
    gl.uniform3fv(this.u.uAmb, LIGHT.amb);
  }

  private part(): Part {
    const gl = this.gl;
    const vao = gl.createVertexArray()!, vbo = gl.createBuffer()!, ibo = gl.createBuffer()!;
    gl.bindVertexArray(vao);
    gl.bindBuffer(gl.ARRAY_BUFFER, vbo);
    gl.enableVertexAttribArray(0);
    gl.vertexAttribPointer(0, 3, gl.FLOAT, false, STRIDE, 0);
    gl.enableVertexAttribArray(1);
    gl.vertexAttribPointer(1, 3, gl.FLOAT, false, STRIDE, 12);
    gl.enableVertexAttribArray(2);
    gl.vertexAttribPointer(2, 2, gl.FLOAT, false, STRIDE, 24);
    gl.enableVertexAttribArray(3);
    gl.vertexAttribPointer(3, 4, gl.UNSIGNED_BYTE, true, STRIDE, 32);
    gl.enableVertexAttribArray(4);
    gl.vertexAttribPointer(4, 1, gl.FLOAT, false, STRIDE, 36);
    gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, ibo);
    gl.bindVertexArray(null);
    return { vao, vbo, ibo, count: 0 };
  }

  /** Геометрия образа — один раз на смену вещей */
  setScene(scene: Scene) {
    const gl = this.gl;
    for (const m of MATS) {
      const b: Builder = scene.B[m];
      let p = this.parts.get(m);
      if (!b.ni) {
        if (p) p.count = 0;
        continue;
      }
      if (!p) this.parts.set(m, (p = this.part()));
      gl.bindVertexArray(p.vao);
      gl.bindBuffer(gl.ARRAY_BUFFER, p.vbo);
      gl.bufferData(gl.ARRAY_BUFFER, b.f.subarray(0, b.n * 10), gl.STATIC_DRAW);
      gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, p.ibo);
      gl.bufferData(gl.ELEMENT_ARRAY_BUFFER, b.idx.subarray(0, b.ni), gl.STATIC_DRAW);
      p.count = b.ni;
    }
    gl.bindVertexArray(null);
    // костей больше, чем помещается в текстуру, — растим её (по 256 костей на строку)
    const rows = Math.max(1, Math.ceil(((scene.defs.length + 1) * 4) / 1024));
    if (rows > this.boneRows) {
      this.boneRows = rows;
      this.boneData = new Float32Array(1024 * 4 * rows);
      gl.bindTexture(gl.TEXTURE_2D, this.bones);
      gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA32F, 1024, rows, 0, gl.RGBA, gl.FLOAT, this.boneData);
    }
  }

  /** Текстура слота из картинки (скин, плащ, питомец — пиксельные; атлас частиц — сглаженный) */
  setTexture(slot: TexSlot, img: TexImageSource | null) {
    const gl = this.gl;
    if (!img) return void delete this.tex[slot];
    const t = this.tex[slot] ?? gl.createTexture()!;
    gl.bindTexture(gl.TEXTURE_2D, t);
    gl.pixelStorei(gl.UNPACK_PREMULTIPLY_ALPHA_WEBGL, false);
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, img);
    if (slot === 'atlas') {
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.LINEAR);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
    } else nearest(gl);
    this.tex[slot] = t;
  }
  hasTexture(slot: TexSlot) {
    return !!this.tex[slot];
  }

  /** Буфер частиц на cap спрайтов (+1 — тень); растёт по требованию */
  /** Буфер частиц (тот же объект каждый кадр — без аллокаций) */
  readonly fx2 = { f: new Float32Array(0), u: new Uint8Array(0) };
  fxBuffer(cap: number): { f: Float32Array; u: Uint8Array } {
    if (cap + 1 > this.fxCap) {
      this.fxCap = Math.max(64, cap + 1);
      this.fxF = new Float32Array(this.fxCap * 4 * 10);
      this.fxU = new Uint8Array(this.fxF.buffer);
      const idx = new Uint32Array(this.fxCap * 6);
      for (let i = 0; i < this.fxCap; i++) idx.set([i * 4, i * 4 + 1, i * 4 + 2, i * 4 + 2, i * 4 + 3, i * 4], i * 6);
      const gl = this.gl;
      gl.bindVertexArray(this.fx.vao);
      gl.bindBuffer(gl.ARRAY_BUFFER, this.fx.vbo);
      gl.bufferData(gl.ARRAY_BUFFER, this.fxF.byteLength, gl.DYNAMIC_DRAW);
      gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, this.fx.ibo);
      gl.bufferData(gl.ELEMENT_ARRAY_BUFFER, idx, gl.STATIC_DRAW);
      gl.bindVertexArray(null);
    }
    this.fx2.f = this.fxF;
    this.fx2.u = this.fxU;
    return this.fx2;
  }

  /**
   * Кадр: размер холста (CSS-пиксели), масштаб px (экранных пикселей на пиксель скина), мировые матрицы костей,
   * частицы: [0, nNormal) — обычные, [nNormal, nNormal + nAdd) — со сложением; тень — последний спрайт буфера.
   */
  render(cssW: number, cssH: number, dpr: number, px: number, world: Float32Array, nBones: number, fade: number, fx: { normal: number; add: number; trail: number; shadow: number } | null) {
    const gl = this.gl;
    const W = Math.max(1, Math.round(cssW * dpr)), H = Math.max(1, Math.round(cssH * dpr));
    const cv = this.canvas as HTMLCanvasElement;
    if (cv.width !== W || cv.height !== H) (cv.width = W), (cv.height = H);
    gl.viewport(0, 0, W, H);
    gl.clearColor(0, 0, 0, 0);
    gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);
    // камера как perspective: 1400px у CSS-манекена: смотрим на середину роста (0, 16) с 1400/px пикселей скина
    const dist = 1400 / px, hSkin = cssH / px;
    perspective(this.proj, 2 * Math.atan(hSkin / 2 / dist), cssW / cssH, Math.max(1, dist - 80), dist + 80);
    const v = this.viewProj;
    v.set(this.proj);
    translate(v, 0, 0, -dist);
    scale(v, 1, -1, 1);
    translate(v, 0, -16, 0);
    // кости: мировые + единичная последней (частицы и тень уже в мировых координатах)
    const bd = this.boneData;
    bd.set(world); // world — ровно nBones матриц (Scene.world)
    bd.fill(0, nBones * 16, nBones * 16 + 16);
    bd[nBones * 16] = bd[nBones * 16 + 5] = bd[nBones * 16 + 10] = bd[nBones * 16 + 15] = 1;
    gl.useProgram(this.prog);
    gl.activeTexture(gl.TEXTURE1);
    gl.bindTexture(gl.TEXTURE_2D, this.bones);
    gl.texSubImage2D(gl.TEXTURE_2D, 0, 0, 0, 1024, Math.ceil(((nBones + 1) * 4) / 1024), gl.RGBA, gl.FLOAT, bd);
    gl.uniform1i(this.u.uBones, 1);
    gl.uniformMatrix4fv(this.u.uViewProj, false, v);
    gl.uniform1i(this.u.uTex, 0);
    gl.uniform1f(this.u.uFade, fade);
    gl.activeTexture(gl.TEXTURE0);
    gl.enable(gl.DEPTH_TEST);
    gl.disable(gl.CULL_FACE);
    gl.depthMask(true);
    gl.disable(gl.BLEND);
    for (const m of MATS) if (!BLENDED.has(m)) this.draw(m);
    gl.enable(gl.BLEND);
    gl.depthMask(false);
    gl.blendFunc(gl.ONE, gl.ONE_MINUS_SRC_ALPHA);
    if (fx && fx.shadow >= 0) this.drawFx(5, fx.shadow, 1, null);
    gl.blendFuncSeparate(gl.SRC_ALPHA, gl.ONE_MINUS_SRC_ALPHA, gl.ONE, gl.ONE_MINUS_SRC_ALPHA);
    this.draw('glass');
    this.draw('petGlass');
    gl.blendFunc(gl.ONE, gl.ONE_MINUS_SRC_ALPHA); // крылья-картинки: цвет умножен на альфу в шейдере (режим 7)
    this.draw('wing');
    gl.blendFunc(gl.ONE, gl.ONE); // ореол: цвет уже умножен на альфу в шейдере (режим 6)
    if (this.halos) this.draw('halo');
    if (fx) {
      gl.blendFunc(gl.ONE, gl.ONE_MINUS_SRC_ALPHA);
      if (fx.normal) this.drawFx(4, 0, fx.normal, 'atlas');
      gl.blendFunc(gl.ONE, gl.ONE);
      if (fx.add) this.drawFx(4, fx.normal, fx.add, 'atlas');
      if (fx.trail) this.drawFx(6, fx.normal + fx.add, fx.trail, null); // след взмаха предмета (сложение)
    }
    gl.depthMask(true);
    gl.disable(gl.BLEND);
  }
  private draw(m: Mat) {
    const p = this.parts.get(m);
    if (!p || !p.count) return;
    const gl = this.gl, slot = MAT_TEX[m];
    if (slot && !this.tex[slot]) return; // текстура ещё грузится
    gl.uniform1i(this.u.uMode, MAT_MODE[m]);
    gl.bindTexture(gl.TEXTURE_2D, slot ? this.tex[slot]! : this.white);
    gl.bindVertexArray(p.vao);
    gl.drawElements(gl.TRIANGLES, p.count, gl.UNSIGNED_INT, 0);
  }
  /** Загрузить n спрайтов с позиции from и нарисовать (режим mode) */
  private drawFx(mode: number, from: number, n: number, slot: TexSlot | null) {
    if (n <= 0 || (slot && !this.tex[slot])) return;
    const gl = this.gl;
    gl.uniform1i(this.u.uMode, mode);
    gl.bindTexture(gl.TEXTURE_2D, slot ? this.tex[slot]! : this.white);
    gl.bindVertexArray(this.fx.vao);
    gl.bindBuffer(gl.ARRAY_BUFFER, this.fx.vbo);
    gl.bufferSubData(gl.ARRAY_BUFFER, from * 160, this.fxF, from * 40, n * 40);
    gl.drawElements(gl.TRIANGLES, n * 6, gl.UNSIGNED_INT, from * 24);
  }
  dispose() {
    const gl = this.gl;
    for (const p of [...this.parts.values(), this.fx]) gl.deleteVertexArray(p.vao), gl.deleteBuffer(p.vbo), gl.deleteBuffer(p.ibo);
    for (const t of Object.values(this.tex)) gl.deleteTexture(t!);
    gl.deleteTexture(this.bones);
    gl.deleteTexture(this.white);
    gl.deleteProgram(this.prog);
    gl.getExtension('WEBGL_lose_context')?.loseContext();
  }
}

function nearest(gl: WebGL2RenderingContext) {
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.NEAREST);
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.NEAREST);
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
}
function program(gl: WebGL2RenderingContext, vs: string, fs: string): WebGLProgram {
  const sh = (type: number, src: string) => {
    const s = gl.createShader(type)!;
    gl.shaderSource(s, src);
    gl.compileShader(s);
    if (!gl.getShaderParameter(s, gl.COMPILE_STATUS)) throw new Error(gl.getShaderInfoLog(s) ?? 'shader');
    return s;
  };
  const p = gl.createProgram()!;
  gl.attachShader(p, sh(gl.VERTEX_SHADER, vs));
  gl.attachShader(p, sh(gl.FRAGMENT_SHADER, fs));
  gl.linkProgram(p);
  if (!gl.getProgramParameter(p, gl.LINK_STATUS)) throw new Error(gl.getProgramInfoLog(p) ?? 'link');
  return p;
}
