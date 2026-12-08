// Сцена WebGL2-манекена (cosmetics-hd): кости и геометрия образа — то же, что строит CSS-манекен
// (Mannequin.svelte, FlexBody.svelte, VoxPart.svelte, Voxels.svelte, Pet3D.svelte, PropPart.svelte), но матрицами:
// у каждой кости есть родитель и локальная матрица кадра; вершины несут номер кости, шейдер берёт её мировую матрицу
// из текстуры костей. Скелет и вещи строятся один раз на образ; в кадре — только матрицы (без аллокаций).
// Оси — как у CSS-манекена: x вправо, y вниз, z к зрителю, пиксели скина; начало — середина макушки (ступни на y = 32).
import { PARTS, CAPE } from '../../character/skin';
import { at, bytes, coarsen, type VModel, type VPart } from '../vox';
import { BONES as FLEX_BONES, PIVOT, pieces, type FB, type Piece } from '../flex';
import type { Pose } from '../clip';
import type { Box } from '../accessories';
import type { PropModel, PropsFile } from '../props';
import type { Rig } from '../pets';
import type { SkinPlusView } from '../../skins/SkinPlusLayer.svelte';
import { attachPieces, ATTACH, shapeQuads, type Attach } from '../../skins/layer';
import { tintPal, type Piece as SpPiece } from '../../skins/skinplus';
import type { WingShape } from '../accessories';
import { clippable, clipUnderHat, NO_RULE, type HeadRule } from '../headFit';
import { builders, colorCube, mcUV, rgba, texCube, voxChunk, type Builders, type FaceUV } from './mesh';
import { ident, m4, mulAt, poseBone, take, rotModel, rotX, rotY, rotZ, rotXr, rotYr, rotZr, scale, translate, type M4 } from './mat';

/** Что меняется каждый кадр (заполняет GlMannequin) */
export interface Frame {
  /** секунды с начала (анимации узлов вещей, дыхание) */
  t: number;
  yaw: number;
  pitch: number;
  /** поза клипа (уже с весом входа/выхода) или null — стойка */
  pose: Pose | null;
  /** клип гибкого рига */
  flex: boolean;
  /** «Шаг» — простой шаг без клипа */
  walk: boolean;
  /** анимации вещей и дыхание (false — миниатюра/«меньше движения» без танца) */
  live: boolean;
  /** масштаб и поворот предмета танца (призыв, окно показа) */
  propS: number;
  propR: number;
  /** позы питомца Bedrock: матрицы костей (three), высота парения, поворот */
  petPose: Float64Array | null;
  /** кадр лица Skin+: 0 — открыто, 1 — полуприкрыто, 2 — закрыто (skinplus.ts blink) */
  blink: number;
  petLift: number;
  petYaw: number;
}
export const newFrame = (): Frame => ({ t: 0, yaw: -24, pitch: 0, pose: null, flex: false, walk: false, live: true, propS: 1, propR: 0, petPose: null, petLift: 0, petYaw: 0, blink: 0 });

type Local = (o: M4, f: Frame) => void;
interface BoneDef {
  parent: number;
  /** локальная матрица: постоянная (static) или функция кадра */
  fixed: M4 | null;
  fn: Local | null;
}
export interface PetInput {
  rig: Rig;
  scale: number;
  fly: boolean;
}
export interface LookInput {
  slim: boolean;
  hideHat: boolean;
  /** вещи с моделью мода: модель и слот */
  parts: { key: string; slot: string; model: VModel }[];
  headBoxes: Box[];
  torsoBoxes: Box[];
  petBoxes: Box[] | null;
  cape: boolean;
  /** питомец Bedrock (Pet3D) */
  pet: PetInput | null;
  /** воксельный питомец (модель мода с костью pet) */
  petVox: VPart[];
  petFly: boolean;
  prop: { model: PropModel; file: PropsFile } | null;
  fx: boolean;
  /** укрупнение вокселей (vox.ts lodFor) */
  lod: number;
  /** VORDA Skin+: причёски, аксессуары, форма тела, лицо */
  skinplus?: SkinPlusView | null;
  /** только питомец Bedrock в середине кадра — миниатюра карточки (ItemThumb), без фигуры */
  petOnly?: boolean;
  /** вещи головы поверх причёски Skin+ (headFit.ts headRule); нет — как на голой голове */
  head?: HeadRule;
  /** крылья без модели мода — плоские SVG-формы (как .mq-wings у CSS-манекена) */
  svgWings?: { shape: WingShape; small: boolean; rank: number } | null;
}

