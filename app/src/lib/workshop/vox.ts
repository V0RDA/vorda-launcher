// Воксельные модели вещей мода Nexus (public/nexus/models.json) — та же геометрия, что в игре.
// Формат (NexusCosmetics.java, tools/art/pose.cjs): модель → части по костям (head, body, arm, leg, pet) →
// дерево узлов (перенос · X · Y · Z · масштаб, единицы — пиксели скина, Y вверх) → куски вокселей
// (base64, 5 байт: x, y, z — int8, индекс палитры, маска видимых граней: +x −x +y −y +z −z).
// Палитра: [r, g, b, a, свечение, материал?]. Чистые функции — vox.test.ts.

export type Vec = [number, number, number];
export interface VNode {
  p: number;
  t: Vec;
  r: Vec;
  s: Vec;
  a?: Record<string, unknown>;
}
export interface VChunk {
  node: number;
  s: number;
  pal: number[][];
  vox: string;
}
export interface VPart {
  bone: 'head' | 'body' | 'arm' | 'leg' | 'pet';
  nodes: VNode[];
  chunks: VChunk[];
}
export interface VModel {
  parts: VPart[];
}

/** base64 → байты (в браузере и в тестах). */
export function bytes(b64: string): Uint8Array {
  const s = atob(b64);
  const out = new Uint8Array(s.length);
  for (let i = 0; i < s.length; i++) out[i] = s.charCodeAt(i);
  return out;
}
const i8 = (b: number) => (b > 127 ? b - 256 : b);

/* ---------- движение узлов (копия pose.cjs / CosmeticMotion) ---------- */
const smoother = (t: number) => {
  t = Math.max(0, Math.min(1, t));
  return t * t * t * (t * (t * 6 - 15) + 10);
};
const hingeCurve = (c: number) => {
  c -= Math.floor(c);
  if (c < 0.25) return smoother(c / 0.25);
  if (c < 0.55) return 1;
  if (c < 0.8) return 1 - smoother((c - 0.55) / 0.25);
  return 0;
};
const orbitAngle = (turn: number, stops: number) => {
  if (!(stops > 0)) return turn;
  const step = (Math.PI * 2) / stops, u = turn / step, k = Math.floor(u);
  return step * (k + smoother((u - k) / 0.6));
};
const AX: Record<string, number> = { x: 0, y: 1, z: 2 };
const REST = [0, 0, 0, 0, 0, 0];
/** Секунд между полными взмахами; между ними крылья только «дышат» (cosmetics-hd, как CosmeticMotion.WING_PERIOD). */
export const WING_PERIOD = 5.5;
/** Положение крыла −1..1: медленное малое дыхание и раз в WING_PERIOD — один полный взмах с плавным входом и выходом. */
export function wingBeat(t: number, speed: number): number {
  const beat = Math.max(0.9, Math.min(2.4, (Math.PI * 2) / Math.max(0.1, Math.abs(speed))));
  const c = t - Math.floor(t / WING_PERIOD) * WING_PERIOD;
  const e = c < beat ? Math.sin((Math.PI * c) / beat) : 0;
  const env = e * e;
  return Math.sin(t * speed * 0.35) * 0.3 * (1 - env) + Math.sin(t * speed) * env;
}
/** Трансформ узла во время t: [tx, ty, tz, rx, ry, rz, масштаб]. t = 0 — поза покоя. */
export function at(n: VNode, t: number, o: number[] = [0, 0, 0, 0, 0, 0, 1]): number[] {
  // o — готовый массив (WebGL2-манекен зовёт это каждый кадр без аллокаций)
  o[0] = n.t[0]; o[1] = n.t[1]; o[2] = n.t[2]; o[3] = n.r[0]; o[4] = n.r[1]; o[5] = n.r[2]; o[6] = 1;
  const a = n.a as Record<string, number[] & unknown> | undefined;
  if (!a) return o;
  const rest = REST;
  rest[0] = n.t[0]; rest[1] = n.t[1]; rest[2] = n.t[2]; rest[3] = n.r[0]; rest[4] = n.r[1]; rest[5] = n.r[2];
  const num = (v: unknown) => (typeof v === 'number' ? v : 0);
  o[3] += num(a.spinX) * t;
  o[4] += num(a.spinY) * t;
  o[5] += num(a.spinZ) * t;
  if (Array.isArray(a.swing)) {
    const [ax, amp, sp, base = 0, ph = 0] = a.swing as unknown as [string, number, number, number?, number?];
    o[3 + (AX[ax] ?? 2)] += base + Math.sin(t * sp + ph) * amp;
  }
  if (Array.isArray(a.wing)) {
    const w = a.wing as number[];
    const f = wingBeat(t, w[3]);
    o[4] = rest[4] + w[0] * (w[1] + f * w[2]);
    o[5] = rest[5] + w[0] * 0.08 * f;
  }
  if (Array.isArray(a.bob)) o[1] += Math.sin(t * a.bob[1] + (a.bob[2] || 0)) * a.bob[0];
  if (Array.isArray(a.pulse)) o[6] = 1 + Math.sin(t * a.pulse[1]) * a.pulse[0];
  if (Array.isArray(a.hinge)) {
    const [ax, open, per = 4, ph = 0] = a.hinge as unknown as [string, number, number?, number?];
    o[3 + (AX[ax] ?? 2)] += open * hingeCurve(t / per + ph);
  }
  if (Array.isArray(a.slide)) {
    const [ax, d, per = 4, ph = 0] = a.slide as unknown as [string, number, number?, number?];
    o[AX[ax] ?? 2] += d * hingeCurve(t / per + ph);
  }
  if (Array.isArray(a.orbit)) {
    const [r, sp = 1, ph = 0, tilt = 0, face = 0, stops = 0] = a.orbit as number[];
    const ang = orbitAngle(t * sp, stops) + ph;
    o[0] += r * Math.cos(ang);
    o[1] += r * Math.sin(ang) * Math.sin(tilt);
    o[2] += r * Math.sin(ang) * Math.cos(tilt);
    if (face) o[4] -= ang;
  }
  return o;
}

