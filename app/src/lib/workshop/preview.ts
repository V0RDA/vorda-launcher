// Из чего рисовать вещь — одно решение для карточки (ItemThumb) и примерки (gl/look.ts lookOf) (правка владельца
// 06.12: «Морозный дух» на карточке был синим кубом с точками, а надетый — духом с глазами и пламенем). Порядок как в
// игре: питомец Bedrock (mod core/Pets) → модель мода (models.json, крылья без своей — перекрашенная форма) → коробки
// accessories.ts → SVG-крылья. Проверка «карточка = примерка» — preview.test.ts по всему каталогу.
import { bodyBoxes, earBoxes, faceBoxes, hairBoxes, hatBoxes, petBoxes, wingShape, withRarity, type Box, type WingShape } from './accessories';
import { procWings } from './procWings';
import { lookOf, petSpeciesOf } from './gl/look';
import type { PetsBundle } from './pets';
import type { VModel } from './vox';
import type { WItem } from './catalog';

export type PreviewSrc =
  | { kind: 'bedrock'; pet: string; tex: string }
  | { kind: 'model'; key: string; model: VModel }
  | { kind: 'boxes'; boxes: Box[] }
  | { kind: 'svgWings'; shape: WingShape }
  /** не объёмное: скин, плащ, аура, фон, граффити, движение — у карточки свой показ */
  | { kind: 'flat' };

/** Слоты с объёмным показом (модель, коробки, питомец) */
export const SOLID = new Set(['hat', 'hair', 'face', 'ears', 'body', 'wings', 'pet']);

/** Модель мода для вещи: своя или (крылья) перекрашенная форма той же модели — как withProcWings в Мастерской */
export function modelFor(models: Record<string, VModel> | null | undefined, item: Pick<WItem, 'key' | 'slot' | 'm' | 'p'>): VModel | null {
  if (!models) return null;
  return models[item.key] ?? (item.slot === 'wings' ? procWings(models, item.m, item.p) : null);
}

/** Карточка: из чего рисовать миниатюру (models — модели мода; pets — pets.json, null — ещё не загружен) */
export function previewOf(item: WItem, models: Record<string, VModel> | null | undefined, pets: PetsBundle | null): PreviewSrc {
  if (!SOLID.has(item.slot)) return { kind: 'flat' };
  const { slot, m, p, sub, rarity } = item;
  if (slot === 'pet') {
    const sp = petSpeciesOf({ pet: item }, pets);
    if (sp) return { kind: 'bedrock', pet: item.id, tex: sp.tex };
  }
  const model = modelFor(models, item);
  if (model) return { kind: 'model', key: item.key, model };
  if (slot === 'hat') return { kind: 'boxes', boxes: withRarity(hatBoxes(m, p), rarity, p) };
  if (slot === 'hair') return { kind: 'boxes', boxes: hairBoxes(m, p) };
  if (slot === 'face') return { kind: 'boxes', boxes: withRarity(faceBoxes(m, p), rarity, p, 'black') };
  if (slot === 'ears') return { kind: 'boxes', boxes: withRarity(earBoxes(m, p), rarity, p, 'grey') };
  if (slot === 'body') return { kind: 'boxes', boxes: withRarity(bodyBoxes(m, p, sub), rarity, p) };
  if (slot === 'pet') return { kind: 'boxes', boxes: withRarity(petBoxes(m, p, sub === 'flying' || sub === 'spirits'), rarity, p, 'ginger') };
  return { kind: 'svgWings', shape: wingShape(m, sub) };
}

/** Примерка: что ставит на манекен lookOf для одной этой вещи — тем же языком (для проверки карточек) */
export function wornOf(item: WItem, models: Record<string, VModel> | null | undefined, pets: PetsBundle | null): PreviewSrc {
  if (!SOLID.has(item.slot)) return { kind: 'flat' };
  const all = { ...(models ?? {}) };
  const own = modelFor(models, item);
  if (own) all[item.key] = own;
  const L = lookOf({ slim: false, items: { [item.slot]: item }, models: all, cape: null, capeItem: null, skinplus: null, fx: false, pets, prop: null });
  if (L.pet) {
    const sp = petSpeciesOf({ pet: item }, pets)!;
    return { kind: 'bedrock', pet: item.id, tex: sp.tex };
  }
  const part = L.parts.find((x) => x.key === item.key);
  if (part) return { kind: 'model', key: item.key, model: part.model };
  if (L.petVox.length) return { kind: 'model', key: item.key, model: all[item.key] };
  if (L.svgWings) return { kind: 'svgWings', shape: L.svgWings.shape };
  const boxes = L.petBoxes ?? (L.headBoxes.length ? L.headBoxes : L.torsoBoxes);
  return boxes.length ? { kind: 'boxes', boxes } : { kind: 'flat' };
}