/** Готовая сцена: кости (родители и локальные матрицы), геометрия по материалам, кости-якоря для ауры и тени */
export class Scene {
  defs: BoneDef[] = [];
  world: Float32Array;
  B: Builders = builders();
  /** кость пространства ауры (ступни, y вверх) */
  auraBone = 0;
  /** кости предмета танца (по руке) — точки следа и частиц PropFx */
  propBones: number[] = [];
  private scratch = m4();
  constructor(public look: LookInput) {
    build(this, look);
    this.world = new Float32Array(Math.max(1, this.defs.length) * 16);
  }
  bone(parent: number, fixed: M4 | null, fn: Local | null = null): number {
    this.defs.push({ parent, fixed, fn });
    return this.defs.length - 1;
  }
  /** Мировые матрицы всех костей кадра f (родители всегда раньше детей) */
  update(f: Frame): Float32Array {
    const W = this.world, L = this.scratch;
    for (let i = 0; i < this.defs.length; i++) {
      const d = this.defs[i];
      if (d.fixed) L.set(d.fixed);
      else {
        ident(L);
        d.fn?.(L, f);
      }
      if (d.parent < 0) W.set(L, i * 16);
      else mulAt(L, W, d.parent * 16, L), W.set(L, i * 16);
    }
    return W;
  }
}

const fixed = (fn: (o: M4) => void) => {
  const o = m4();
  fn(o);
  return o;
};
const ZERO: [number, number, number] = [0, 0, 0];
const rOf = (f: Frame, b: string) => (f.pose ? (f.pose[b as keyof Pose]?.r ?? ZERO) : ZERO);
const pOf = (f: Frame, b: string) => (f.pose ? (f.pose[b as keyof Pose]?.p ?? ZERO) : ZERO);

/* ---------- скин: развёртки частей и слоя поверх (character/skin.ts, flex.ts) ---------- */
function skinCube(S: Scene, bone: number, box: number[], c: { u: number; v: number; w: number; h: number; d: number }, inflate: number[] | null) {
  let b = box;
  if (inflate) {
    const cx = (box[0] + box[3]) / 2, cy = (box[1] + box[4]) / 2, cz = (box[2] + box[5]) / 2;
    const hx = ((box[3] - box[0]) / 2) * inflate[0], hy = ((box[4] - box[1]) / 2) * inflate[1], hz = ((box[5] - box[2]) / 2) * inflate[2];
    b = [cx - hx, cy - hy, cz - hz, cx + hx, cy + hy, cz + hz];
  }
  texCube(S.B.skin, b, mcUV(c.u, c.v, c.w, c.h, c.d), 64, 64, bone, -1);
}

/** UV граней блока гибкого рига — как pieceView в flex.ts (строки скина, срезы — ближайшая строка) */
const SRC = {
  body: { u: 16, v: 16, ou: 16, ov: 32, d: 4 }, head: { u: 0, v: 0, ou: 32, ov: 0, d: 8 },
  armR: { u: 40, v: 16, ou: 40, ov: 32, d: 4 }, armL: { u: 32, v: 48, ou: 48, ov: 48, d: 4 },
  legR: { u: 0, v: 16, ou: 0, ov: 32, d: 4 }, legL: { u: 16, v: 48, ou: 0, ov: 48, d: 4 },
};
function pieceUV(pc: Piece, over: boolean): FaceUV {
  const s = SRC[pc.src as keyof typeof SRC];
  const u = over ? s.ou : s.u, v = over ? s.ov : s.v, w = pc.w, d = s.d, rows = pc.r1 - pc.r0;
  const side = (du: number, sw: number): [number, number, number, number] => [u + du, v + d + pc.r0, sw, rows];
  const frontRow = (row: number): [number, number, number, number] => [u + d, v + d + Math.max(0, Math.min(11, row)), w, 1];
  return {
    front: side(d, w), back: side(d + w + d, w), right: side(0, d), left: side(d + w, d),
    top: pc.cutTop ? frontRow(Math.floor(pc.r0)) : [u + d, v, w, d],
    bottom: pc.cutBottom ? frontRow(Math.ceil(pc.r1) - 1) : [u + d + w, v, w, d],
  };
}