/* ---------- матрицы 4×4 (по столбцам, как CSS matrix3d) ---------- */
export type Mat = number[];
const I = (): Mat => [1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1];
export function mul(a: Mat, b: Mat): Mat {
  const o = new Array(16).fill(0);
  for (let c = 0; c < 4; c++) for (let r = 0; r < 4; r++) for (let k = 0; k < 4; k++) o[c * 4 + r] += a[k * 4 + r] * b[c * 4 + k];
  return o;
}
const rotX = (a: number): Mat => { const c = Math.cos(a), s = Math.sin(a); return [1, 0, 0, 0, 0, c, s, 0, 0, -s, c, 0, 0, 0, 0, 1]; };
const rotY = (a: number): Mat => { const c = Math.cos(a), s = Math.sin(a); return [c, 0, -s, 0, 0, 1, 0, 0, s, 0, c, 0, 0, 0, 0, 1]; };
const rotZ = (a: number): Mat => { const c = Math.cos(a), s = Math.sin(a); return [c, s, 0, 0, -s, c, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1]; };
/** Матрица узла: перенос · X · Y · Z · масштаб (как local() в pose.cjs). */
function nodeMat(n: VNode, o: number[]): Mat {
  const S: Mat = [n.s[0] * o[6], 0, 0, 0, 0, n.s[1] * o[6], 0, 0, 0, 0, n.s[2] * o[6], 0, 0, 0, 0, 1];
  const T = I();
  T[12] = o[0]; T[13] = o[1]; T[14] = o[2];
  return mul(T, mul(rotX(o[3]), mul(rotY(o[4]), mul(rotZ(o[5]), S))));
}
/** Мировая матрица узла i части во время t (единицы — пиксели скина, Y вверх). */
export function worldOf(part: VPart, i: number, t = 0): Mat {
  let m = I();
  const chain: number[] = [];
  for (let k = i; k >= 0; k = part.nodes[k].p) chain.unshift(k);
  for (const k of chain) m = mul(m, nodeMat(part.nodes[k], at(part.nodes[k], t)));
  return m;
}
export const apply = (m: Mat, p: Vec): Vec => [m[0] * p[0] + m[4] * p[1] + m[8] * p[2] + m[12], m[1] * p[0] + m[5] * p[1] + m[9] * p[2] + m[13], m[2] * p[0] + m[6] * p[1] + m[10] * p[2] + m[14]];

