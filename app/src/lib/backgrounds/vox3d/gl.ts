// WebGL2-рендерер кинематографичного фона: мир блоков → трассировка лучей (SCENE_FS) → свечение → итог.
// Живой режим: 30 кадров/с, разрешение трассировки подстраивается под видеокарту.
// Статичный режим (нет движения/слабый ПК): кадр считается полосами за несколько кадров и больше не перерисовывается.
import { VS, SCENE_FS, BRIGHT_FS, BLUR_FS, FINAL_FS } from './shaders';
import { buildAtlas, MATS, type Atlas } from './materials';
import type { World } from './world';
import type { Scene3D } from './scenes';

type GL = WebGL2RenderingContext;

export interface Vox3DOptions {
  animate: boolean;
  quality: 'beauty' | 'balance' | 'low';
  parallax?: boolean;
  /** Поднять горизонт (главная: внизу карточки) — камера чуть ниже смотрит */
  lift?: number;
}

const CAP = { beauty: 3840, balance: 2560, low: 1600 };
/** Начальная доля разрешения для трассировки */
const SCALE0 = { beauty: 0.75, balance: 0.55, low: 0.4 };
const STEPS = { beauty: 420, balance: 320, low: 220 };

let atlasCache: Atlas | null = null;

function compile(gl: GL, type: number, src: string) {
  const s = gl.createShader(type)!;
  gl.shaderSource(s, src);
  gl.compileShader(s);
  if (!gl.getShaderParameter(s, gl.COMPILE_STATUS)) throw new Error(gl.getShaderInfoLog(s) ?? 'shader');
  return s;
}
function program(gl: GL, fs: string) {
  const p = gl.createProgram()!;
  const v = compile(gl, gl.VERTEX_SHADER, VS);
  const f = compile(gl, gl.FRAGMENT_SHADER, fs);
  gl.attachShader(p, v);
  gl.attachShader(p, f);
  gl.bindAttribLocation(p, 0, 'aPos');
  gl.linkProgram(p);
  gl.deleteShader(v);
  gl.deleteShader(f);
  if (!gl.getProgramParameter(p, gl.LINK_STATUS)) throw new Error(gl.getProgramInfoLog(p) ?? 'link');
  const u = new Map<string, WebGLUniformLocation | null>();
  return { p, u: (n: string) => (u.has(n) ? u.get(n)! : (u.set(n, gl.getUniformLocation(p, n)), u.get(n)!)) };
}

interface Target {
  fb: WebGLFramebuffer;
  tex: WebGLTexture;
  w: number;
  h: number;
}

export class Vox3D {
  readonly canvas: HTMLCanvasElement;
  private gl: GL;
  private scene: Scene3D;
  private world: World;
  private opt: Vox3DOptions;
  private pScene;
  private pBright;
  private pBlur;
  private pFinal;
  private vao: WebGLVertexArrayObject;
  private buf: WebGLBuffer;
  private tWorld: WebGLTexture;
  private tBrick: WebGLTexture;
  private tAtlas: WebGLTexture;
  private tMat: WebGLTexture;
  private A: Target | null = null;
  private B1: Target | null = null;
  private B2: Target | null = null;
  private W = 0;
  private H = 0;
  private scale = 0.55;
  private raf = 0;
  private live = false;
  private last = 0;
  private t = 0;
  private mx = 0;
  private my = 0;
  private tx = 0;
  private ty = 0;
  private probe = { n: 0, t0: 0 };
  /** Статичный кадр готов (полосы досчитаны) */
  done = false;
  private strip = 0;
  pixelated = false;
  onresize: (() => void) | null = null;
  ondone: (() => void) | null = null;
  lost = false;