/* ---------- вещи ---------- */
/** Коробки Voxels.svelte: центр (x, y, −z), размер w×h×d; цвет — палитра, свечение — glow */
function boxes(S: Scene, list: Box[], bone: number, fx: boolean, k = 1) {
  for (const b of list) {
    const c = parseInt(b.c.replace('#', '').slice(0, 6), 16) || 0xc8c8c8;
    const col = rgba((c >> 16) & 255, (c >> 8) & 255, c & 255, 255);
    const x = b.x * k, y = b.y * k, z = -b.z * k, w = b.w * k, h = b.h * k, d = b.d * k;
    colorCube(b.glow && fx ? S.B.glow : S.B.color, [x - w / 2, y - h / 2, z - d / 2, x + w / 2, y + h / 2, z + d / 2], col, bone);
  }
}
/** Часть модели мода на суставе: сдвиг, отражение (VoxPart: scale3d(±sx, −1, 1)), узлы с анимацией, куски вокселей */
function voxPart(S: Scene, joint: number, part: VPart, offset: number[], mirror: boolean, sx: number, lod: number, fx: boolean, k = 1) {
  const root = S.bone(joint, fixed((o) => {
    scale(o, k, k, k);
    translate(o, offset[0], offset[1], offset[2]);
    scale(o, (mirror ? -1 : 1) * sx, -1, 1);
  }));
  const tmp = [0, 0, 0, 0, 0, 0, 1];
  const nodeBones = part.nodes.map(() => -1);
  part.nodes.forEach((n, i) => {
    const moving = !!n.a;
    const local: Local = (o, f) => {
      const v = at(n, moving && f.live ? f.t : 0, tmp);
      translate(o, v[0], v[1], v[2]);
      rotXr(o, v[3]);
      rotYr(o, v[4]);
      rotZr(o, v[5]);
      scale(o, n.s[0] * v[6], n.s[1] * v[6], n.s[2] * v[6]);
    };
    nodeBones[i] = S.bone(n.p >= 0 ? nodeBones[n.p] : root, moving ? null : fixed((o) => local(o, newFrame())), moving ? local : null);
  });
  for (const ch of part.chunks) {
    const s = ch.s * lod;
    const bone = S.bone(nodeBones[ch.node] ?? root, fixed((o) => scale(o, s, s, s)));
    voxChunk(S.B, coarsen(bytes(ch.vox), lod), ch.pal, s, bone, fx);
  }
}
/** Предмет танца (PropPart.svelte): кубы в осях модели (x, y, −z), группы со своим вращением, покачиванием, пульсом */
function prop(S: Scene, joint: number, model: PropModel, file: PropsFile, offset: number[], mirror: boolean) {
  const grip = [0, 10, 0];
  const root = S.bone(joint, null, (o, f) => {
    translate(o, offset[0], offset[1], offset[2]);
    if (mirror) scale(o, -1, 1, 1);
    if (f.propS <= 0) scale(o, 0, 0, 0);
    translate(o, grip[0], grip[1], -grip[2]);
    const ax = model.fx?.summon?.axis ?? 'x';
    if (f.propR) (ax === 'x' ? rotX : ax === 'y' ? rotY : rotZ)(o, f.propR);
    scale(o, f.propS, f.propS, f.propS);
    translate(o, -grip[0], -grip[1], grip[2]);
  });
  S.propBones.push(root);
  const groups = [root, ...(model.g ?? []).map((g) =>
    S.bone(root, null, (o, f) => {
      const t = f.live ? f.t : 0;
      const sp = g.spin ?? [0, 0, 0];
      translate(o, g.p[0], g.p[1], -g.p[2]);
      if (g.bob) translate(o, Math.sin(t * g.bob[3] * Math.PI * 2) * g.bob[0], Math.sin(t * g.bob[3] * Math.PI * 2) * g.bob[1], -Math.sin(t * g.bob[3] * Math.PI * 2) * g.bob[2]);
      rotModel(o, sp[0] * t, sp[1] * t, sp[2] * t);
      if (g.pulse) {
        const k = 1 + Math.sin(t * g.pulse[1] * Math.PI * 2) * g.pulse[0];
        scale(o, k, k, k);
      }
      translate(o, -g.p[0], -g.p[1], g.p[2]);
    }),
  )];
  for (const q of model.c) {
    const pal = file.pal[q[6]] ?? [200, 200, 200, 0];
    const energy = pal[3] === 2;
    let bone = groups[q[13] ?? 0] ?? root;
    if (q[10] || q[11] || q[12]) {
      bone = S.bone(bone, fixed((o) => {
        translate(o, q[7], q[8], -q[9]);
        rotModel(o, q[10], q[11], q[12]);
        translate(o, -q[7], -q[8], q[9]);
      }));
    }
    colorCube(energy ? S.B.glow : S.B.color, [q[0], q[1], -q[5], q[3], q[4], -q[2]], rgba(pal[0], pal[1], pal[2], 255), bone);
  }
}

