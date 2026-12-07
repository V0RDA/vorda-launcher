// Какая сборка игрока подходит миру с Витрины (worldInstall.ts): та же сборка каталога VORDA (pack.catalog),
// а для своей сборки автора — та же версия Minecraft и загрузчик. Только готовые к игре сборки.
import type { Instance } from '../bridge';
import type { WorldPack } from './hall';

export const loaderOf = (l: string | null | undefined) => (l || 'vanilla').replace(/-.*$/, '').toLowerCase();

export function pickInstance(library: Pick<Instance, 'slug' | 'packId' | 'state' | 'version' | 'loader'>[], pack: WorldPack | null, mc: string | null) {
  const ready = library.filter((i) => i.state === 'ready' || i.state === 'update');
  if (pack?.catalog) return ready.find((i) => i.packId === pack.catalog) ?? null;
  const want = pack?.mc || mc;
  if (!want) return null;
  return ready.find((i) => i.version === want && String(i.loader).toLowerCase() === loaderOf(pack?.loader)) ?? null;
}
