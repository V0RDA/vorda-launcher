// Проигрывание клипов движений мода Nexus (Bedrock-анимации, public/nexus/moves.json) на манекене Мастерской.
// Тот же ключевой кадр, что и в игре: превью танца — его настоящая хореография, а не похожее покачивание.
// Чистые функции — clip.test.ts.
import { guard } from '../collide';

/** [время, x, y, z, режим]: 'l' — линейно, 'c' — catmullrom, иначе имя easing из Blockbench */
export type Key = [number, number, number, number, string];
export interface Clip {
  len: number;
  loop: boolean;
  /** секции из каталога мода: вход проигрывается один раз, дальше по кругу loop */
  sec?: { intro?: [number, number]; loop?: [number, number]; outro?: [number, number] };
  acc?: number[];
  /** клип гибкого рига: манекен гнётся в локтях и коленях, кисти — варежки с позами пальцев */
  flex?: boolean;
  /** false — без стража рук: поза задуманно касается головы рукой (дэб, «L на лбу»); в игре страж для них тоже выключен */
  guard?: boolean;
  b: Partial<Record<Bone, { r?: Key[]; p?: Key[] }>>;
}
export type Bone = 'root' | 'waist' | 'body' | 'head' | 'rightArm' | 'leftArm' | 'rightLeg' | 'leftLeg' | FlexBone;
/** Кости гибкого рига Nexus 1.3+ (FlexRig.java): локти, колени, кисти, стопы, живот; пальцы — x, y, z = сгиб указательного, средней группы, мизинца (90 = кулак), большой — x */
export type FlexBone =
  | 'belly' | 'rightForearm' | 'leftForearm' | 'rightHand' | 'leftHand' | 'rightShin' | 'leftShin' | 'rightFoot' | 'leftFoot'
  | 'rightFingers' | 'rightThumb' | 'leftFingers' | 'leftThumb';
export type Pose = Partial<Record<Bone, { r: [number, number, number]; p: [number, number, number] }>>;

const EASE: Record<string, (t: number) => number> = {
  linear: (t) => t,
  easeInSine: (t) => 1 - Math.cos((t * Math.PI) / 2),
  easeOutSine: (t) => Math.sin((t * Math.PI) / 2),
  easeInOutSine: (t) => -(Math.cos(Math.PI * t) - 1) / 2,
  easeInQuad: (t) => t * t,
  easeOutQuad: (t) => 1 - (1 - t) * (1 - t),
  easeInOutQuad: (t) => (t < 0.5 ? 2 * t * t : 1 - (-2 * t + 2) ** 2 / 2),
  easeInCubic: (t) => t ** 3,
  easeOutCubic: (t) => 1 - (1 - t) ** 3,
  easeInOutCubic: (t) => (t < 0.5 ? 4 * t ** 3 : 1 - (-2 * t + 2) ** 3 / 2),
  easeOutBack: (t) => 1 + 2.70158 * (t - 1) ** 3 + 1.70158 * (t - 1) ** 2,
  easeInBack: (t) => 2.70158 * t ** 3 - 1.70158 * t * t,
  easeOutElastic: (t) => (t === 0 || t === 1 ? t : 2 ** (-10 * t) * Math.sin(((t * 10 - 0.75) * 2 * Math.PI) / 3) + 1),
  easeOutBounce: (t) => {
    const n = 7.5625, d = 2.75;
    if (t < 1 / d) return n * t * t;
    if (t < 2 / d) return n * (t -= 1.5 / d) * t + 0.75;
    if (t < 2.5 / d) return n * (t -= 2.25 / d) * t + 0.9375;
    return n * (t -= 2.625 / d) * t + 0.984375;
  },
};

const cr = (p0: number, p1: number, p2: number, p3: number, t: number) =>
  0.5 * (2 * p1 + (-p0 + p2) * t + (2 * p0 - 5 * p1 + 4 * p2 - p3) * t * t + (-p0 + 3 * p1 - 3 * p2 + p3) * t ** 3);

/** Значение дорожки в момент t (секунды). */
export function sampleTrack(keys: Key[], t: number): [number, number, number] {
  if (!keys.length) return [0, 0, 0];
  if (t <= keys[0][0]) return [keys[0][1], keys[0][2], keys[0][3]];
  const last = keys[keys.length - 1];
  if (t >= last[0]) return [last[1], last[2], last[3]];
  let i = 0;
  while (i < keys.length - 1 && keys[i + 1][0] <= t) i++;
  const a = keys[i], b = keys[i + 1];
  const u = (t - a[0]) / (b[0] - a[0] || 1);
  const out: [number, number, number] = [0, 0, 0];
  const v = (key: Key, k: number) => key[k] as number;
  for (let k = 1; k <= 3; k++) {
    if (a[4] === 'c' || b[4] === 'c') {
      const p0 = v(keys[Math.max(0, i - 1)], k), p3 = v(keys[Math.min(keys.length - 1, i + 2)], k);
      out[k - 1] = cr(p0, v(a, k), v(b, k), p3, u);
    } else {
      const e = EASE[b[4]] ?? EASE.linear;
      out[k - 1] = v(a, k) + (v(b, k) - v(a, k)) * e(u);
    }
  }
  return out;
}