/* ---------- сборка ---------- */
function build(S: Scene, L: LookInput) {
  if (L.petOnly) return petCard(S, L);
  const slim = L.slim, ARM_W = slim ? 3 : 4;
  // корень: поворот фигуры вокруг середины роста (CSS .mq-fig: rotateX(pitch) rotateY(yaw), начало — центр рамки)
  const fig = S.bone(-1, null, (o, f) => {
    translate(o, 0, 16, 0);
    rotX(o, f.pitch);
    rotY(o, f.yaw);
    translate(o, 0, -16, 0);
  });
  // аура: ступни (y = 32), y вверх, повёрнута вместе с фигурой (Aura.svelte поворачивает на yaw)
  S.auraBone = S.bone(fig, fixed((o) => (translate(o, 0, 32, 0), scale(o, 1, -1, 1))));
  // дыхание/корень клипа: вокруг таза (y 20), как transform-origin 50% 62.5% у .mq-breath
  const breath = S.bone(fig, null, (o, f) => {
    if (f.pose && !f.flex) {
      translate(o, 0, 20, 0);
      poseBone(o, f.pose.root?.r, f.pose.root?.p);
      translate(o, 0, -20, 0);
    } else if (f.live && !f.pose) {
      // спокойное дыхание стойки: грудь чуть поднимается (как .mq-breath в dances.css — едва заметно)
      translate(o, 0, 20, 0);
      scale(o, 1, 1 + Math.sin(f.t * 1.9) * 0.006, 1);
      translate(o, 0, -20, 0);
    }
  });
  const flexOn = (f: Frame) => f.flex;
  // ---- ванильный риг (обычные клипы, стойка, шаг)
  const waist = S.bone(breath, null, (o, f) => {
    translate(o, 0, 8, 0);
    if (flexOn(f)) return scale(o, 0, 0, 0) as unknown as void; // гибкий клип: ванильное тело спрятано
    if (f.pose) poseBone(o, f.pose.waist?.r, f.pose.waist?.p);
  });
  const torso = S.bone(waist, null, (o, f) => void (f.pose && poseBone(o, f.pose.body?.r, f.pose.body?.p)));
  const swing = (f: Frame, k: number) => (f.walk && !f.pose ? Math.sin(f.t * 6.2) * 32 * k : 0);
  const head = S.bone(waist, null, (o, f) => void poseBone(o, rOf(f, 'head'), pOf(f, 'head')));
  const armR = S.bone(waist, null, (o, f) => {
    translate(o, -5, 2, 0);
    poseBone(o, rOf(f, 'rightArm'), pOf(f, 'rightArm'));
    if (swing(f, 1)) rotX(o, swing(f, 1));
  });
  const armL = S.bone(waist, null, (o, f) => {
    translate(o, 5, 2, 0);
    poseBone(o, rOf(f, 'leftArm'), pOf(f, 'leftArm'));
    if (swing(f, -1)) rotX(o, swing(f, -1));
  });
  const hips = S.bone(breath, null, (o, f) => {
    translate(o, 0, 20, 0);
    if (flexOn(f)) return scale(o, 0, 0, 0) as unknown as void;
    if (f.pose?.waist) rotY(o, -f.pose.waist.r[1]);
  });
  const legR = S.bone(hips, null, (o, f) => {
    translate(o, -2, 0, 0);
    poseBone(o, rOf(f, 'rightLeg'), pOf(f, 'rightLeg'));
    if (swing(f, -1)) rotX(o, swing(f, -1));
  });
  const legL = S.bone(hips, null, (o, f) => {
    translate(o, 2, 0, 0);
    poseBone(o, rOf(f, 'leftLeg'), pOf(f, 'leftLeg'));
    if (swing(f, 1)) rotX(o, swing(f, 1));
  });
  const ov = [1.125, 1.07, 1.25], ovHead = [1.125, 1.125, 1.125];
  const arm = (k: 'armR' | 'armL') => ({ base: { ...PARTS[k].base, w: ARM_W }, over: { ...PARTS[k].over, w: ARM_W } });
  skinCube(S, torso, [-4, 0, -2, 4, 12, 2], PARTS.body.base, null);
  skinCube(S, torso, [-4, 0, -2, 4, 12, 2], PARTS.body.over, ov);
  skinCube(S, head, [-4, -8, -4, 4, 0, 4], PARTS.head.base, null);
  if (!L.hideHat) skinCube(S, head, [-4, -8, -4, 4, 0, 4], PARTS.head.over, ovHead);
  const ar = arm('armR'), al = arm('armL');
  skinCube(S, armR, [1 - ARM_W, -2, -2, 1, 10, 2], ar.base, null);
  skinCube(S, armR, [1 - ARM_W, -2, -2, 1, 10, 2], ar.over, ov);
  skinCube(S, armL, [-1, -2, -2, -1 + ARM_W, 10, 2], al.base, null);
  skinCube(S, armL, [-1, -2, -2, -1 + ARM_W, 10, 2], al.over, ov);
  for (const [b, k] of [[legR, 'legR'], [legL, 'legL']] as const) {
    skinCube(S, b, [-2, 0, -2, 2, 12, 2], PARTS[k].base, null);
    skinCube(S, b, [-2, 0, -2, 2, 12, 2], PARTS[k].over, ov);
  }

  // ---- гибкий риг (flex.ts / FlexBody.svelte): 15 костей, кисти-варежки; виден только в гибком клипе
  const fb: Partial<Record<FB | 'root', number>> = {};
  fb.root = S.bone(breath, null, (o, f) => {
    translate(o, 0, 8, 0);
    if (!flexOn(f)) return scale(o, 0, 0, 0) as unknown as void;
    const ro = f.pose?.root?.r ?? ZERO, rp = f.pose?.root?.p ?? ZERO;
    translate(o, rp[0], -rp[1], rp[2]);
    translate(o, 0, 12, 0);
    rotModel(o, ro[0], ro[1], ro[2]);
    translate(o, 0, -12, 0);
  });
  const PARENT: Record<FB, FB | 'root'> = {
    belly: 'root', chest: 'belly', head: 'chest',
    rightArm: 'chest', rightForearm: 'rightArm', rightHand: 'rightForearm', leftArm: 'chest', leftForearm: 'leftArm', leftHand: 'leftForearm',
    rightLeg: 'root', rightShin: 'rightLeg', rightFoot: 'rightShin', leftLeg: 'root', leftShin: 'leftLeg', leftFoot: 'leftShin',
  };
  const POSE_OF: Partial<Record<FB, string>> = { chest: 'body' };
  for (const b of FLEX_BONES) {
    const pv = PIVOT[b], name = POSE_OF[b] ?? b;
    fb[b] = S.bone(fb[PARENT[b]]!, null, (o, f) => {
      translate(o, pv[0], pv[1], -pv[2]);
      const a = rOf(f, name);
      rotModel(o, a[0], a[1], a[2]);
    });
    for (const pc of pieces(b, slim)) {
      const [x0, y0, z0, x1, y1, z1] = pc.box;
      texCube(S.B.skin, [x0, y0, -z1, x1, y1, -z0], pieceUV(pc, false), 64, 64, fb[b]!, -1);
      if (pc.over && !(L.hideHat && b === 'head')) {
        const g = 0.25;
        texCube(S.B.skin, [x0 - g, y0 - g, -z1 - g, x1 + g, y1 + g, -z0 + g], pieceUV(pc, true), 64, 64, fb[b]!, -1);
      }
    }
  }
  const flexChest = S.bone(fb.chest!, fixed((o) => translate(o, 0, -6, 0)));

  // ---- вещи: одни и те же на обоих ригах (точки крепления как у мода — headAcc / chestAcc / limbAcc)
  // сустав-переключатель: мировая матрица ванильного или гибкого сустава (вещи строятся один раз, а не на двух ригах)
  const at2 = (vanilla: number, flexB: number) => [S.bone(-1, null, (o, f) => void take(o, S.world, (f.flex ? flexB : vanilla) * 16))];
  const joints = {
    head: at2(head, fb.head!), body: at2(torso, flexChest),
    armR: at2(armR, fb.rightArm!), armL: at2(armL, fb.leftArm!), legR: at2(legR, fb.rightLeg!), legL: at2(legL, fb.leftLeg!),
  };
  // шляпа-обруч и ушки на объёмной причёске: подъём на толщину макушки и шире — вокруг центра макушки (0, −8, 0)
  const fit = L.head?.fit;
  const fitted = fit ? joints.head.map((j) => S.bone(j, fixed((o) => (translate(o, 0, -8 - fit.lift, 0), scale(o, fit.k, fit.k, fit.k), translate(o, 0, 8, 0))))) : null;
  for (const { key, slot, model } of L.parts) {
    if (key.startsWith('pet:')) continue;
    const onHair = fitted && ((slot === 'hat' && !L.head!.underHat) || slot === 'ears');
    for (const part of model.parts) {
      const ax = ARM_W / 2 - 1, sxa = slim ? 0.75 : 1;
      for (const j of part.bone === 'head' ? (onHair ? fitted : joints.head) : part.bone === 'body' ? joints.body : [])
        voxPart(S, j, part, part.bone === 'body' ? [0, 6, 0] : [0, 0, 0], false, 1, L.lod, L.fx);
      if (part.bone === 'arm') {
        for (const j of joints.armR) voxPart(S, j, part, [-ax, 0, 0], false, sxa, L.lod, L.fx);
        for (const j of joints.armL) voxPart(S, j, part, [ax, 0, 0], true, sxa, L.lod, L.fx);
      } else if (part.bone === 'leg') {
        for (const j of joints.legR) voxPart(S, j, part, [0.1, 0, 0], false, 1, L.lod, L.fx);
        for (const j of joints.legL) voxPart(S, j, part, [-0.1, 0, 0], true, 1, L.lod, L.fx);
      }
    }
  }
  for (const j of joints.head) boxes(S, L.headBoxes, j, L.fx);
  if (L.skinplus) skinPlus(S, L.skinplus, L.head ?? NO_RULE, { head: joints.head[0], chest: joints.body[0], armR: joints.armR[0], armL: joints.armL[0], legR: joints.legR[0], legL: joints.legL[0] });
  if (L.svgWings) for (const j of joints.body) svgWings(S, j, L.svgWings);
  for (const j of joints.body) boxes(S, L.torsoBoxes, j, L.fx);
  if (L.cape)
    for (const j of joints.body) {
      // .mq-capej translateZ(−2.5) · .mq-cape rotateX(−8°) от верхнего края · кубоид 10×16×1, развёрнутый на 180°
      const b = S.bone(j, fixed((o) => {
        translate(o, 0, 0, -2.5);
        rotX(o, -8);
        translate(o, 0, 8, 0);
        rotY(o, 180);
        translate(o, 0, -8, 0);
      }));
      texCube(S.B.cape, [-5, 0, -0.5, 5, 16, 0.5], mcUV(CAPE.u, CAPE.v, CAPE.w, CAPE.h, CAPE.d), 64, 32, b, -1);
    }
  // предмет танца: в руке (ванильная рука — от плеча к оси, гибкая — в кисти на 8 px выше), на голове, на груди
  if (L.prop) {
    const { model, file } = L.prop;
    const armX = (k: string) => (k === 'armR' ? -1 + (slim ? 0.5 : 0) : 1 - (slim ? 0.5 : 0));
    // в руке: ванильная рука — от плеча к оси руки, гибкая — в кисти на 8 px выше (две кости-переключателя)
    const hand = (v: number, f: number, dx: number) => S.bone(-1, null, (o, fr) => {
      take(o, S.world, (fr.flex ? f : v) * 16);
      if (fr.flex) translate(o, 0, -8, 0);
      else translate(o, dx, 0, 0);
    });
    if (model.at === 'R' || model.at === 'B') prop(S, hand(armR, fb.rightHand!, armX('armR')), model, file, [0, 0, 0], false);
    if (model.at === 'L' || model.at === 'B') prop(S, hand(armL, fb.leftHand!, armX('armL')), model, file, [0, 0, 0], model.at === 'B');
    if (model.at === 'H') for (const j of joints.head) prop(S, j, model, file, [0, 0, 0], false);
    if (model.at === 'T') for (const j of joints.body) prop(S, j, model, file, [0, 0, 0], false);
  }

  // ---- питомец: сбоку от фигуры и не вращается вместе с ней (как .mq-pet: rotateY(yaw − 30))
  // сбоку от фигуры с зазором: как CSS-манекен, который отодвигал питомца, пока тот не переставал налезать (petDx)
  let petR = 6;
  if (L.pet) for (const q of L.pet.rig.quads) for (const p of q.pts) petR = Math.max(petR, Math.hypot(p[0], p[2]) * L.pet.scale);
  const petX = 8 + 2 + petR;
  if (L.pet) {
    const P = L.pet;
    const root = S.bone(-1, null, (o, f) => {
      translate(o, petX, P.fly ? 32 - 6.4 : 32, 0);
      rotY(o, f.yaw - 30);
      rotY(o, 180 + f.petYaw);
      translate(o, 0, -f.petLift, 0);
      scale(o, P.scale, -P.scale, P.scale); // three (y вверх) → манекен (y вниз)
    });
    petMesh(S, P, root);
  } else if (L.petVox.length || L.petBoxes) {
    const root = S.bone(-1, null, (o, f) => {
      translate(o, petX, L.petFly ? 32 - 6.4 : 32, 0);
      rotY(o, f.yaw - 30);
      if (L.petFly && f.live) translate(o, 0, Math.sin(f.t * 2.1) * 1.2, 0);
    });
    for (const part of L.petVox) voxPart(S, root, part, [0, 0, 0], false, 1, 1, L.fx, 0.75);
    if (L.petBoxes) boxes(S, L.petBoxes, root, L.fx, 0.75);
  }
}

