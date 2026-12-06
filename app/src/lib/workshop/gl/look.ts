// Образ → входные данные сцены WebGL2 (cosmetics-hd): одна функция для живого манекена (GlMannequin) и миниатюр
// (GlThumb / thumbs.ts) — те же решения, что производные Mannequin.svelte: вещь с моделью мода — моделью, без модели —
// коробками accessories.ts; крылья без модели — SVG-формой; питомец Bedrock, воксельный или коробками; Skin+.
// Плюс текстуры, которые рисует код: SVG-крылья и три кадра лица Skin+.
import { lodFor, voxCount, type VModel } from '../vox';
import { bodyBoxes, capeExtras, earBoxes, faceBoxes, hairBoxes, hatBoxes, petBoxes, RANK, wingExtras, wingShape, withRarity, type Box, type WingShape } from '../accessories';
import { buildRig, clipFor, parseAnims, poseRig, type PetsBundle, type PetSpecies, type Rig } from '../pets';
import { palette } from '../palettes';
import { faceFrame } from '../../skins/skinplus';
import type { PropModel, PropsFile } from '../props';
import type { WItem } from '../catalog';
import type { SkinPlusView } from '../../skins/SkinPlusLayer.svelte';
import type { LookInput } from './scene';
import { headRule, NO_RULE } from '../headFit';

export interface LookArgs {
  slim: boolean;
  items: Partial<Record<string, WItem | null>>;
  models: Record<string, VModel> | null;
  cape: string | null;
  capeItem: WItem | null;
  skinplus: SkinPlusView | null;
  fx: boolean;
  pets: PetsBundle | null;
  prop: { model: PropModel; file: PropsFile } | null;
}

/** Питомец Bedrock надетой вещи: вид и адрес текстуры (или null — воксельный/коробками) */
export function petSpeciesOf(items: Partial<Record<string, WItem | null>>, pets: PetsBundle | null): { sp: PetSpecies; tex: string } | null {
  const id = items.pet?.id;
  const p = id && pets ? pets.pets[id] : null;
  const sp = p ? pets!.species[p.species] : null;
  return sp && p ? { sp, tex: `/nexus/pets/${p.texture}${pets!.rev ? `?v=${pets!.rev}` : ''}` } : null;
}
const rigs = new WeakMap<PetSpecies, Rig>();
/** Риг вида (один на вид за запуск: витрина карточек и примерка строят его один раз) */
export function rigOf(sp: PetSpecies): Rig {
  let r = rigs.get(sp);
  if (!r) rigs.set(sp, (r = buildRig(sp.geo)));
  return r;
}
const stills = new WeakMap<PetSpecies, Float64Array>();
/** Поза покоя питомца для неподвижных кадров (карточка, мини-образы): первый кадр клипа «стоит», как в примерке */
export function petStill(sp: PetSpecies): Float64Array {
  let p = stills.get(sp);
  if (!p) {
    const idle = clipFor(parseAnims(sp.animation), 'idle');
    stills.set(sp, (p = poseRig(rigOf(sp), idle ? [{ clip: idle, t: 0, w: 1 }] : [])));
  }
  return p;
}
/** Палитра SVG-крыльев (как --w1..--w3 у .mq-wings) */
export const wingPalette = (it: WItem | null | undefined) => palette(it?.p, 'white');

export function lookOf(a: LookArgs): LookInput {
  const { items, models } = a;
  const modelOf = (it: WItem | null | undefined) => (it && models ? (models[it.key] ?? null) : null);
  const proc = (slot: string) => {
    const it = items[slot];
    return it && !modelOf(it) ? it : null;
  };
  const parts: LookInput['parts'] = [];
  for (const it of Object.values(items)) {
    const m = modelOf(it);
    if (m && it && it.slot !== 'pet') parts.push({ key: it.key, slot: it.slot, model: m });
  }
  const headBoxes: Box[] = [
    ...(proc('hair') ? hairBoxes(proc('hair')!.m, proc('hair')!.p) : []),
    ...(proc('ears') ? withRarity(earBoxes(proc('ears')!.m, proc('ears')!.p), proc('ears')!.rarity, proc('ears')!.p, 'grey') : []),
    ...(proc('face') ? withRarity(faceBoxes(proc('face')!.m, proc('face')!.p), proc('face')!.rarity, proc('face')!.p, 'black') : []),
    ...(proc('hat') ? withRarity(hatBoxes(proc('hat')!.m, proc('hat')!.p), proc('hat')!.rarity, proc('hat')!.p) : []),
  ];
  const torsoBoxes: Box[] = [
    ...(proc('body') ? withRarity(bodyBoxes(proc('body')!.m, proc('body')!.p, proc('body')!.sub), proc('body')!.rarity, proc('body')!.p) : []),
    ...(a.cape && a.capeItem ? capeExtras(a.capeItem.rarity, a.capeItem.p, a.capeItem.m) : []),
    ...(proc('wings') ? wingExtras(proc('wings')!.rarity, proc('wings')!.p) : []),
  ];
  const petIt = items.pet;
  const petSp = petSpeciesOf(items, a.pets);
  const petModel = petIt && !petSp ? modelOf(petIt) : null;
  const w = proc('wings');
  // вещи головы поверх причёски Skin+ (headFit.ts): причёска Мастерской вместо неё, сплошная шляпа — макушка под
  // шляпой, обруч и ушки — на волосах
  const head = a.skinplus ? headRule(a.skinplus.cat, a.skinplus.sel, !!items.hair, items.hat ? modelOf(items.hat) : null) : NO_RULE;
  return {
    slim: a.slim,
    hideHat: !head.hatLayer,
    head,
    parts,
    headBoxes,
    torsoBoxes,
    petBoxes: petIt && !petSp && !petModel ? withRarity(petBoxes(petIt.m, petIt.p, petIt.sub === 'flying' || petIt.sub === 'spirits'), petIt.rarity, petIt.p, 'ginger') : null,
    cape: !!a.cape,
    pet: petSp ? { rig: rigOf(petSp.sp), scale: petSp.sp.scale ?? 0.6, fly: petSp.sp.kind !== 'ground' } : null,
    petVox: petModel ? petModel.parts.filter((p) => p.bone === 'pet') : [],
    petFly: !!petIt && petIt.sub !== 'ground',
    prop: a.prop,
    fx: a.fx,
    lod: lodFor(Object.values(items).reduce((s, it) => s + (modelOf(it) ? voxCount(modelOf(it)!) : 0), 0)) > 2 ? 2 : 1,
    skinplus: a.skinplus,
    svgWings: w ? { shape: wingShape(w.m, w.sub), small: w.small, rank: RANK[w.rarity] ?? 1 } : null,
  };
}

