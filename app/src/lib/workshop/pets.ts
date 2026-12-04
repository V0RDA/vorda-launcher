// Питомцы Nexus в Мастерской: те же файлы Bedrock / Blockbench, что в моде (mod/art/pets → public/nexus/pets/pets.json),
// тот же разбор и те же анимации (core/PetGeo.java). Геометрия — кости и кубы с box UV, анимации — ключи Bedrock
// (catmullrom / linear), моргание — отдельный клип поверх.
//
// Пространства: файл Bedrock (x как в файле, морда к −z) → пространство Blockbench («three»: x = −x файла, поворот
// x и y со знаком минус, порядок Z·Y·X) → CSS (y вниз): F·M·F, F = diag(1, −1, 1).

export type Vec3 = [number, number, number];
type Faces = 'north' | 'south' | 'east' | 'west' | 'up' | 'down';
export interface GeoCube {
  origin: Vec3;
  size: Vec3;
  uv: [number, number] | Partial<Record<Faces, { uv: [number, number]; uv_size: [number, number] }>>;
  inflate?: number;
  pivot?: Vec3;
  rotation?: Vec3;
  mirror?: boolean;
}
export interface GeoBone { name: string; parent?: string; pivot: Vec3; rotation?: Vec3; cubes?: GeoCube[] }
export interface GeoFile {
  'minecraft:geometry': { description: { identifier: string; texture_width: number; texture_height: number }; bones: GeoBone[] }[];
}
type Key = Vec3 | { post?: Vec3; pre?: Vec3; lerp_mode?: string };
export interface AnimFile { animations: Record<string, { loop?: boolean | string; animation_length?: number; bones?: Record<string, Partial<Record<'rotation' | 'position' | 'scale', Record<string, Key> | Vec3 | number>>> }> }
export type PetKind = 'ground' | 'fly' | 'spirit';
export interface PetSpecies { kind: PetKind; scale: number; speed: number; hover: number; anims: string[]; geo: GeoFile; animation: AnimFile }
export interface PetsBundle { version: 1; rev?: string; species: Record<string, PetSpecies>; pets: Record<string, { species: string; texture: string }> }

// ---------------------------------------------------------------- матрицы 4×4 (по столбцам, как CSS matrix3d)
export type M4 = Float64Array;
const I = (): M4 => { const m = new Float64Array(16); m[0] = m[5] = m[10] = m[15] = 1; return m; };
export function mul(a: M4, b: M4, out: M4 = new Float64Array(16)): M4 {
  for (let c = 0; c < 4; c++) for (let r = 0; r < 4; r++) {
    out[c * 4 + r] = a[r] * b[c * 4] + a[4 + r] * b[c * 4 + 1] + a[8 + r] * b[c * 4 + 2] + a[12 + r] * b[c * 4 + 3];
  }
  return out;
}
const DEG = Math.PI / 180;
/** T(p)·Rz·Ry·Rx·S·T(−p): кость с пивотом p (пространство three). */
export function boneLocal(p: Vec3, r: Vec3, t: Vec3, s: Vec3, out: M4 = new Float64Array(16)): M4 {
  const [x, y, z] = r;
  const cx = Math.cos(x), sx = Math.sin(x), cy = Math.cos(y), sy = Math.sin(y), cz = Math.cos(z), sz = Math.sin(z);
  // R = Rz·Ry·Rx
  const r00 = cz * cy, r01 = cz * sy * sx - sz * cx, r02 = cz * sy * cx + sz * sx;
  const r10 = sz * cy, r11 = sz * sy * sx + cz * cx, r12 = sz * sy * cx - cz * sx;
  const r20 = -sy, r21 = cy * sx, r22 = cy * cx;
  out[0] = r00 * s[0]; out[1] = r10 * s[0]; out[2] = r20 * s[0]; out[3] = 0;
  out[4] = r01 * s[1]; out[5] = r11 * s[1]; out[6] = r21 * s[1]; out[7] = 0;
  out[8] = r02 * s[2]; out[9] = r12 * s[2]; out[10] = r22 * s[2]; out[11] = 0;
  out[12] = p[0] + t[0] - (out[0] * p[0] + out[4] * p[1] + out[8] * p[2]);
  out[13] = p[1] + t[1] - (out[1] * p[0] + out[5] * p[1] + out[9] * p[2]);
  out[14] = p[2] + t[2] - (out[2] * p[0] + out[6] * p[1] + out[10] * p[2]);
  out[15] = 1;
  return out;
}
const apply = (m: M4, v: Vec3): Vec3 => [m[0] * v[0] + m[4] * v[1] + m[8] * v[2] + m[12], m[1] * v[0] + m[5] * v[1] + m[9] * v[2] + m[13], m[2] * v[0] + m[6] * v[1] + m[10] * v[2] + m[14]];