/** Сетка питомца Bedrock на кости root: кости рига (поза — f.petPose) и квады по материалам */
function petMesh(S: Scene, P: PetInput, root: number) {
  const bones = P.rig.bones.map((_, i) =>
    S.bone(root, null, (o, f) => {
      if (f.petPose) take(o, f.petPose, i * 16);
    }),
  );
  for (const q of P.rig.quads) {
    const B = q.mat === 2 ? S.B.petGlow : q.mat === 1 ? S.B.petGlass : S.B.pet;
    const [u0, v0, u1, v1] = q.uv;
    const [a, b, c, d] = q.pts;
    // нормаль грани из углов (у Bedrock-кубов грани плоские)
    const e1 = [b[0] - a[0], b[1] - a[1], b[2] - a[2]], e2 = [d[0] - a[0], d[1] - a[1], d[2] - a[2]];
    let nx = e1[1] * e2[2] - e1[2] * e2[1], ny = e1[2] * e2[0] - e1[0] * e2[2], nz = e1[0] * e2[1] - e1[1] * e2[0];
    const l = Math.hypot(nx, ny, nz) || 1;
    (nx /= -l), (ny /= -l), (nz /= -l);
    B.reserve(4);
    const uvs = [[u0, v0], [u1, v0], [u1, v1], [u0, v1]];
    const vi = [a, b, c, d].map((p, k) => B.vert(p[0], p[1], p[2], nx, ny, nz, uvs[k][0] / P.rig.tw, uvs[k][1] / P.rig.th, -1, bones[q.bone]));
    B.quad(vi[0], vi[1], vi[2], vi[3]);
  }
}
/** Габарит питомца в покое (пиксели рига, y вверх): центр и размер для кадра карточки */
export function petBounds(rig: Rig) {
  const a = [Infinity, Infinity, Infinity], z = [-Infinity, -Infinity, -Infinity];
  for (const q of rig.quads) for (const p of q.pts) for (let k = 0; k < 3; k++) (a[k] = Math.min(a[k], p[k])), (z[k] = Math.max(z[k], p[k]));
  if (!rig.quads.length) return { c: [0, 0, 0], size: 1 };
  return { c: [(a[0] + z[0]) / 2, (a[1] + z[1]) / 2, (a[2] + z[2]) / 2], size: Math.max(z[1] - a[1], Math.hypot(z[0] - a[0], z[2] - a[2])) };
}
/** Миниатюра карточки: один питомец в середине рамки (0, 16), повёрнут как на манекене (yaw − 30, лицом к зрителю) */
function petCard(S: Scene, L: LookInput) {
  const P = L.pet;
  if (!P) return;
  const { c } = petBounds(P.rig);
  const root = S.bone(-1, null, (o, f) => {
    translate(o, 0, 16, 0);
    rotX(o, f.pitch);
    rotY(o, f.yaw - 30);
    rotY(o, 180);
    scale(o, P.scale, -P.scale, P.scale);
    translate(o, -c[0], -c[1], -c[2]);
  });
  petMesh(S, P, root);
}