/* ---------- склейка граней (greedy meshing) ---------- */
/** Прямоугольник грани в сетке куска: f — грань (0 +x … 5 −z), plane — координата плоскости, u/v — по двум другим осям. */
export interface Quad {
  f: number;
  plane: number;
  u: number;
  v: number;
  w: number;
  h: number;
  c: number; // индекс палитры
}
// для грани: ось нормали и две оси плоскости (u — ширина, v — высота)
const FACE_AXES: [number, number, number][] = [[0, 2, 1], [0, 2, 1], [1, 0, 2], [1, 0, 2], [2, 0, 1], [2, 0, 1]];

/* ---------- упрощение для примерки (22.11: «несколько анимированных вещей — жёстко лагает») ---------- */
/** Сколько вокселей в модели (по всем кускам; рукава и штанины считаются дважды — их рисуют на обеих конечностях). */
export function voxCount(m: VModel): number {
  let n = 0;
  for (const p of m.parts) {
    const per = p.chunks.reduce((s, ch) => s + Math.floor((ch.vox.length * 3) / 4 / 5), 0);
    n += p.bone === 'arm' || p.bone === 'leg' ? per * 2 : per;
  }
  return n;
}
/**
 * Уровень детализации манекена по сумме вокселей надетого: каждая грань — отдельный 3D-слой браузера, и тысячи
 * слоёв при танце пересчитываются каждый кадр. 1 — как в игре; 2 и 3 — воксели крупнее в 2–3 раза (граней в 4–9 раз
 * меньше). На размере манекена (несколько экранных пикселей на воксель) разница почти не видна.
 */
export function lodFor(total: number): 1 | 2 | 3 {
  return total > 16000 ? 3 : total > 6000 ? 2 : 1;
}
/**
 * Тот же кусок, укрупнённый в f раз: ячейка f×f×f берёт самый частый цвет, видимые грани пересчитываются по соседям.
 * Формат записи прежний (5 байт), поэтому дальше — тот же meshChunk.
 */
export function coarsen(b: Uint8Array, f: number): Uint8Array {
  if (f <= 1) return b;
  const cells = new Map<string, { p: number[]; votes: Map<number, number> }>();
  for (let i = 0; i + 4 < b.length; i += 5) {
    const p = [i8(b[i]), i8(b[i + 1]), i8(b[i + 2])].map((v) => Math.floor(v / f));
    const key = p.join(',');
    let cell = cells.get(key);
    if (!cell) cells.set(key, (cell = { p, votes: new Map() }));
    cell.votes.set(b[i + 3], (cell.votes.get(b[i + 3]) ?? 0) + 1);
  }
  const out = new Uint8Array(cells.size * 5);
  const DIR = [[1, 0, 0], [-1, 0, 0], [0, 1, 0], [0, -1, 0], [0, 0, 1], [0, 0, -1]];
  let o = 0;
  for (const { p, votes } of cells.values()) {
    let c = 0, best = -1;
    for (const [col, n] of votes) if (n > best) (best = n), (c = col);
    let mask = 0;
    DIR.forEach((d, k) => {
      if (!cells.has(`${p[0] + d[0]},${p[1] + d[1]},${p[2] + d[2]}`)) mask |= 1 << k;
    });
    out.set([p[0] & 255, p[1] & 255, p[2] & 255, c, mask], o);
    o += 5;
  }
  return out;
}
const lodCache = new Map<string, Quad[]>();
/** meshChunk с уровнем детализации; результат кэшируется (смена вещей и поворот не пересчитывают). */
export function meshChunkLod(vox: string, f: number): Quad[] {
  if (f <= 1) return meshChunk(vox);
  const key = f + '|' + vox;
  let q = lodCache.get(key);
  if (!q) {
    q = meshBytes(coarsen(bytes(vox), f));
    if (lodCache.size > 400) lodCache.clear();
    lodCache.set(key, q);
  }
  return q;
}

