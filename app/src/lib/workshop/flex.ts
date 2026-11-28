// Гибкий манекен Мастерской — тот же риг, что у мода Nexus 1.3+ (mod/.../core/FlexRig.java): 15 костей, скин
// режется по строкам 6 + 4 + 2 (конечности) и 6 + 6 (корпус), кисть — цельный блок без пальцев (решение владельца 27.11).
// Здесь только числа и CSS-строки (тест — flex.test.ts); разметка — FlexBody.svelte, часы клипа — Mannequin.svelte.
//
// Оси: модель мода — пиксели, y вниз, лицо смотрит в −z, правая рука в −x. В CSS лицо смотрит на зрителя (+z),
// поэтому z модели отражается: позиция (x, y, −z), поворот ModelPart Rz·Ry·Rx → rotateZ(z) rotateY(−y) rotateX(−x).

import type { Key, Pose } from './clip';

export type FB =
  | 'belly' | 'chest' | 'head'
  | 'rightArm' | 'rightForearm' | 'rightHand' | 'leftArm' | 'leftForearm' | 'leftHand'
  | 'rightLeg' | 'rightShin' | 'rightFoot' | 'leftLeg' | 'leftShin' | 'leftFoot';

/** Точка поворота кости в системе родителя (FlexRig.PIVOT); родитель belly и бёдер — корень (шея модели в 0, таз в y 12). */
export const PIVOT: Record<FB, [number, number, number]> = {
  belly: [0, 12, 0], chest: [0, -6, 0], head: [0, -6, 0],
  rightArm: [-5, -4, 0], rightForearm: [-1, 4, 0], rightHand: [0, 4, 0],
  leftArm: [5, -4, 0], leftForearm: [1, 4, 0], leftHand: [0, 4, 0],
  rightLeg: [-1.9, 12, 0], rightShin: [0, 6, 0], rightFoot: [0, 4, 0],
  leftLeg: [1.9, 12, 0], leftShin: [0, 6, 0], leftFoot: [0, 4, 0],
};

/** Развёртка ванильной части, из которой кость берёт строки: u, v, ширина, глубина (64×64) и слой поверх. */
const SRC = {
  body: { u: 16, v: 16, ou: 16, ov: 32, d: 4 },
  head: { u: 0, v: 0, ou: 32, ov: 0, d: 8 },
  armR: { u: 40, v: 16, ou: 40, ov: 32, d: 4 },
  armL: { u: 32, v: 48, ou: 48, ov: 48, d: 4 },
  legR: { u: 0, v: 16, ou: 0, ov: 32, d: 4 },
  legL: { u: 16, v: 48, ou: 0, ov: 48, d: 4 },
};
type Src = keyof typeof SRC;

/** Один рисуемый блок: коробка в системе кости, строки скина боковых граней, срезы (заливка ближайшей строкой). */
export interface Piece {
  /** from x, y, z → to x, y, z (пиксели модели) */
  box: [number, number, number, number, number, number];
  src: Src;
  /** ширина ванильной части по x (у тонких рук 3) */
  w: number;
  r0: number;
  r1: number;
  cutTop: boolean;
  cutBottom: boolean;
  /** слой поверх (куртка, рукава, штаны) — у кистей его нет: варежка из чистых блоков */
  over: boolean;
  /** имя для data-fb: у пальцев своё, их поворачивает поза кисти */
  fb?: string;
}

const SIDE_SRC: Record<FB, Src> = {
  belly: 'body', chest: 'body', head: 'head',
  rightArm: 'armR', rightForearm: 'armR', rightHand: 'armR', leftArm: 'armL', leftForearm: 'armL', leftHand: 'armL',
  rightLeg: 'legR', rightShin: 'legR', rightFoot: 'legR', leftLeg: 'legL', leftShin: 'legL', leftFoot: 'legL',
};

/** Коробка кости (FlexRig.box): у тонких рук плечо уже снаружи, предплечье и кисть — 3 px по центру. */
function box(b: FB, slim: boolean): [number, number, number, number, number, number] {
  const B: Record<FB, [number, number, number, number, number, number]> = {
    belly: [-4, -6, -2, 4, 0, 2], chest: [-4, -6, -2, 4, 0, 2], head: [-4, -8, -4, 4, 0, 4],
    rightArm: [slim ? -2 : -3, -2, -2, 1, 4, 2], rightForearm: [-2, 0, -2, 2, 4, 2], rightHand: [-2, 0, -2, 2, 2, 2],
    leftArm: [-1, -2, -2, slim ? 2 : 3, 4, 2], leftForearm: [-2, 0, -2, 2, 4, 2], leftHand: [-2, 0, -2, 2, 2, 2],
    rightLeg: [-2, 0, -2, 2, 6, 2], rightShin: [-2, 0, -2, 2, 4, 2], rightFoot: [-2, 0, -2, 2, 2, 2],
    leftLeg: [-2, 0, -2, 2, 6, 2], leftShin: [-2, 0, -2, 2, 4, 2], leftFoot: [-2, 0, -2, 2, 2, 2],
  };
  const out = [...B[b]] as [number, number, number, number, number, number];
  if (slim && /Forearm|Hand/.test(b) && b.startsWith('r')) (out[0] = -1.5), (out[3] = 1.5);
  if (slim && /Forearm|Hand/.test(b) && b.startsWith('l')) (out[0] = -1.5), (out[3] = 1.5);
  return out;
}