/* ---------- VORDA Skin+ (skins/layer.ts, SkinPlusLayer.svelte): детали, форма тела, лицо ---------- */
const FACE_Z = 4.15;
function skinPlus(S: Scene, v: SkinPlusView, rule: HeadRule, joint: Record<Attach, number>) {
  const hair = new Set<SpPiece>(v.sel.hair ? (v.cat.hair[v.sel.hair]?.pieces ?? []) : []);
  // причёска Мастерской вместо причёски Skin+; под шапкой пряди hideUnderHat обрезаны по ней (headFit clipUnderHat)
  const cut = (p: SpPiece) => !!(rule.hat && p.hideUnderHat && clippable(p));
  const skip = (p: SpPiece) => (rule.hideHair && hair.has(p)) || (rule.underHat && !!p.hideUnderHat && !cut(p));
  for (const at of Object.keys(joint) as Attach[]) {
    const mine = attachPieces(v.cat, v.sel, at).filter((p) => !skip(p));
    const build = (p: SpPiece, parent: number, depth: number, root: boolean) => {
      const off = ATTACH[p.bone][1], pv = p.pivot ?? [0, 0, 0];
      const a = root ? [off[0] + pv[0], off[1] + pv[1], off[2] + pv[2]] : pv;
      const place = (o: M4) => {
        translate(o, a[0], a[1], -a[2]);
        if (p.rot) rotModel(o, p.rot[0], p.rot[1], p.rot[2]);
      };
      // раскачка прядей (как .sway / .sway.moving): в покое — едва заметно, в танце — с запаздыванием по цепочке
      const sway = p.sway ? { amp: Math.min(p.sway.max, 4 + p.sway.lag * 4) * (p.sway.bounce ? 0.5 : 1), delay: depth * 0.09 } : null;
      const node = S.bone(parent, sway ? null : fixed(place), sway ? (o, f) => {
        place(o);
        if (!f.live) return;
        const t = f.t - sway.delay;
        if (f.pose) {
          const c = -Math.cos((Math.PI * t) / 0.62);
          rotX(o, 0.6 * sway.amp * c);
          rotZ(o, -0.45 * sway.amp * c);
        } else {
          const k = 0.5 - 0.5 * Math.cos((2 * Math.PI * t) / 3.2);
          rotX(o, sway.amp * 0.12 * k);
          rotZ(o, -sway.amp * 0.08 * k);
        }
      } : null);
      const ch = p.chunk, sc = ch.s;
      const bone = S.bone(node, fixed((o) => (scale(o, p.mirror ? -1 : 1, 1, -1), scale(o, sc, sc, sc))));
      voxChunk(S.B, cut(p) ? clipUnderHat(p, rule.hat!) : bytes(ch.vox), tintPal(ch, v.colors), sc, bone, true);
      for (const c of mine) if (c.parent === p.piece && c.bone === p.bone) build(c, node, depth + 1, false);
    };
    for (const p of mine) if (!p.parent) build(p, joint[at], 0, true);
    // коробки формы тела — текстура склейки скина Skin+ (view.tex)
    const B = S.B.spskin;
    for (const q of shapeQuads(v.cat, v.sel, at, v.slim)) {
      const [a, b, , d] = q.pts;
      const e1 = [b[0] - a[0], b[1] - a[1], b[2] - a[2]], e2 = [d[0] - a[0], d[1] - a[1], d[2] - a[2]];
      let nx = e1[1] * e2[2] - e1[2] * e2[1], ny = e1[2] * e2[0] - e1[0] * e2[2], nz = e1[0] * e2[1] - e1[1] * e2[0];
      const l = Math.hypot(nx, ny, nz) || 1;
      (nx /= -l), (ny /= -l), (nz /= -l);
      const [u0, v0, u1, v1] = q.uv;
      const uv = [[u0, v0], [u1, v0], [u1, v1], [u0, v1]];
      B.reserve(4);
      const vi = q.pts.map((p, k) => B.vert(p[0], p[1], p[2], nx, ny, nz, uv[k][0] / 64, uv[k][1] / 64, -1, joint[at]));
      B.quad(vi[0], vi[1], vi[2], vi[3]);
    }
    // лицо 8×8 перед гранью головы: три кадра (открыто, полуприкрыто, закрыто), виден один — по морганию
    if (at === 'head' && v.sel.face && v.cat.faces[v.sel.face]) {
      for (let ph = 0; ph < 3; ph++) {
        const fb = S.bone(joint.head, null, (o, f) => void (f.blink !== ph && scale(o, 0, 0, 0)));
        const F = S.B.face;
        F.reserve(4);
        const v0 = ph / 3, v1 = (ph + 1) / 3;
        const vi = [[-4, -8, 0, v0], [4, -8, 1, v0], [4, 0, 1, v1], [-4, 0, 0, v1]].map(([x, y, u, vv]) => F.vert(x, y, FACE_Z, 0, 0, 1, u, vv, -1, fb));
        F.quad(vi[0], vi[1], vi[2], vi[3]);
      }
    }
  }
}

