// Образ друга для манекена Мастерской в профиле (06.12): то, что на нём надето по сайту (cosmetic_equipped), — теми
// же вещами каталога, моделями и плащами, что у своего персонажа на главной (workshop/homeWear.ts). Только чтение
// модулей Мастерской; грузится лениво — в бандл страницы «Друзья» не попадает, пока профиль не открыт.
import type { WornItem } from '../bridge';
import { buildItems, type CatalogFile, type WItem } from '../workshop/catalog';
import { LOOK_SLOTS } from '../workshop/look';
import { capeTexture } from '../workshop/texture';
import { loadModels, type VModel } from '../workshop/vox';
import { withProcWings } from '../workshop/procWings';

export interface FriendWear {
  skin: string;
  cape: string | null;
  capeItem: WItem | null;
  items: Record<string, WItem | null>;
  models: Record<string, VModel>;
  /** надетая эмоция/танец: показать по нажатию на фигуру */
  emote: { id: string; sub: string } | null;
}

let fileP: Promise<CatalogFile | null> | null = null;
const loadFile = () => (fileP ??= import('../workshop/catalog.json').then((m) => m.default as unknown as CatalogFile).catch(() => null));

export async function friendWear(worn: WornItem[], skin: string): Promise<FriendWear> {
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
  return { skin, cape: capeItem ? capeTexture(capeItem.m, capeItem.p) : null, capeItem, items: out, models: withProcWings(models, items), emote };
}
