// Полный образ из Мастерской для персонажа на главной (03.12, владелец: «не отображается косметика, которую я
// поставил»): раньше главная брала из образа только скин и плащ (homeLook.ts), а шляпа, причёска, лицо, одежда,
// крылья, питомец, аура и Skin+ были видны лишь в Мастерской. Здесь собирается всё то же, что рисует манекен
// Мастерской, — из сохранённого образа (localStorage vorda.workshop.look), каталога вещей и моделей мода.
import { buildItems, type CatalogFile, type WItem } from './catalog';
import { LOOK_SLOTS, type Look } from './look';
import { capeTexture } from './texture';
import { skinUrl } from './skins';
import { loadModels, type VModel } from './vox';
import { withProcWings } from './procWings';
import { colorsOf, EMPTY as SP_EMPTY, loadCatalog as loadSkinPlus, type Selection as SpSelection } from '../skins/skinplus';
import type { SkinPlusView } from '../skins/SkinPlusLayer.svelte';

export interface HomeWear {
  skin: string;
  slim: boolean;
  cape: string | null;
  capeItem: WItem | null;
  /** надетые вещи по слотам, как `items` у Mannequin */
  items: Record<string, WItem | null>;
  models: Record<string, VModel>;
  skinplus: SkinPlusView | null;
  /** id эмоции/танца из образа ('' — нет) */
  emote: string;
  emoteSub: string;
  /** есть что показать сверх скина и плаща — тогда главная рисует манекен Мастерской */
  dressed: boolean;
}

export function readLook(): Partial<Look> | null {
  try {
    return JSON.parse(localStorage.getItem('vorda.workshop.look') || 'null');
  } catch {
    return null;
  }
}

/** Слоты, где что-то надето (кроме плаща — его умеет и простой персонаж главной) */
export function wornSlots(look: Partial<Look> | null): (typeof LOOK_SLOTS)[number][] {
  if (!look) return [];
  return LOOK_SLOTS.filter((s) => s !== 'cape' && typeof look[s] === 'string' && look[s] !== 'none');
}

/** Нужен ли манекен: надета хоть одна вещь кроме плаща или включён Skin+ */
export function needsMannequin(look: Partial<Look> | null): boolean {
  return wornSlots(look).length > 0 || !!(look?.skinPlus && look.customSkin);
}

let fileP: Promise<CatalogFile | null> | null = null;
const loadFile = () => (fileP ??= import('./catalog.json').then((m) => m.default as unknown as CatalogFile).catch(() => null));

export async function homeWear(): Promise<HomeWear | null> {
  const look = readLook();
  if (!look) return null;
  const file = await loadFile();
  if (!file) return null;
  const items = buildItems(file, null, 0);
  const byKey = new Map(items.map((i) => [i.key, i]));
  const slim = look.model === 'slim';
  const skinItem = look.skin && look.skin !== 'custom' ? byKey.get('skin:' + look.skin) : undefined;
  const skin = look.skin === 'custom' && look.customSkin ? look.customSkin : skinItem ? skinUrl(skinItem) : '/skins/explorer.png';
  const capeItem = look.cape && look.cape !== 'none' ? (byKey.get('cape:' + look.cape) ?? null) : null;
  const worn: Record<string, WItem | null> = {};
  for (const s of wornSlots(look)) worn[s] = byKey.get(`${s}:${look[s]}`) ?? null;
  const dressed = Object.values(worn).some(Boolean) || !!(look.skinPlus && look.customSkin);
  const [models, spCat] = await Promise.all([
    dressed ? loadModels().catch(() => ({}) as Record<string, VModel>) : Promise.resolve({} as Record<string, VModel>),
    look.skinPlus && look.customSkin ? loadSkinPlus().catch(() => null) : Promise.resolve(null),
  ]);
  let skinplus: SkinPlusView | null = null;
  if (spCat && look.skinPlus && look.customSkin) {
    const sp = look.skinPlus as Partial<SpSelection>;
    const sel = { ...SP_EMPTY, ...sp, acc: (sp.acc as string[]) ?? [], colors: (sp.colors as SpSelection['colors']) ?? {} } as SpSelection;
    skinplus = { cat: spCat, sel, colors: colorsOf(sel, spCat), tex: look.customSkin, slim, skinTone: sel.colors.skin ? parseInt(sel.colors.skin.slice(1), 16) : null, moving: false, seed: 7 };
  }
  const emoteItem = look.emote ? byKey.get('emote:' + look.emote) : undefined;
  return {
    skin,
    slim,
    cape: capeItem ? capeTexture(capeItem.m, capeItem.p) : null,
    capeItem,
    items: worn,
    models: withProcWings(models, items),
    skinplus,
    emote: emoteItem?.id ?? '',
    emoteSub: emoteItem?.sub ?? '',
    dressed,
  };
}
