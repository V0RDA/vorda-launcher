// Поза клипа для WebGL2-манекена без аллокаций в кадре (cosmetics-hd). clip.ts (sample со стражем рук, unturn,
// wrapPose, mixPose, blendPose) создаёт новые объекты на каждый вызов, а страж рук (collide.ts guard) ещё и ищет
// поправку перебором. Здесь: клип один раз «снимается» в таблицу по 60 кадров в секунду — каждый кадр таблицы
// считается тем же sample() при первом обращении (первый проход цикла), дальше только линейная интерполяция между
// соседними кадрами в готовые массивы. Вход, выход и смешивание — те же формулы, что в clip.ts, на месте.
import { sample, type Bone, type Clip, type Pose } from '../clip';

/** Все кости клипов (ванильные, гибкие, корень) — у буфера позы есть каждая, отсутствующая = стойка (нули) */
export const BONES: Bone[] = [
  'root', 'waist', 'body', 'head', 'rightArm', 'leftArm', 'rightLeg', 'leftLeg',
  'belly', 'rightForearm', 'leftForearm', 'rightHand', 'leftHand', 'rightShin', 'leftShin', 'rightFoot', 'leftFoot',
  'rightFingers', 'rightThumb', 'leftFingers', 'leftThumb',
];
const N = BONES.length;
const INDEX = Object.fromEntries(BONES.map((b, i) => [b, i])) as Record<Bone, number>;
/** Частота таблицы клипа, кадров в секунду */
export const RATE = 60;

/** Поза в готовых массивах: объект с теми же полями, что Pose (scene.ts читает pose[bone].r / .p) */
export class PoseBuf {
  /** 6 чисел на кость: r (3), p (3) */
  v = new Float64Array(N * 6);
  pose = {} as Required<Record<Bone, { r: Float64Array; p: Float64Array }>>;
  constructor() {
    BONES.forEach((b, i) => (this.pose[b] = { r: this.v.subarray(i * 6, i * 6 + 3), p: this.v.subarray(i * 6 + 3, i * 6 + 6) }));
  }
  /** Как Pose для сцены (типы совместимы по чтению: r[0..2], p[0..2]) */
  get asPose(): Pose {
    return this.pose as unknown as Pose;
  }
  clear() {
    this.v.fill(0);
  }
  copy(from: PoseBuf) {
    this.v.set(from.v);
  }
}

/** Таблица клипа: кадры позы по 60 в секунду, считаются при первом обращении; целые обороты — один раз */
export class ClipTable {
  private rows: Float64Array;
  private done: Uint8Array;
  readonly turns = new Float64Array(N * 3);
  readonly frames: number;
  constructor(public clip: Clip) {
    this.frames = Math.max(2, Math.ceil(clip.len * RATE) + 2);
    this.rows = new Float64Array(this.frames * N * 6);
    this.done = new Uint8Array(this.frames);
    // целые обороты в начале дорожек (clip.ts turnsOf)
    for (const [bone, tr] of Object.entries(clip.b) as [Bone, { r?: [number, number, number, number, string][] }][]) {
      const k = tr.r?.[0], i = INDEX[bone];
      if (!k || i === undefined) continue;
      for (let a = 0; a < 3; a++) this.turns[i * 3 + a] = 360 * Math.round((k[a + 1] as number) / 360);
    }
  }
  private row(f: number): number {
    if (!this.done[f]) {
      const p = sample(this.clip, Math.min(this.clip.len, f / RATE));
      const o = f * N * 6;
      for (let i = 0; i < N; i++) {
        const v = p[BONES[i]];
        if (!v) continue;
        this.rows[o + i * 6] = v.r[0]; this.rows[o + i * 6 + 1] = v.r[1]; this.rows[o + i * 6 + 2] = v.r[2];
        this.rows[o + i * 6 + 3] = v.p[0]; this.rows[o + i * 6 + 4] = v.p[1]; this.rows[o + i * 6 + 5] = v.p[2];
      }
      this.done[f] = 1;
    }
    return f * N * 6;
  }
  /** Поза клипа в момент t без целых оборотов (как unturn(sample(clip, t), turns)) — в out */
  at(t: number, out: PoseBuf): PoseBuf {
    const x = Math.max(0, Math.min(this.clip.len, t)) * RATE;
    const f0 = Math.min(this.frames - 2, Math.floor(x)), u = x - f0;
    const a = this.row(f0), b = this.row(f0 + 1), v = out.v;
    for (let i = 0; i < N; i++)
      for (let k = 0; k < 6; k++) {
        const j = i * 6 + k;
        v[j] = this.rows[a + j] + (this.rows[b + j] - this.rows[a + j]) * u - (k < 3 ? this.turns[i * 3 + k] : 0);
      }
    return out;
  }
}