/* ---------- текстуры, которые рисует код ---------- */
// SVG-формы крыльев (viewBox 100×70) — как сниппет wingPath в Mannequin.svelte
/** Контуры SVG-крыльев (одно крыло, корень слева, поле 100×70) — текстура сцены и силуэт карточки */
export const WING_D: Record<WingShape, string[]> = {
  membrane: ['M0 8 L100 0 L92 22 L80 18 L74 40 L60 32 L50 56 L36 42 L22 64 L0 30 Z'],
  insect: ['M0 20 C30 -10 95 -6 96 22 C96 40 60 42 0 34 Z', 'M0 36 C30 40 70 50 62 68 C50 76 14 60 0 44 Z'],
  tech: ['M0 10 H96 V20 H80 V30 H64 V40 H44 V50 H24 V60 H0 Z'],
  crystal: ['M0 18 L40 0 L100 6 L70 22 L90 34 L50 40 L62 60 L0 40 Z'],
  feather: ['M0 14 C40 -6 90 0 100 10 L84 20 L94 28 L74 34 L84 44 L60 46 L66 58 L36 54 L0 42 Z'],
};
const wingCache = new Map<string, HTMLCanvasElement>();
/**
 * Текстура SVG-крыльев: сверху — основной слой (заливка w1, обводка w2), снизу — второй слой редких (w2, обводка w3).
 * Насекомые и кристальные — полупрозрачные, как color-mix в CSS.
 */
export function wingTexture(shape: WingShape, pal: [string, string, string]): HTMLCanvasElement | null {
  if (typeof document === 'undefined') return null;
  const key = shape + pal.join();
  let c = wingCache.get(key);
  if (c) return c;
  c = document.createElement('canvas');
  c.width = 200;
  c.height = 280;
  const x = c.getContext('2d');
  if (!x) return null;
  const alpha = shape === 'insect' ? 0.7 : shape === 'crystal' ? 0.75 : 1;
  for (let layer = 0; layer < 2; layer++) {
    x.save();
    x.translate(0, layer * 140);
    x.scale(2, 2);
    x.lineJoin = 'round';
    WING_D[shape].forEach((d, i) => {
      const p = new Path2D(d);
      x.globalAlpha = alpha;
      x.fillStyle = layer || i ? pal[1] : pal[0];
      x.fill(p);
      x.globalAlpha = 1;
      x.strokeStyle = layer || shape === 'crystal' ? pal[2] : pal[1];
      x.lineWidth = 1.6;
      x.stroke(p);
    });
    x.restore();
  }
  if (wingCache.size > 16) wingCache.clear();
  wingCache.set(key, c);
  return c;
}
const faceCache = new WeakMap<object, Map<string, HTMLCanvasElement>>();
/** Три кадра лица Skin+ (открыто, полуприкрыто, закрыто) одной картинкой сверху вниз — как faceFrames у CSS-слоя */
export function faceTexture(v: SkinPlusView | null): HTMLCanvasElement | null {
  const face = v?.sel.face ? v.cat.faces[v.sel.face] : null;
  if (!v || !face || typeof document === 'undefined') return null;
  let per = faceCache.get(face);
  if (!per) faceCache.set(face, (per = new Map()));
  const key = `${v.sel.expr}|${JSON.stringify(v.colors)}|${v.skinTone ?? ''}`;
  let c = per.get(key);
  if (c) return c;
  c = document.createElement('canvas');
  c.width = face.size;
  c.height = face.size * 3;
  const x = c.getContext('2d');
  if (!x) return null;
  for (let ph = 0; ph < 3; ph++) x.putImageData(new ImageData(faceFrame(face, v.sel.expr, ph, v.colors, v.skinTone) as Uint8ClampedArray<ArrayBuffer>, face.size, face.size), 0, ph * face.size);
  if (per.size >= 12) per.clear();
  per.set(key, c);
  return c;
}