/* ---------- крылья без модели (SVG-формы CSS-манекена: .mq-wings, анимация mq-flapR/L) ---------- */
function svgWings(S: Scene, joint: number, w: { shape: WingShape; small: boolean; rank: number }) {
  const W = w.small ? 9 : 14, H = w.small ? 7 : 11, oy = 0.2 * H;
  const group = S.bone(joint, fixed((o) => translate(o, 0, 2, -2.6)));
  const ease = (x: number) => x * x * (3 - 2 * x);
  for (const side of [1, -1]) {
    // правое крыло (на экране слева от спины) открывается от x = 0 вправо, левое — зеркально; петля 2,8 с, в танце 0,5 с
    const bone = S.bone(group, null, (o, f) => {
      const per = f.pose ? 0.5 : 2.8;
      const k = f.live ? ease(1 - Math.abs(((f.t % per) / per) * 2 - 1)) : 0;
      translate(o, 0, oy, 0);
      rotY(o, side * (-28 - 20 * k));
      rotZ(o, side * -4 * k);
      translate(o, 0, -oy, 0);
    });
    const B = S.B.wing;
    const layer = (x0: number, y0: number, ww: number, hh: number, z: number, vA: number, vB: number) => {
      B.reserve(4);
      const xs = side > 0 ? [x0, x0 + ww] : [-x0, -x0 - ww];
      // у левого крыла картинка отражена (svg scaleX(−1)) — u идёт от корня крыла наружу у обоих
      const vi = [[xs[0], y0, 0, vA], [xs[1], y0, 1, vA], [xs[1], y0 + hh, 1, vB], [xs[0], y0 + hh, 0, vB]].map(([x, y, u, vv]) => B.vert(x, y, z, 0, 0, -1, u, vv, -1, bone));
      B.quad(vi[0], vi[1], vi[2], vi[3]);
    };
    layer(0, 0, W, H, 0, 0, 0.5);
    if (w.rank >= 3) layer(W * 0.06, H * 0.18, W * 0.7, H * 0.72, -0.15, 0.5, 1);
  }
}