const meshCache = new Map<string, Quad[]>();
/** Видимые грани куска, склеенные в крупные прямоугольники одного цвета. Кэш: смена вещей и перекраска не склеивают заново. */
export function meshChunk(vox: string): Quad[] {
  let q = meshCache.get(vox);
  if (!q) {
    q = meshBytes(bytes(vox));
    if (meshCache.size > 600) meshCache.clear();
    meshCache.set(vox, q);
  }
  return q;
}
function meshBytes(b: Uint8Array): Quad[] {
  const groups = new Map<string, Set<string>>();
  for (let i = 0; i + 4 < b.length + 0; i += 5) {
    const p = [i8(b[i]), i8(b[i + 1]), i8(b[i + 2])], c = b[i + 3], mask = b[i + 4] & 63;
    for (let f = 0; f < 6; f++) {
      if (!(mask & (1 << f))) continue;
      const [n, u, v] = FACE_AXES[f];
      const plane = p[n] + (f % 2 === 0 ? 1 : 0);
      const key = `${f}|${plane}|${c}`;
      let g = groups.get(key);
      if (!g) groups.set(key, (g = new Set()));
      g.add(`${p[u]},${p[v]}`);
    }
  }
  const out: Quad[] = [];
  for (const [key, cells] of groups) {
    const [f, plane, c] = key.split('|').map(Number);
    const list = [...cells].map((s) => s.split(',').map(Number) as [number, number]).sort((a, b) => a[1] - b[1] || a[0] - b[0]);
    const used = new Set<string>();
    for (const [u0, v0] of list) {
      if (used.has(`${u0},${v0}`)) continue;
      let w = 1;
      while (cells.has(`${u0 + w},${v0}`) && !used.has(`${u0 + w},${v0}`)) w++;
      let h = 1;
      outer: for (;;) {
        for (let k = 0; k < w; k++) if (!cells.has(`${u0 + k},${v0 + h}`) || used.has(`${u0 + k},${v0 + h}`)) break outer;
        h++;
      }
      for (let dv = 0; dv < h; dv++) for (let du = 0; du < w; du++) used.add(`${u0 + du},${v0 + dv}`);
      out.push({ f, plane, u: u0, v: v0, w, h, c });
    }
  }
  return out;
}

/** CSS matrix3d прямоугольника в координатах куска (масштаб k — пикселей экрана на единицу сетки). */
export function quadCss(q: Quad, k: number): string {
  const [n, u, v] = FACE_AXES[q.f];
  const col = (axis: number): Vec => [axis === 0 ? 1 : 0, axis === 1 ? 1 : 0, axis === 2 ? 1 : 0];
  const o: Vec = [0, 0, 0];
  o[n] = q.plane * k;
  o[u] = q.u * k;
  o[v] = q.v * k;
  const [a, b2, c] = [col(u), col(v), col(n)];
  return `matrix3d(${a[0]},${a[1]},${a[2]},0,${b2[0]},${b2[1]},${b2[2]},0,${c[0]},${c[1]},${c[2]},0,${o[0]},${o[1]},${o[2]},1)`;
}

