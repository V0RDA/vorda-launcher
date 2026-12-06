// Образ друга для манекена Мастерской в профиле (06.12): то, что на нём надето по сайту (cosmetic_equipped), — теми
// же вещами каталога, моделями и плащами, что у своего персонажа на главной (workshop/homeWear.ts). Только чтение
// модулей Мастерской; грузится лениво — в бандл страницы «Друзья» не попадает, пока профиль не открыт.
import type { SkinRef, WornItem } from '../bridge';
import type { SkinPlusView } from '../skins/SkinPlusLayer.svelte';
import { colorsOf, EMPTY, loadCatalog, type Selection } from '../skins/skinplus';
import { buildItems, type CatalogFile, type WItem } from '../workshop/catalog';
import { LOOK_SLOTS } from '../workshop/look';
import { capeTexture } from '../workshop/texture';
import { loadModels, type VModel } from '../workshop/vox';
import { withProcWings } from '../workshop/procWings';

export interface FriendWear {
  skin: string;
  slim: boolean;
  /** объёмные детали Skin+ друга — та же сцена, без второй */
  skinplus: SkinPlusView | null;
  cape: string | null;
  capeItem: WItem | null;
  items: Record<string, WItem | null>;
  models: Record<string, VModel>;
  /** надетая эмоция/танец: показать по нажатию на фигуру */
  emote: { id: string; sub: string } | null;
}

let fileP: Promise<CatalogFile | null> | null = null;
const loadFile = () => (fileP ??= import('../workshop/catalog.json').then((m) => m.default as unknown as CatalogFile).catch(() => null));

export async function friendWear(worn: WornItem[], skin: string, ref: SkinRef | null = null): Promise<FriendWear> {
  const file = await loadFile();
  const items = file ? buildItems(file, null, 0) : [];
  const byKey = new Map(items.map((i) => [i.key, i]));
  const slots = new Set<string>(LOOK_SLOTS);
  const out: Record<string, WItem | null> = {};
  let capeItem: WItem | null = null;
  let emote: FriendWear['emote'] = null;
  for (const w of worn) {
    const it = byKey.get(`${w.slot}:${w.id}`) ?? null;
    if (!it) continue;
    if (w.slot === 'cape') capeItem = it;
    else if (w.slot === 'emote' || w.slot === 'dance') emote ??= { id: it.id, sub: it.sub ?? '' };
    else if (slots.has(w.slot)) out[w.slot] = it;
  }
  const dressed = Object.values(out).some(Boolean);
  const models = dressed ? await loadModels().catch(() => ({}) as Record<string, VModel>) : ({} as Record<string, VModel>);
  let skinplus: SkinPlusView | null = null;
  const raw = ref?.skinplus as Partial<Selection> | null | undefined;
  if (raw && (raw.hair || raw.face || raw.acc?.length)) {
    const cat = await loadCatalog().catch(() => null);
    if (cat) {
      const sel = { ...EMPTY, ...raw, acc: raw.acc ?? [], colors: raw.colors ?? {} } as Selection;
      skinplus = { cat, sel, colors: colorsOf(sel, cat), tex: skin, slim: !!ref?.slim, skinTone: sel.colors.skin ? parseInt(sel.colors.skin.slice(1), 16) : null, moving: false, seed: 7 };
    }
  }
  return { skin, slim: !!ref?.slim, skinplus, cape: capeItem ? capeTexture(capeItem.m, capeItem.p) : null, capeItem, items: out, models: withProcWings(models, items), emote };
}
