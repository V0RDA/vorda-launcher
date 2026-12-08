// Обратная синхронизация (08.12): образ, надетый в игре, — в Мастерскую лаунчера.
// Мод сам пишет config/vorda-wardrobe.json, когда игрок надевает вещь в игре; ядро сравнивает этот файл с тем, что
// положило в сборку, и отдаёт образ, если он новее выбора в лаунчере (wardrobe.rs read_back). Побеждает последнее
// изменение: новый выбор в Мастерской снимает «из игры» (wardrobe_sync), а при следующем запуске едет в игру.
import { call } from '../bridge';
import { DEFAULT_LOOK, normalizeLook, type Look } from './look';

const LOOK_KEY = 'vorda.workshop.look';
const SEEN_KEY = 'vorda.workshop.gameAt';
/** Событие окна: образ из игры сохранён (detail — Look); открытая Мастерская обновляет «надето». */
export const LOOK_FROM_GAME = 'vorda:look-from-game';

/**
 * Образ из файла мода поверх сохранённого в лаунчере: вещи — из игры, а сцена, VORDA Skin+ и свой PNG скина — из
 * лаунчера (в файле мода их нет или PNG там пережат). null — файл испорчен.
 */
export function mergeGameLook(prev: Look | null, wardrobe: unknown): Look | null {
  const n = normalizeLook(wardrobe, () => true);
  if (!n) return null;
  const base = prev ?? DEFAULT_LOOK;
  const out: Look = { ...n, scene: base.scene ?? n.scene };
  delete out.skinPlus;
  if (base.skinPlus) out.skinPlus = base.skinPlus;
  if (out.skin === 'custom' && base.skin === 'custom' && base.customSkin) out.customSkin = base.customSkin;
  return out;
}

function readLook(): Look | null {
  try {
    return JSON.parse(localStorage.getItem(LOOK_KEY) || 'null') as Look | null;
  } catch {
    return null;
  }
}

/** Спросить ядро; надето в игре новее — сохранить образ и сказать открытым страницам. Возвращает новый образ или null. */
export async function pullGameLook(): Promise<Look | null> {
  let r: { wardrobe: object; at: number } | null;
  try {
    r = await call('wardrobe_from_game');
  } catch {
    return null;
  }
  if (!r || !(r.at > 0)) return null;
  const seen = Number(localStorage.getItem(SEEN_KEY) || 0);
  if (r.at <= seen) return null;
  localStorage.setItem(SEEN_KEY, String(r.at));
  const next = mergeGameLook(readLook(), r.wardrobe);
  if (!next) return null;
  localStorage.setItem(LOOK_KEY, JSON.stringify(next));
  window.dispatchEvent(new CustomEvent<Look>(LOOK_FROM_GAME, { detail: next }));
  return next;
}