// ---------------------------------------------------------------- геометрия
export interface Quad {
  bone: number;
  face: Faces;
  /** Углы грани в пространстве three: верх-лево, верх-право, низ-право, низ-лево (как текстура видна снаружи) */
  pts: [Vec3, Vec3, Vec3, Vec3];
  /** Прямоугольник текстуры (тексели): u0, v0 — угол TL; u1, v1 — угол BR (может быть «перевёрнут») */
  uv: [number, number, number, number];
  /** 0 — непрозрачное (вырез), 1 — стекло, 2 — свечение */
  mat: 0 | 1 | 2;
}
export interface RigBone { name: string; parent: number; pivot: Vec3; rest: Vec3 }
export interface Rig { bones: RigBone[]; quads: Quad[]; tw: number; th: number; index: Record<string, number> }

export function material(name: string): 0 | 1 | 2 { return name.endsWith('_glow') ? 2 : name.endsWith('_glass') ? 1 : 0; }

export function buildRig(geo: GeoFile): Rig {
  const g = geo['minecraft:geometry'][0];
  const index: Record<string, number> = {};
  g.bones.forEach((b, i) => (index[b.name] = i));
  const bones: RigBone[] = g.bones.map((b) => ({
    name: b.name,
    parent: b.parent != null && index[b.parent] != null ? index[b.parent] : -1,
    pivot: [-b.pivot[0], b.pivot[1], b.pivot[2]],
    rest: b.rotation ? [-b.rotation[0] * DEG, -b.rotation[1] * DEG, b.rotation[2] * DEG] : [0, 0, 0],
  }));
  const quads: Quad[] = [];
  g.bones.forEach((b, bi) => {
    for (const c of b.cubes ?? []) quads.push(...cubeQuads(c, bi, material(b.name)));
  });
  return { bones, quads, tw: g.description.texture_width, th: g.description.texture_height, index };
}

function cubeQuads(c: GeoCube, bone: number, mat: 0 | 1 | 2): Quad[] {
  const inf = c.inflate ?? 0;
  const x0 = -(c.origin[0] + c.size[0]) - inf, x1 = -c.origin[0] + inf;
  const y0 = c.origin[1] - inf, y1 = c.origin[1] + c.size[1] + inf;
  const z0 = c.origin[2] - inf, z1 = c.origin[2] + c.size[2] + inf;
  const P: Record<Faces, [Vec3, Vec3, Vec3, Vec3]> = {
    north: [[x1, y1, z0], [x0, y1, z0], [x0, y0, z0], [x1, y0, z0]],
    south: [[x0, y1, z1], [x1, y1, z1], [x1, y0, z1], [x0, y0, z1]],
    east: [[x1, y1, z1], [x1, y1, z0], [x1, y0, z0], [x1, y0, z1]],
    west: [[x0, y1, z0], [x0, y1, z1], [x0, y0, z1], [x0, y0, z0]],
    up: [[x1, y1, z1], [x0, y1, z1], [x0, y1, z0], [x1, y1, z0]],
    down: [[x1, y0, z0], [x0, y0, z0], [x0, y0, z1], [x1, y0, z1]],
  };
  let rot: M4 | null = null;
  if (c.rotation && c.rotation.some((v) => v)) {
    const pv: Vec3 = c.pivot ? [-c.pivot[0], c.pivot[1], c.pivot[2]] : [0, 0, 0];
    rot = boneLocal(pv, [-c.rotation[0] * DEG, -c.rotation[1] * DEG, c.rotation[2] * DEG], [0, 0, 0], [1, 1, 1]);
  }
  const out: Quad[] = [];
  const uvs = faceUvs(c);
  for (const f of ['north', 'south', 'east', 'west', 'up', 'down'] as Faces[]) {
    const uv = uvs[f];
    if (!uv || uv[0] === uv[2] || uv[1] === uv[3]) continue;
    let pts = P[f];
    if (rot) pts = pts.map((p) => apply(rot!, p)) as typeof pts;
    out.push({ bone, face: f, pts, uv, mat });
  }
  return out;
}

/** UV граней: box UV (развёртка Minecraft) или по граням (Blockbench per-face). */
export function faceUvs(c: GeoCube): Partial<Record<Faces, [number, number, number, number]>> {
  if (!Array.isArray(c.uv)) {
    const o: Partial<Record<Faces, [number, number, number, number]>> = {};
    for (const [f, v] of Object.entries(c.uv)) if (v) o[f as Faces] = [v.uv[0], v.uv[1], v.uv[0] + v.uv_size[0], v.uv[1] + v.uv_size[1]];
    return o;
  }
  const [u, v] = c.uv;
  const [w, h, d] = c.size.map((s) => Math.ceil(s - 1e-6));
  const r = (x: number, y: number, fw: number, fh: number): [number, number, number, number] => [x, y, x + fw, y + fh];
  const o: Record<Faces, [number, number, number, number]> = {
    north: r(u + d, v + d, w, h), south: r(u + 2 * d + w, v + d, w, h),
    east: r(u, v + d, d, h), west: r(u + d + w, v + d, d, h),
    up: r(u + d, v, w, d), down: r(u + d + w, v, w, d),
  };
  if (c.mirror) {
    const e = o.east; o.east = o.west; o.west = e;
    for (const f of Object.keys(o) as Faces[]) { const q = o[f]; o[f] = [q[2], q[1], q[0], q[3]]; }
  }
  return o;
}