/** Строки скина кости [от, до) и срезы сверху/снизу (FlexRig.uv). */
const ROWS: Record<FB, [number, number, boolean, boolean]> = {
  belly: [6, 12, true, false], chest: [0, 6, false, true], head: [0, 8, false, false],
  rightArm: [0, 6, false, true], rightForearm: [6, 10, true, true], rightHand: [10, 12, true, false],
  leftArm: [0, 6, false, true], leftForearm: [6, 10, true, true], leftHand: [10, 12, true, false],
  rightLeg: [0, 6, false, true], rightShin: [6, 10, true, true], rightFoot: [10, 12, true, false],
  leftLeg: [0, 6, false, true], leftShin: [6, 10, true, true], leftFoot: [10, 12, true, false],
};

/** Сжатие кисти без дорожек пальцев — расслабленная, как RELAX мода. */
const HAND_GRIP = 0.3;

/** Что рисуется у кости (FlexRig.pieces): предплечье и голень заходят в родителя на 0,6 px, стопа — на 0,5. */
export function pieces(b: FB, slim: boolean): Piece[] {
  const bx = box(b, slim);
  const [r0, r1, ct, cb] = ROWS[b];
  const src = SIDE_SRC[b];
  const w = (b.endsWith('Arm') || b.endsWith('Forearm') || b.endsWith('Hand')) && slim ? 3 : src === 'body' || src === 'head' ? 8 : 4;
  if (/Forearm|Shin/.test(b)) return [{ box: [bx[0], -0.6, bx[2], bx[3], bx[4], bx[5]], src, w, r0: r0 - 0.6, r1, cutTop: true, cutBottom: true, over: true }];
  if (/Foot/.test(b)) return [{ box: [bx[0], -0.5, bx[2], bx[3], bx[4], bx[5] - 0.5], src, w, r0: r0 - 0.5, r1, cutTop: true, cutBottom: false, over: true }];
  // кисть — цельный блок, как FlexRig.hand в моде (27.11: «убрать пальцы»): по центру руки, полуширина
  // t = 1,5 (узкая 1,3) + 0,2·сжатие, длина 3,2 − сжатие, полуглубина 2,3 − 0,2·сжатие; дорожек пальцев нет — сжатие 0,3
  // (расслабленная, RELAX в игре). Заходит в предплечье на 0,5 — на запястье без щели. Строки скина 9,5–12.
  if (/Hand/.test(b)) {
    const g = HAND_GRIP, c = 0, t = (slim ? 1.3 : 1.5) + 0.2 * g, len = 3.2 - g, half = 2.3 - 0.2 * g;
    return [{ box: [c - t, -0.5, -half, c + t, len, half], src, w, r0: 9.5, r1: 12, cutTop: true, cutBottom: false, over: false }];
  }
  return [{ box: bx, src, w, r0, r1, cutTop: ct, cutBottom: cb, over: true }];
}

/** Поворот модели (градусы, порядок ModelPart) → CSS с отражением z. */
export function rot(x: number, y: number, z: number): string {
  return `rotateZ(${r(z)}deg) rotateY(${r(-y)}deg) rotateX(${r(-x)}deg)`;
}
const r = (n: number) => Math.round(n * 100) / 100 || 0;
const tr = (x: number, y: number, z: number, px: number) => `translate3d(${r(x * px)}px,${r(y * px)}px,${r(-z * px)}px)`;

const BONE_OF: Record<FB, string> = {
  belly: 'belly', chest: 'body', head: 'head',
  rightArm: 'rightArm', rightForearm: 'rightForearm', rightHand: 'rightHand', leftArm: 'leftArm', leftForearm: 'leftForearm', leftHand: 'leftHand',
  rightLeg: 'rightLeg', rightShin: 'rightShin', rightFoot: 'rightFoot', leftLeg: 'leftLeg', leftShin: 'leftShin', leftFoot: 'leftFoot',
};
export const BONES = Object.keys(PIVOT) as FB[];

/**
 * Все трансформы позы: кости (точка поворота + поворот клипа, с весом w для входа и выхода) и корень. Пальцев нет.
 * Корень, как в моде (Pose.rootOffset): поворот вокруг таза (y 12), подъём lift и сдвиг по x/z из позиции root.
 */