const wrap = (a: number) => a - 360 * Math.round(a / 360) || 0;
/** dst = wrapPose(src): углы к ближайшему от нуля */
export function wrapInto(src: PoseBuf, dst: PoseBuf): PoseBuf {
  for (let i = 0; i < N; i++) {
    for (let k = 0; k < 3; k++) dst.v[i * 6 + k] = wrap(src.v[i * 6 + k]);
    for (let k = 3; k < 6; k++) dst.v[i * 6 + k] = src.v[i * 6 + k];
  }
  return dst;
}
/** dst = mixPose(from, to, w): углы кратчайшим путём, позиции линейно; from = null — стойка */
export function mixInto(from: PoseBuf | null, to: PoseBuf, w: number, dst: PoseBuf): PoseBuf {
  for (let j = 0; j < N * 6; j++) {
    const a = from ? from.v[j] : 0, c = to.v[j];
    if (j % 6 < 3) {
      const d = c - a - 360 * Math.round((c - a) / 360);
      dst.v[j] = a + d * w;
    } else dst.v[j] = a + (c - a) * w;
  }
  return dst;
}
/**
 * blendPose на месте: raw — поза без оборотов; pose и shown — выходные буферы. Пока w < 1, углы свёрнуты и смешиваются
 * со «from» кратчайшим путём; при w ≥ 1 поза — raw как есть, показанная — свёрнутая.
 */
export function blendInto(from: PoseBuf | null, raw: PoseBuf, w: number, pose: PoseBuf, shown: PoseBuf, tmp: PoseBuf): void {
  if (w >= 1) {
    pose.copy(raw);
    wrapInto(raw, shown);
    return;
  }
  wrapInto(raw, tmp);
  mixInto(from, tmp, Math.max(0, w), pose);
  shown.copy(pose);
}

/* ---------- служебные движения без клипа мода: «Шаг» и «Сидит» (были CSS-хореографией dances.css) ---------- */
// Переведены в клипы того же формата (углы ModelPart, как в моде): CSS rotateX(a) у ноги = r.x = −a (clip.ts cssOf).
const K = (t: number, x: number, y = 0, z = 0): [number, number, number, number, string] => [t, x, y, z, 'easeInOutSine'];
const swing = (a: number) => [K(0, a), K(0.4, -a), K(0.8, a)];
/** mq-walk: ноги и руки ±30° за 0,8 с, руки — в противофазе ногам */
export const WALK: Clip = {
  len: 0.8,
  loop: true,
  guard: false,
  b: { rightLeg: { r: swing(-30) }, leftLeg: { r: swing(30) }, rightArm: { r: swing(30) }, leftArm: { r: swing(-30) } },
};
/** d-sit: тело ниже на 10 px, ноги вперёд (rotateX 86°) и чуть врозь (rotateZ ±5°) */
export const SIT: Clip = {
  len: 1,
  loop: true,
  guard: false,
  b: {
    root: { p: [K(0, 0, -10, 0), K(1, 0, -10, 0)] },
    rightLeg: { r: [K(0, -86, 0, 5), K(1, -86, 0, 5)] },
    leftLeg: { r: [K(0, -86, 0, -5), K(1, -86, 0, -5)] },
  },
};
/** Клип служебного движения (или null — у движения есть свой клип мода) */
export const builtinClip = (id: string | null | undefined): Clip | null => (id === 'walk' ? WALK : id === 'sit' ? SIT : null);