// ---------------------------------------------------------------- анимации
interface Track { times: number[]; pre: Vec3[]; post: Vec3[]; lerp: string[] }
export interface PetClip { loop: boolean; length: number; bones: Record<string, Partial<Record<'rotation' | 'position' | 'scale', Track>>> }

function vec(k: Key | number, scalar = false): Vec3 {
  if (typeof k === 'number') return [k, k, k];
  if (Array.isArray(k)) return [Number(k[0]) || 0, Number(k[1]) || 0, Number(k[2]) || 0];
  const v = k.post ?? k.pre ?? [0, 0, 0];
  void scalar;
  return vec(v);
}
function track(e: Record<string, Key> | Vec3 | number): Track {
  if (typeof e === 'number' || Array.isArray(e)) { const v = vec(e); return { times: [0], pre: [v], post: [v], lerp: ['linear'] }; }
  const keys = Object.entries(e).map(([t, k]) => [parseFloat(t), k] as const).sort((a, b) => a[0] - b[0]);
  return {
    times: keys.map((k) => k[0]),
    pre: keys.map(([, k]) => (k && !Array.isArray(k) && typeof k === 'object' && k.pre ? vec(k.pre) : vec(k))),
    post: keys.map(([, k]) => vec(k)),
    lerp: keys.map(([, k]) => (k && !Array.isArray(k) && typeof k === 'object' && k.lerp_mode ? k.lerp_mode : 'linear')),
  };
}
export function parseAnims(file: AnimFile): Record<string, PetClip> {
  const out: Record<string, PetClip> = {};
  for (const [full, a] of Object.entries(file.animations)) {
    const name = full.split('.').pop()!;
    const bones: PetClip['bones'] = {};
    let last = 0;
    for (const [b, chs] of Object.entries(a.bones ?? {})) {
      bones[b] = {};
      for (const ch of ['rotation', 'position', 'scale'] as const) {
        const e = chs[ch];
        if (e == null) continue;
        const t = track(e);
        bones[b][ch] = t;
        last = Math.max(last, t.times[t.times.length - 1]);
      }
    }
    out[name] = { loop: a.loop === true || a.loop === 'true' || a.loop === 'loop', length: a.animation_length ?? last, bones };
  }
  return out;
}
const catmull = (p0: number, p1: number, p2: number, p3: number, u: number) => {
  const u2 = u * u, u3 = u2 * u;
  return 0.5 * (2 * p1 + (-p0 + p2) * u + (2 * p0 - 5 * p1 + 4 * p2 - p3) * u2 + (-p0 + 3 * p1 - 3 * p2 + p3) * u3);
};
/** Значение канала в момент t (как Anim.Track.sample в моде: catmullrom с переходом через шов петли). */
export function sampleTrack(tr: Track, t: number, loopLength: number, out: Vec3): Vec3 {
  const n = tr.times.length;
  if (n === 1 || t <= tr.times[0]) { const v = n === 1 ? tr.post[0] : tr.pre[0]; out[0] = v[0]; out[1] = v[1]; out[2] = v[2]; return out; }
  if (t >= tr.times[n - 1]) { const v = tr.post[n - 1]; out[0] = v[0]; out[1] = v[1]; out[2] = v[2]; return out; }
  let i = 0;
  while (i < n - 2 && tr.times[i + 1] <= t) i++;
  const t0 = tr.times[i], t1 = tr.times[i + 1], u = (t - t0) / Math.max(1e-5, t1 - t0);
  const a = tr.post[i], b = tr.pre[i + 1];
  if (tr.lerp[i] === 'step') { out[0] = a[0]; out[1] = a[1]; out[2] = a[2]; return out; }
  if (tr.lerp[i] === 'catmullrom' || tr.lerp[i + 1] === 'catmullrom') {
    const before = i > 0 ? tr.post[i - 1] : loopLength > 0 && n > 2 ? tr.post[n - 2] : a;
    const after = i + 2 < n ? tr.pre[i + 2] : loopLength > 0 && n > 2 ? tr.pre[1] : b;
    for (let c = 0; c < 3; c++) out[c] = catmull(before[c], a[c], b[c], after[c], u);
    return out;
  }
  for (let c = 0; c < 3; c++) out[c] = a[c] + (b[c] - a[c]) * u;
  return out;
}