/** Поза всех костей в момент t. */
export function sample(clip: Clip, t: number): Pose {
  const out = sampleRaw(clip, t);
  if (clip.guard === false) return out;
  // страж рук (N10): рука не входит в голову и корпус — та же поправка, что делает ядро мода (core/ArmGuard)
  const flex = !!clip.flex || !!clip.b.rightForearm || !!clip.b.belly;
  const r: Record<string, [number, number, number] | undefined> = {};
  for (const k of GUARD_BONES) r[k] = out[k as Bone]?.r;
  const before = { ...r };
  guard(r, flex);
  for (const k of ['rightArm', 'leftArm', 'rightForearm', 'leftForearm'] as const) if (r[k] !== before[k]) out[k] = { r: r[k]!, p: out[k]?.p ?? [0, 0, 0] };
  return out;
}
const GUARD_BONES = ['head', 'body', 'belly', 'rightArm', 'rightForearm', 'rightHand', 'leftArm', 'leftForearm', 'leftHand'];

/** Поза всех костей без стража — ровно ключи клипа (для проверок и отчётов). */
export function sampleRaw(clip: Clip, t: number): Pose {
  const out: Pose = {};
  for (const [bone, tr] of Object.entries(clip.b) as [Bone, { r?: Key[]; p?: Key[] }][]) {
    out[bone] = { r: tr.r ? sampleTrack(tr.r, t) : [0, 0, 0], p: tr.p ? sampleTrack(tr.p, t) : [0, 0, 0] };
  }
  return out;
}

/**
 * Целые обороты в начале каждой дорожки поворота (360·n по первому ключу). Выгрузка из игры разворачивает углы по
 * времени, поэтому вращения копятся: victory-spin, blade-flurry начинают с y = 360, headspin — с 1080. Вход в клип
 * плавно умножает позу на вес 0 → 1 за 0,28 с, и 360° превращались в полный оборот за четверть секунды
 * («крутится в начале анимации»). Минус целые обороты выглядит так же, а вход идёт кратчайшим путём.
 */
export function turnsOf(clip: Clip): Partial<Record<Bone, [number, number, number]>> {
  const out: Partial<Record<Bone, [number, number, number]>> = {};
  for (const [bone, tr] of Object.entries(clip.b) as [Bone, { r?: Key[] }][]) {
    const k = tr.r?.[0];
    if (!k) continue;
    const t: [number, number, number] = [0, 0, 0];
    for (let a = 0; a < 3; a++) t[a] = 360 * Math.round((k[a + 1] as number) / 360);
    if (t[0] || t[1] || t[2]) out[bone] = t;
  }
  return out;
}
/** Поза без целых оборотов (см. turnsOf): для входа и выхода из клипа с весом. */
export function unturn(pose: Pose, turns: Partial<Record<Bone, [number, number, number]>>): Pose {
  const out: Pose = { ...pose };
  for (const [bone, t] of Object.entries(turns) as [Bone, [number, number, number]][]) {
    const p = pose[bone];
    if (p) out[bone] = { r: [p.r[0] - t[0], p.r[1] - t[1], p.r[2] - t[2]], p: p.p };
  }
  return out;
}

/** Углы позы к ближайшему от нуля (±180°): пока вес входа или выхода меньше 1, поза смешивается со стойкой кратчайшим путём. */
export function wrapPose(pose: Pose): Pose {
  const w = (a: number) => a - 360 * Math.round(a / 360) || 0;
  const out: Pose = {};
  for (const [bone, v] of Object.entries(pose) as [Bone, { r: [number, number, number]; p: [number, number, number] }][]) out[bone] = { r: [w(v.r[0]), w(v.r[1]), w(v.r[2])], p: v.p };
  return out;
}

/**
 * Смешивание позы from → to с весом w (0 — from, 1 — to): углы кратчайшим путём, позиции линейно; кости, которых
 * нет в одной из поз, идут от стойки (нули). Вход в новое движение из текущей позы, а не прыжок в стойку на кадр
 * (27.11: после «Червяка» голова «Джиги» дёргалась на 68° за кадр).
 */