export function poseCss(pose: Pose, px: number, _slim: boolean, w = 1): Record<string, string> {
  const out: Record<string, string> = {};
  for (const b of BONES) {
    const p = PIVOT[b], a = pose[BONE_OF[b] as keyof Pose]?.r ?? [0, 0, 0];
    out[b] = tr(p[0], p[1], p[2], px) + ' ' + rot(a[0] * w, a[1] * w, a[2] * w);
  }
  const ro = pose.root?.r ?? [0, 0, 0], rp = pose.root?.p ?? [0, 0, 0];
  out.root = `${tr(rp[0] * w, -rp[1] * w, -rp[2] * w, px)} translate3d(0,${12 * px}px,0) ${rot(ro[0] * w, ro[1] * w, ro[2] * w)} translate3d(0,${-12 * px}px,0)`;
  return out;
}

// ---- грани блока: развёртка скина с нужными строками, растянутая на размер грани
export interface FaceView {
  name: 'front' | 'back' | 'right' | 'left' | 'top' | 'bottom';
  style: string;
}

/** Стиль блока (позиция в системе кости) и его граней. grow — раздувание слоя поверх (0,25 px, как в игре). */
/**
 * Грани кубов чуть внахлёст (по 0,4 px на край экрана): стыки граней одного куба и соседних частей (голова — шея,
 * руки — тело, ноги — обувь) сглаживаются браузером по краю, и сквозь них просвечивал тёмный фон — «чёрные полоски»
 * (26.11). Масштаб от центра грани, текстура растягивается на доли пикселя — незаметно.
 */
export function seam(w: number, h: number, e = 0.8): string {
  return w > 0 && h > 0 ? ` scale(${+((w + e) / w).toFixed(4)},${+((h + e) / h).toFixed(4)})` : '';
}
export function pieceView(pc: Piece, px: number, over = false): { style: string; faces: FaceView[] } {
  const g = over ? 0.25 : 0;
  const [x0, y0, z0, x1, y1, z1] = pc.box;
  const W = (x1 - x0 + 2 * g) * px, H = (y1 - y0 + 2 * g) * px, D = (z1 - z0 + 2 * g) * px;
  const s = SRC[pc.src];
  const u = over ? s.ou : s.u, v = over ? s.ov : s.v, w = pc.w, d = s.d;
  const rows = pc.r1 - pc.r0;
  // источник каждой грани: [u, v, ширина, высота] в текселях
  const side = (du: number, sw: number): [number, number, number, number] => [u + du, v + d + pc.r0, sw, rows];
  const frontRow = (row: number): [number, number, number, number] => [u + d, v + d + Math.max(0, Math.min(11, row)), w, 1];
  const srcOf: Record<FaceView['name'], [number, number, number, number]> = {
    front: side(d, w),
    back: side(d + w + d, w),
    right: side(0, d),
    left: side(d + w, d),
    top: pc.cutTop ? frontRow(Math.floor(pc.r0)) : [u + d, v, w, d],
    bottom: pc.cutBottom ? frontRow(Math.ceil(pc.r1) - 1) : [u + d + w, v, w, d],
  };
  const size: Record<FaceView['name'], [number, number]> = { front: [W, H], back: [W, H], right: [D, H], left: [D, H], top: [W, D], bottom: [W, D] };
  const place: Record<FaceView['name'], string> = {
    front: `translateZ(${r(D / 2)}px)`,
    back: `rotateY(180deg) translateZ(${r(D / 2)}px)`,
    right: `rotateY(-90deg) translateZ(${r(W / 2)}px)`,
    left: `rotateY(90deg) translateZ(${r(W / 2)}px)`,
    top: `rotateX(90deg) translateZ(${r(H / 2)}px)`,
    bottom: `rotateX(-90deg) translateZ(${r(H / 2)}px)`,
  };
  const faces = (Object.keys(srcOf) as FaceView['name'][]).map((name) => {
    const [fw, fh] = size[name];
    const [sx, sy, sw, sh] = srcOf[name];
    const kx = fw / sw, ky = fh / sh;
    return {
      name,
      style: `width:${r(fw)}px;height:${r(fh)}px;left:${r((W - fw) / 2)}px;top:${r((H - fh) / 2)}px;transform:${place[name]}${seam(fw, fh)};background-size:${r(64 * kx)}px ${r(64 * ky)}px;background-position:${r(-sx * kx)}px ${r(-sy * ky)}px`,
    };
  });
  const cz = -(z0 + z1) / 2;
  return { style: `width:${r(W)}px;height:${r(H)}px;transform:translate3d(${r((x0 - g) * px)}px,${r((y0 - g) * px)}px,${r(cz * px)}px)`, faces };
}

/** Ключи клипа, по которым видно, что он гибкий (для старых файлов без флага flex). */
export function isFlexClip(c: { flex?: boolean; b: Record<string, { r?: Key[] } | undefined> }): boolean {
  return !!c.flex || 'rightForearm' in c.b || 'rightShin' in c.b;
}