/** Слой анимации: клип, его время и вес. additive — поверх (моргание), без нормировки весов. */
export interface Layer { clip: PetClip; t: number; w: number }

/**
 * Позы костей: смесь слоёв (веса — плавные переходы между состояниями) → мировые матрицы в пространстве three.
 * out: Float64Array(16 × костей).
 */
// рабочие массивы позы (кадр без аллокаций — WebGL2-манекен зовёт это каждый кадр; cosmetics-hd)
const PR = { v: [0, 0, 0] as Vec3, r: [0, 0, 0] as Vec3, p: [0, 0, 0] as Vec3, s: [1, 1, 1] as Vec3, rot: [0, 0, 0] as Vec3, tr: [0, 0, 0] as Vec3, local: new Float64Array(16) };
export function poseRig(rig: Rig, layers: Layer[], out?: Float64Array): Float64Array {
  // буфер от другого вида (сменили питомца) может быть меньше — тогда новый
  if (!out || out.length < rig.bones.length * 16) out = new Float64Array(rig.bones.length * 16);
  const res = out, { v, r, p, s, rot, tr, local } = PR;
  for (let i = 0; i < rig.bones.length; i++) {
    const b = rig.bones[i];
    r[0] = r[1] = r[2] = 0; p[0] = p[1] = p[2] = 0; s[0] = s[1] = s[2] = 1;
    for (let li = 0; li < layers.length; li++) {
      const L = layers[li];
      const chs = L.clip.bones[b.name];
      if (!chs || L.w <= 0) continue;
      const len = L.clip.length, t = L.clip.loop && len > 0 ? ((L.t % len) + len) % len : Math.min(L.t, len);
      const loopLen = L.clip.loop ? len : -1;
      if (chs.rotation) { sampleTrack(chs.rotation, t, loopLen, v); r[0] += v[0] * L.w; r[1] += v[1] * L.w; r[2] += v[2] * L.w; }
      if (chs.position) { sampleTrack(chs.position, t, loopLen, v); p[0] += v[0] * L.w; p[1] += v[1] * L.w; p[2] += v[2] * L.w; }
      if (chs.scale) { sampleTrack(chs.scale, t, loopLen, v); s[0] += (v[0] - 1) * L.w; s[1] += (v[1] - 1) * L.w; s[2] += (v[2] - 1) * L.w; }
    }
    rot[0] = b.rest[0] - r[0] * DEG; rot[1] = b.rest[1] - r[1] * DEG; rot[2] = b.rest[2] + r[2] * DEG;
    tr[0] = -p[0]; tr[1] = p[1]; tr[2] = p[2];
    boneLocal(b.pivot, rot, tr, s, local);
    const o = i * 16;
    if (b.parent >= 0) {
      const q = b.parent * 16; // мир родителя · local, прямо в res (родитель всегда раньше)
      for (let c = 0; c < 4; c++)
        for (let rr = 0; rr < 4; rr++)
          res[o + c * 4 + rr] = res[q + rr] * local[c * 4] + res[q + 4 + rr] * local[c * 4 + 1] + res[q + 8 + rr] * local[c * 4 + 2] + res[q + 12 + rr] * local[c * 4 + 3];
    } else res.set(local, o);
  }
  return res;
}

// ---------------------------------------------------------------- поведение в превью
export type PetState = 'idle' | 'move' | 'sit' | 'happy';
/** Какой клип играет состояние у вида (у летающих и духов «move» — fly). */
export function clipFor(clips: Record<string, PetClip>, st: PetState): PetClip | null {
  if (st === 'move') return clips.walk ?? clips.fly ?? clips.idle ?? null;
  return clips[st] ?? clips.idle ?? null;
}

/** Плавные веса состояний: каждое догоняет цель за ~0,25 с (как в моде, PetFollow). */
const STATES: PetState[] = ['idle', 'move', 'sit', 'happy'];
export function fade(weights: Record<PetState, number>, target: PetState, dt: number, time = 0.25): void {
  const k = Math.min(1, dt / time);
  for (const s of STATES) if (s in weights) weights[s] += ((s === target ? 1 : 0) - weights[s]) * k;
}

let cache: Promise<PetsBundle | null> | null = null;
/** Все питомцы одним файлом (~1 МБ JSON, сжимается в разы) — один раз за запуск, только когда показан питомец. */
export function loadPets(): Promise<PetsBundle | null> {
  cache ??= fetch('/nexus/pets/pets.json').then((r) => (r.ok ? (r.json() as Promise<PetsBundle>) : null)).catch(() => null);
  return cache;
}
export { I as identity, apply as transform };