export function mixPose(from: Pose | null, to: Pose, w: number): Pose {
  const out: Pose = {};
  const Z: { r: [number, number, number]; p: [number, number, number] } = { r: [0, 0, 0], p: [0, 0, 0] };
  const bones = new Set([...Object.keys(from ?? {}), ...Object.keys(to)]) as Set<Bone>;
  for (const b of bones) {
    const a = from?.[b] ?? Z, c = to[b] ?? Z;
    const ang = (x: number, y: number) => {
      const d = y - x - 360 * Math.round((y - x) / 360);
      return x + d * w;
    };
    out[b] = { r: [ang(a.r[0], c.r[0]), ang(a.r[1], c.r[1]), ang(a.r[2], c.r[2])], p: [a.p[0] + (c.p[0] - a.p[0]) * w, a.p[1] + (c.p[1] - a.p[1]) * w, a.p[2] + (c.p[2] - a.p[2]) * w] };
  }
  return out;
}

/**
 * Поза к показу при весе входа/выхода w (0…1) — одна логика для обоих ригов манекена. raw — поза клипа без целых
 * оборотов (unturn); from — показанная поза прошлого движения (или null — из стойки). Пока w < 1, углы свёрнуты и
 * смешиваются кратчайшим путём; shown — что запомнить как показанное (для входа следующего движения).
 */
export function blendPose(from: Pose | null, raw: Pose, w: number): { pose: Pose; shown: Pose } {
  if (w >= 1) return { pose: raw, shown: wrapPose(raw) };
  const pose = mixPose(from, wrapPose(raw), Math.max(0, w));
  return { pose, shown: pose };
}

/** Время клипа по прошедшему времени: вход один раз, дальше — цикл loop (или весь клип). */
export function clipTime(clip: Clip, elapsed: number): number {
  const loop = clip.sec?.loop ?? [0, clip.len];
  const span = Math.max(0.01, loop[1] - loop[0]);
  if (!clip.loop) return Math.min(elapsed % (clip.len + 0.8), clip.len); // эмоция: проиграть и короткая пауза
  if (elapsed < loop[0]) return elapsed;
  return loop[0] + ((elapsed - loop[0]) % span);
}

/** Характерная поза для миниатюры: первый акцент цикла, иначе 30 % клипа. */
export function poseTime(clip: Clip): number {
  return clip.acc?.[0] ?? (clip.sec?.loop?.[0] ?? 0) + clip.len * 0.3;
}

const rd = (n: number) => Math.round(n * 100) / 100 || 0;

/**
 * Перевод костей клипа в трансформы суставов манекена (CSS). Значения клипа — углы ModelPart мода (Anim.java):
 * отрицательный X поднимает руку или ногу вперёд, порядок Z·Y·X. У модели лицо смотрит в −z, а в CSS — на зрителя (+z),
 * поэтому z отражается: rotateZ(z) rotateY(−y) rotateX(−x) — как rot() гибкого рига (flex.ts). Без отражения
 * руки и ноги уходили за спину. Позиция корня — в текселях: x как в файле, y вверх (в CSS вниз), z назад
 * в Bedrock = −z модели = +z CSS (Pose.rootOffset).
 */
export function cssOf(p: { r: [number, number, number]; p: [number, number, number] }, px: number): string {
  const [rx, ry, rz] = p.r, [x, y, z] = p.p;
  const tr = x || y || z ? `translate3d(${rd(x * px)}px,${rd(-y * px)}px,${rd(z * px)}px) ` : '';
  return `${tr}rotateZ(${rd(rz)}deg) rotateY(${rd(-ry)}deg) rotateX(${rd(-rx)}deg)`;
}

let cache: Promise<Record<string, Clip>> | null = null;
/** Клипы движений мода (public/nexus/moves.json, ~250 КБ) — грузятся один раз, когда нужны. */
export function loadClips(): Promise<Record<string, Clip>> {
  const one = (url: string) =>
    fetch(url)
      .then((r) => (r.ok ? (r.json() as Promise<Record<string, Clip>>) : {}))
      .catch(() => ({}));
  // workshop-moves.json — движения, снятые из самого мода (tools/workshop-moves.mjs) — важнее основного;
  // flex-moves.json — танцы гибкого рига целиком (tools/flex-moves.mjs) — важнее их сложенных в 6 частей копий
  cache ??= Promise.all([one('/nexus/workshop-moves.json'), one('/nexus/moves.json'), one('/nexus/flex-moves.json')]).then(([extra, main, flex]) => ({ ...main, ...extra, ...flex }));
  return cache;
}