  constructor(canvas: HTMLCanvasElement, scene: Scene3D, world: World, opt: Vox3DOptions) {
    this.canvas = canvas;
    const gl = canvas.getContext('webgl2', { antialias: false, alpha: false, depth: false, stencil: false, powerPreference: 'high-performance', preserveDrawingBuffer: true });
    if (!gl) throw new Error('webgl2');
    this.gl = gl;
    if (!gl.getExtension('EXT_color_buffer_float') && !gl.getExtension('EXT_color_buffer_half_float')) throw new Error('float');
    this.scene = scene;
    this.world = world;
    this.opt = opt;
    this.scale = SCALE0[opt.quality];
    this.t = scene.time ?? 20;
    canvas.addEventListener('webglcontextlost', this.onLost);
    this.pScene = program(gl, SCENE_FS);
    this.pBright = program(gl, BRIGHT_FS);
    this.pBlur = program(gl, BLUR_FS);
    this.pFinal = program(gl, FINAL_FS);
    this.vao = gl.createVertexArray()!;
    gl.bindVertexArray(this.vao);
    this.buf = gl.createBuffer()!;
    gl.bindBuffer(gl.ARRAY_BUFFER, this.buf);
    gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 3, -1, -1, 3]), gl.STATIC_DRAW);
    gl.enableVertexAttribArray(0);
    gl.vertexAttribPointer(0, 2, gl.FLOAT, false, 0, 0);
    // мир — 3D-текстура id блоков
    this.tWorld = gl.createTexture()!;
    gl.bindTexture(gl.TEXTURE_3D, this.tWorld);
    gl.pixelStorei(gl.UNPACK_ALIGNMENT, 1);
    gl.texImage3D(gl.TEXTURE_3D, 0, gl.R8UI, world.X, world.Y, world.Z, 0, gl.RED_INTEGER, gl.UNSIGNED_BYTE, world.data);
    for (const k of [gl.TEXTURE_MIN_FILTER, gl.TEXTURE_MAG_FILTER]) gl.texParameteri(gl.TEXTURE_3D, k, gl.NEAREST);
    // занятость кубов 4×4×4 — пустые луч пролетает за один шаг (небо, воздух над морем)
    const BX = Math.ceil(world.X / 4);
    const BY = Math.ceil(world.Y / 4);
    const BZ = Math.ceil(world.Z / 4);
    const occ = new Uint8Array(BX * BY * BZ);
    const d = world.data;
    for (let z = 0; z < world.Z; z++)
      for (let y = 0; y < world.Y; y++) {
        const row = (z * world.Y + y) * world.X;
        const ob = ((z >> 2) * BY + (y >> 2)) * BX;
        for (let x = 0; x < world.X; x++) if (d[row + x]) occ[ob + (x >> 2)] = 1;
      }
    this.tBrick = gl.createTexture()!;
    gl.bindTexture(gl.TEXTURE_3D, this.tBrick);
    gl.texImage3D(gl.TEXTURE_3D, 0, gl.R8UI, BX, BY, BZ, 0, gl.RED_INTEGER, gl.UNSIGNED_BYTE, occ);
    for (const k of [gl.TEXTURE_MIN_FILTER, gl.TEXTURE_MAG_FILTER]) gl.texParameteri(gl.TEXTURE_3D, k, gl.NEAREST);
    // атлас текстур блоков и таблица материалов
    const at = (atlasCache ??= buildAtlas());
    this.tAtlas = gl.createTexture()!;
    gl.bindTexture(gl.TEXTURE_2D, this.tAtlas);
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA8, at.w, at.h, 0, gl.RGBA, gl.UNSIGNED_BYTE, at.data);
    this.nearest(gl.TEXTURE_2D);
    this.tMat = gl.createTexture()!;
    gl.bindTexture(gl.TEXTURE_2D, this.tMat);
    const md = new Uint8Array(MATS.length * 8);
    md.set(at.table);
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA8UI, MATS.length * 2, 1, 0, gl.RGBA_INTEGER, gl.UNSIGNED_BYTE, md);
    this.nearest(gl.TEXTURE_2D);
  }

  private onLost = (e: Event) => {
    e.preventDefault();
    this.lost = true;
    this.stop();
    this.onlost?.();
  };
  onlost: (() => void) | null = null;
  /** Живой режим не по силам — перешли на статичный кадр */
  onslow: (() => void) | null = null;

  private nearest(target: number) {
    const gl = this.gl;
    gl.texParameteri(target, gl.TEXTURE_MIN_FILTER, gl.NEAREST);
    gl.texParameteri(target, gl.TEXTURE_MAG_FILTER, gl.NEAREST);
    gl.texParameteri(target, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
    gl.texParameteri(target, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
  }

  private target(w: number, h: number): Target {
    const gl = this.gl;
    const tex = gl.createTexture()!;
    gl.bindTexture(gl.TEXTURE_2D, tex);
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA16F, w, h, 0, gl.RGBA, gl.HALF_FLOAT, null);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.LINEAR);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
    const fb = gl.createFramebuffer()!;
    gl.bindFramebuffer(gl.FRAMEBUFFER, fb);
    gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, tex, 0);
    return { fb, tex, w, h };
  }
  private dropTarget(t: Target | null) {
    if (!t) return;
    this.gl.deleteFramebuffer(t.fb);
    this.gl.deleteTexture(t.tex);
  }
  private targets() {
    for (const t of [this.A, this.B1, this.B2]) this.dropTarget(t);
    const s = this.opt.animate ? this.scale : 1;
    const aw = Math.max(16, Math.round(this.W * s));
    const ah = Math.max(16, Math.round(this.H * s));
    this.A = this.target(aw, ah);
    const bw = Math.max(8, Math.round(aw / 4));
    const bh = Math.max(8, Math.round(ah / 4));
    this.B1 = this.target(bw, bh);
    this.B2 = this.target(bw, bh);
    this.done = false;
    this.strip = 0;
  }

  resize(cssW: number, cssH: number, dpr = window.devicePixelRatio || 1) {
    const devW = Math.max(1, Math.round(cssW * dpr));
    const k = Math.max(1, Math.ceil(devW / CAP[this.opt.quality]));
    const W = Math.max(1, Math.round((cssW * dpr) / k));
    const H = Math.max(1, Math.round((cssH * dpr) / k));
    this.pixelated = false;
    if (W === this.W && H === this.H && this.A) return;
    this.W = W;
    this.H = H;
    this.canvas.width = W;
    this.canvas.height = H;
    this.targets();
    if (!this.live) this.kickStill();
    this.onresize?.();
  }

  setOptions(o: Partial<Vox3DOptions>) {
    const was = this.opt.animate;
    this.opt = { ...this.opt, ...o };
    if (was !== this.opt.animate && this.W) this.targets();
    if (!this.opt.animate) {
      this.stop();
      this.kickStill();
    }
  }

  setPointer(mx: number, my: number) {
    this.tx = mx;
    this.ty = my;
  }

  start() {
    if (this.lost) return;
    if (!this.opt.animate) return this.kickStill();
    if (this.live) return;
    this.live = true;
    this.last = performance.now();
    this.probe = { n: 0, t0: 0 };
    const loop = (now: number) => {
      if (!this.live) return;
      this.raf = requestAnimationFrame(loop);
      const dt = now - this.last;
      if (dt < 1000 / 30 - 3) return;
      this.last = now;
      const d = Math.min(0.1, dt / 1000);
      this.t += d;
      this.mx += (this.tx - this.mx) * Math.min(1, d * 2);
      this.my += (this.ty - this.my) * Math.min(1, d * 2);
      const t0 = performance.now();
      this.frame(true);
      if (this.probe.n === 0 && !this.probe.t0) {
        this.gl.finish();
        if (performance.now() - t0 > 150) {
          // видеокарта не тянет живую сцену — один красивый кадр вместо слайд-шоу
          this.stop();
          this.opt = { ...this.opt, animate: false };
          this.targets();
          this.kickStill();
          this.onslow?.();
          return;
        }
      }
      this.watch(now);
    };
    this.raf = requestAnimationFrame(loop);
  }

  /** Идёт ли живой цикл */
  running(): boolean {
    return this.live;
  }
  stop() {
    this.live = false;
    cancelAnimationFrame(this.raf);
    this.raf = 0;
  }

  /** Статичный кадр: полосами по кадрам, чтобы не подвесить окно даже без видеокарты. */
  private kickStill() {
    if (this.done || this.lost || !this.A) return;
    cancelAnimationFrame(this.raf);
    // полосы подбираются так, чтобы одна занимала ~50 мс: окно не подвисает, драйвер не сбрасывает контекст
    let rows = 8;
    const step = () => {
      if (this.lost || !this.A) return;
      const A = this.A;
      const h = Math.min(rows, A.h - this.strip);
      const t0 = performance.now();
      this.frame(false, this.strip, h);
      this.gl.finish();
      const ms = performance.now() - t0;
      this.strip += h;
      rows = Math.max(2, Math.min(256, Math.round(rows * Math.max(0.5, Math.min(2, 50 / Math.max(1, ms))))));
      if (this.strip < A.h) this.raf = requestAnimationFrame(step);
      else {
        this.post();
        this.done = true;
        this.ondone?.();
      }
    };
    this.raf = requestAnimationFrame(step);
  }

  /** Авто-качество: кадры не успевают (< 24 в секунду за 2 с) — трассировка в меньшем разрешении, и наоборот. */
  private watch(now: number) {
    const p = this.probe;
    if (!p.t0) p.t0 = now;
    p.n++;
    if (now - p.t0 < 2000) return;
    const fps = (p.n * 1000) / (now - p.t0);
    this.probe = { n: 0, t0: 0 };
    let s = this.scale;
    if (fps < 24) s = Math.max(0.25, s * 0.8);
    else if (fps > 29 && s < SCALE0[this.opt.quality]) s = Math.min(SCALE0[this.opt.quality], s * 1.1);
    if (Math.abs(s - this.scale) > 0.01) {
      this.scale = s;
      this.targets();
    }
  }

  private camera(): { pos: [number, number, number]; rot: Float32Array } {
    const c = this.scene.camera;
    const t = this.opt.animate ? this.t : (this.scene.time ?? 20);
    const k = this.opt.parallax && this.opt.animate ? 1 : 0;
    // медленный пролёт по кругу малого радиуса + наклон от курсора
    const ph = (t / (c.period ?? 70)) * Math.PI * 2;
    const pos: [number, number, number] = [c.pos[0] + Math.sin(ph) * (c.sway?.[0] ?? 6), c.pos[1] + Math.sin(ph * 0.5) * (c.sway?.[1] ?? 1.2), c.pos[2] + Math.cos(ph) * (c.sway?.[2] ?? 3)];
    const yaw = c.yaw + Math.sin(ph) * (c.yawSway ?? 0.04) + this.mx * 0.035 * k;
    const pitch = c.pitch - (this.opt.lift ?? 0) * 0.6 + this.my * 0.02 * k;
    const cy = Math.cos(yaw), sy = Math.sin(yaw), cp = Math.cos(pitch), sp = Math.sin(pitch);
    // столбцы: right, up, forward
    const fwd = [sy * cp, sp, cy * cp];
    const right = [cy, 0, -sy];
    const up = [fwd[1] * right[2] - fwd[2] * right[1], fwd[2] * right[0] - fwd[0] * right[2], fwd[0] * right[1] - fwd[1] * right[0]];
    return { pos, rot: new Float32Array([...right, ...up, ...fwd]) };
  }

  private frame(full: boolean, y0 = 0, h = 0) {
    const gl = this.gl;
    const A = this.A!;
    const sc = this.scene;
    const env = sc.env;
    const { pos, rot } = this.camera();
    gl.bindVertexArray(this.vao);
    gl.bindFramebuffer(gl.FRAMEBUFFER, A.fb);
    gl.viewport(0, 0, A.w, A.h);
    if (!full) {
      gl.enable(gl.SCISSOR_TEST);
      gl.scissor(0, y0, A.w, h);
    }
    const P = this.pScene;
    gl.useProgram(P.p);
    gl.activeTexture(gl.TEXTURE0);
    gl.bindTexture(gl.TEXTURE_3D, this.tWorld);
    gl.uniform1i(P.u('uWorld'), 0);
    gl.activeTexture(gl.TEXTURE3);
    gl.bindTexture(gl.TEXTURE_3D, this.tBrick);
    gl.uniform1i(P.u('uBrick'), 3);
    gl.activeTexture(gl.TEXTURE1);
    gl.bindTexture(gl.TEXTURE_2D, this.tAtlas);
    gl.uniform1i(P.u('uAtlas'), 1);
    gl.activeTexture(gl.TEXTURE2);
    gl.bindTexture(gl.TEXTURE_2D, this.tMat);
    gl.uniform1i(P.u('uMat'), 2);
    gl.uniform3i(P.u('uSize'), this.world.X, this.world.Y, this.world.Z);
    gl.uniform2f(P.u('uRes'), A.w, A.h);
    gl.uniform3f(P.u('uCamPos'), pos[0], pos[1], pos[2]);
    gl.uniformMatrix3fv(P.u('uCamRot'), false, rot);
    gl.uniform1f(P.u('uFov'), Math.tan(((sc.camera.fov ?? 60) * Math.PI) / 360));
    gl.uniform1f(P.u('uTime'), this.opt.animate ? this.t : (sc.time ?? 20));
    const sd = sunDir(env.sunAz, env.sunEl);
    gl.uniform3f(P.u('uSunDir'), sd[0], sd[1], sd[2]);
    const v3 = (n: string, c: [number, number, number]) => gl.uniform3f(P.u(n), c[0], c[1], c[2]);
    v3('uSunCol', env.sunCol);
    v3('uZenith', env.zenith);
    v3('uHorizon', env.horizon);
    v3('uGround', env.ground ?? env.horizon);
    v3('uFogCol', env.fog);
    gl.uniform1f(P.u('uFogDensity'), env.fogDensity);
    gl.uniform1f(P.u('uFogHeight'), env.fogHeight ?? 20);
    v3('uAmbUp', env.ambUp);
    v3('uAmbDown', env.ambDown);
    gl.uniform1f(P.u('uSunSize'), env.sunSize ?? 0.0012);
    gl.uniform1f(P.u('uMoon'), env.moon ? 1 : 0);
    gl.uniform1f(P.u('uStars'), env.stars ?? 0);
    gl.uniform1f(P.u('uAurora'), env.aurora ? 1 : 0);
    v3('uAur1', env.aurora?.[0] ?? [0, 0, 0]);
    v3('uAur2', env.aurora?.[1] ?? [0, 0, 0]);
    gl.uniform1f(P.u('uClouds'), env.clouds ?? 0);
    gl.uniform1f(P.u('uCloudY'), env.cloudY ?? this.world.Y + 40);
    v3('uCloudCol', env.cloudCol ?? [1, 1, 1]);
    v3('uWaterCol', env.water ?? [0.1, 0.3, 0.5]);
    gl.uniform1f(P.u('uGlow'), env.glow ?? 1);
    const q = this.opt.quality;
    gl.uniform1i(P.u('uSteps'), full ? STEPS[q] : 560);
    gl.uniform1i(P.u('uShadowSteps'), full ? (q === 'low' ? 64 : 110) : 160);
    gl.uniform1i(P.u('uReflect'), q === 'low' && full ? 0 : 1);
    const L = this.world.lights.slice(0, 16);
    const lp = new Float32Array(64);
    const lc = new Float32Array(64);
    L.forEach((l, i) => {
      lp.set([l.x + 0.5, l.y + 0.5, l.z + 0.5, 1], i * 4);
      lc.set([l.r, l.g, l.b, 1], i * 4);
    });
    gl.uniform4fv(P.u('uLightPos'), lp);
    gl.uniform4fv(P.u('uLightCol'), lc);
    gl.uniform1i(P.u('uLightN'), L.length);
    gl.drawArrays(gl.TRIANGLES, 0, 3);
    gl.disable(gl.SCISSOR_TEST);
    if (full) this.post();
  }

  private post() {
    const gl = this.gl;
    const A = this.A!;
    const B1 = this.B1!;
    const B2 = this.B2!;
    const env = this.scene.env;
    gl.bindVertexArray(this.vao);
    // яркое → B1
    gl.bindFramebuffer(gl.FRAMEBUFFER, B1.fb);
    gl.viewport(0, 0, B1.w, B1.h);
    gl.useProgram(this.pBright.p);
    gl.activeTexture(gl.TEXTURE0);
    gl.bindTexture(gl.TEXTURE_2D, A.tex);
    gl.uniform1i(this.pBright.u('uSrc'), 0);
    gl.uniform2f(this.pBright.u('uTexel'), 1 / A.w, 1 / A.h);
    gl.uniform1f(this.pBright.u('uThreshold'), env.bloomThreshold ?? 1.0);
    gl.drawArrays(gl.TRIANGLES, 0, 3);
    // размытие: два прохода туда-обратно
    gl.useProgram(this.pBlur.p);
    gl.uniform1i(this.pBlur.u('uSrc'), 0);
    for (let i = 0; i < 2; i++) {
      gl.bindFramebuffer(gl.FRAMEBUFFER, B2.fb);
      gl.bindTexture(gl.TEXTURE_2D, B1.tex);
      gl.uniform2f(this.pBlur.u('uDir'), (1 + i) / B1.w, 0);
      gl.drawArrays(gl.TRIANGLES, 0, 3);
      gl.bindFramebuffer(gl.FRAMEBUFFER, B1.fb);
      gl.bindTexture(gl.TEXTURE_2D, B2.tex);
      gl.uniform2f(this.pBlur.u('uDir'), 0, (1 + i) / B1.h);
      gl.drawArrays(gl.TRIANGLES, 0, 3);
    }
    // итог на экран
    gl.bindFramebuffer(gl.FRAMEBUFFER, null);
    gl.viewport(0, 0, this.W, this.H);
    const F = this.pFinal;
    gl.useProgram(F.p);
    gl.activeTexture(gl.TEXTURE0);
    gl.bindTexture(gl.TEXTURE_2D, A.tex);
    gl.uniform1i(F.u('uScene'), 0);
    gl.activeTexture(gl.TEXTURE1);
    gl.bindTexture(gl.TEXTURE_2D, B1.tex);
    gl.uniform1i(F.u('uBloom'), 1);
    // солнце на экране — для лучей
    const { pos, rot } = this.camera();
    const sd = sunDir(env.sunAz, env.sunEl);
    const fov = Math.tan(((this.scene.camera.fov ?? 60) * Math.PI) / 360);
    const cx = sd[0] * rot[0] + sd[1] * rot[1] + sd[2] * rot[2];
    const cyy = sd[0] * rot[3] + sd[1] * rot[4] + sd[2] * rot[5];
    const cz = sd[0] * rot[6] + sd[1] * rot[7] + sd[2] * rot[8];
    void pos;
    const asp = A.w / A.h;
    const su = cz > 0 ? [0.5 + (cx / cz / fov / asp) * 0.5, 0.5 + (cyy / cz / fov) * 0.5] : [0.5, 2];
    const vis = cz > 0 ? Math.max(0, 1 - Math.max(Math.abs(su[0] - 0.5), Math.abs(su[1] - 0.5)) * 0.9) : 0;
    gl.uniform2f(F.u('uSunUv'), su[0], su[1]);
    gl.uniform1f(F.u('uSunVis'), vis);
    gl.uniform3f(F.u('uSunCol'), env.sunCol[0], env.sunCol[1], env.sunCol[2]);
    gl.uniform1f(F.u('uRays'), env.rays ?? 0.6);
    gl.uniform1f(F.u('uBloomK'), env.bloom ?? 0.8);
    gl.uniform1f(F.u('uExposure'), env.exposure ?? 1);
    const tint = env.tint ?? [1, 1, 1];
    gl.uniform3f(F.u('uTint'), tint[0], tint[1], tint[2]);
    gl.uniform1f(F.u('uTime'), this.opt.animate ? this.t : 0);
    gl.uniform2f(F.u('uRes'), this.W, this.H);
    gl.uniform1i(F.u('uWeather'), this.opt.animate ? (env.weather ?? 0) : 0);
    const wc = env.weatherCol ?? [1, 1, 1];
    gl.uniform3f(F.u('uWeatherCol'), wc[0], wc[1], wc[2]);
    gl.uniform1f(F.u('uVignette'), env.vignette ?? 0.9);
    gl.uniform1f(F.u('uSat'), env.saturation ?? 1.18);
    gl.uniform1f(F.u('uContrast'), env.contrast ?? 0.35);
    const stt = env.shadowTint ?? [0.82, 0.9, 1.08];
    gl.uniform3f(F.u('uShadowTint'), stt[0], stt[1], stt[2]);
    gl.drawArrays(gl.TRIANGLES, 0, 3);
  }

  dispose() {
    this.stop();
    const gl = this.gl;
    this.canvas.removeEventListener('webglcontextlost', this.onLost);
    for (const t of [this.A, this.B1, this.B2]) this.dropTarget(t);
    this.A = this.B1 = this.B2 = null;
    for (const t of [this.tWorld, this.tBrick, this.tAtlas, this.tMat]) gl.deleteTexture(t);
    for (const p of [this.pScene, this.pBright, this.pBlur, this.pFinal]) gl.deleteProgram(p.p);
    gl.deleteBuffer(this.buf);
    gl.deleteVertexArray(this.vao);
    gl.getExtension('WEBGL_lose_context')?.loseContext();
    this.canvas.width = 0;
    this.canvas.height = 0;
  }
}

export function sunDir(az: number, el: number): [number, number, number] {
  const a = (az * Math.PI) / 180;
  const e = (el * Math.PI) / 180;
  return [Math.sin(a) * Math.cos(e), Math.sin(e), Math.cos(a) * Math.cos(e)];
}

/** Есть ли WebGL2 с float-буферами и настоящая ли видеокарта ('hw') или программная отрисовка ('sw'). */
export function gpuKind(): 'hw' | 'sw' | null {
  try {
    const c = document.createElement('canvas');
    const gl = c.getContext('webgl2');
    if (!gl || !(gl.getExtension('EXT_color_buffer_float') || gl.getExtension('EXT_color_buffer_half_float'))) return null;
    const dbg = gl.getExtension('WEBGL_debug_renderer_info');
    const name = String(dbg ? gl.getParameter(dbg.UNMASKED_RENDERER_WEBGL) : gl.getParameter(gl.RENDERER));
    gl.getExtension('WEBGL_lose_context')?.loseContext();
    return /swiftshader|basic render|llvmpipe|software|warp/i.test(name) ? 'sw' : 'hw';
  } catch {
    return null;
  }
}