/** Свет граней в кадре модели (Y вверх): +x/−x 0.86, верх 1.08, низ 0.62, +z 1, −z 0.74; светящиеся — 1.08. */
const LIGHT_UP = [0.86, 0.86, 1.08, 0.62, 1, 0.74];
/** Цвет грани числами RGBA (для атласа плоскостей, planes.ts). */
export function faceRGBA(pal: number[], f: number): [number, number, number, number] {
  const [r, g, b, a = 255, glow = 0] = pal;
  const k = glow ? 1.08 : LIGHT_UP[f];
  return [Math.min(255, Math.round(r * k)), Math.min(255, Math.round(g * k)), Math.min(255, Math.round(b * k)), a];
}
/** Цвет грани: свет сверху и спереди, светящиеся — без тени. */
export function faceColor(pal: number[], f: number): string {
  const [r, g, b, a = 255, glow = 0] = pal;
  const k = glow ? 1.08 : [0.86, 0.86, 1.08, 0.62, 1, 0.74][f];
  const ch = (x: number) => Math.min(255, Math.round(x * k));
  return a < 255 ? `rgba(${ch(r)},${ch(g)},${ch(b)},${(a / 255).toFixed(2)})` : `rgb(${ch(r)},${ch(g)},${ch(b)})`;
}

/* ---------- миниатюра в canvas: та же модель, ракурс как в игре (preview.yaw) ---------- */
const thumbs = new Map<string, string>();
export function thumbOf(key: string, model: VModel, size: number, yawDeg = 35, pitchDeg = -22): string {
  const ck = `${key}|${size}|${yawDeg}`;
  const hit = thumbs.get(ck);
  if (hit) return hit;
  const ry = (yawDeg * Math.PI) / 180, rx = (pitchDeg * Math.PI) / 180;
  const view = mul(rotX(rx), rotY(ry));
  const polys: { pts: [number, number][]; z: number; col: string }[] = [];
  let x0 = Infinity, x1 = -Infinity, y0 = Infinity, y1 = -Infinity;
  for (const part of model.parts) {
    if (part.bone === 'leg' || (part.bone === 'arm' && model.parts.some((p) => p.bone === 'body'))) continue;
    for (const ch of part.chunks) {
      const m = mul(view, worldOf(part, ch.node, 0));
      for (const q of meshChunk(ch.vox)) {
        const [n, u, v] = FACE_AXES[q.f];
        const corner = (du: number, dv: number): Vec => { const p: Vec = [0, 0, 0]; p[n] = q.plane * ch.s; p[u] = (q.u + du) * ch.s; p[v] = (q.v + dv) * ch.s; return apply(m, p); };
        const c4 = [corner(0, 0), corner(q.w, 0), corner(q.w, q.h), corner(0, q.h)];
        const z = (c4[0][2] + c4[1][2] + c4[2][2] + c4[3][2]) / 4;
        const pts = c4.map((p) => [p[0], -p[1]] as [number, number]);
        for (const [x, y] of pts) { x0 = Math.min(x0, x); x1 = Math.max(x1, x); y0 = Math.min(y0, y); y1 = Math.max(y1, y); }
        polys.push({ pts, z, col: faceColor(ch.pal[q.c] ?? [200, 200, 200, 255], q.f) });
      }
    }
  }
  const cv = document.createElement('canvas');
  cv.width = cv.height = size * 2;
  const x = cv.getContext('2d', { willReadFrequently: true })!;
  const span = Math.max(x1 - x0, y1 - y0) || 1, k = (size * 2 * 0.86) / span;
  const ox = size - ((x0 + x1) / 2) * k, oy = size - ((y0 + y1) / 2) * k;
  polys.sort((a, b) => a.z - b.z);
  for (const p of polys) {
    x.beginPath();
    p.pts.forEach(([px, py], i) => (i ? x.lineTo(ox + px * k, oy + py * k) : x.moveTo(ox + px * k, oy + py * k)));
    x.closePath();
    x.fillStyle = p.col;
    x.fill();
    x.strokeStyle = p.col;
    x.lineWidth = 0.6;
    x.stroke();
  }
  const url = cv.toDataURL('image/png');
  thumbs.set(ck, url);
  return url;
}

let cache: Promise<Record<string, VModel>> | null = null;
/** Модели мода (public/nexus/models.json, ~6 МБ) — грузятся один раз, когда открыта Мастерская или профиль. */
export function loadModels(): Promise<Record<string, VModel>> {
  cache ??= fetch('/nexus/models.json')
    .then((r) => (r.ok ? (r.json() as Promise<Record<string, VModel>>) : {}))
    .catch(() => ({}));
  return cache;
}
