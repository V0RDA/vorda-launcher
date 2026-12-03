// Вход в мир друга (29.11, владелец: «любая созданная человеком сборка должна работать, даже если её нет в каталоге —
// люди не могут зайти друг к другу из-за ошибок»).
//
// Раньше лаунчер запускал у гостя сборку с ИМЕНЕМ ПАПКИ хозяина и требовал совпадения до байта. Своя сборка друга
// у гостя называется иначе — вход не работал никогда; сборка из каталога — только если совпали все моды.
// Теперь: ищем у гостя подходящую сборку по «паспорту» (link/identity.rs):
//   1) точная — тот же каталог, версия, Minecraft, загрузчик и отпечаток модов → запуск с проверкой;
//   2) та же — тот же каталог и версия (отпечаток другой: свои клиентские моды, FPS-бустер) → запуск без строгой проверки;
//   3) собранная по рецепту друга (запоминаем: каталог хозяина → папка гостя) → без строгой проверки;
//   4) папка с тем же именем и той же версией Minecraft (как было) → без строгой проверки.
// Нет ни одной — null: интерфейс предлагает собрать сборку по рецепту из приглашения или по ссылке «Поделиться».

export interface PackIdentity {
  catalogId?: string;
  releaseId?: string;
  minecraft?: string;
  loader?: string;
  fingerprint?: string;
  name?: string;
}
export interface LocalPack {
  slug: string;
  minecraft: string | null;
  name?: string | null;
}
export type Match = { slug: string; exact: boolean; sync?: boolean } | null;

const KEY = 'vorda.friendPacks';
const str = (x: unknown) => (typeof x === 'string' ? x : '');

/** Каталог хозяина → папка гостя, собранная по его рецепту. */
export function rememberFriendPack(catalogId: string, slug: string, store: Pick<Storage, 'getItem' | 'setItem'> = localStorage) {
  if (!catalogId || !slug) return;
  const map = friendPacks(store);
  map[catalogId] = slug;
  const keys = Object.keys(map);
  for (const k of keys.slice(0, Math.max(0, keys.length - 50))) delete map[k];
  store.setItem(KEY, JSON.stringify(map));
}
export function friendPacks(store: Pick<Storage, 'getItem'> = localStorage): Record<string, string> {
  try {
    const v = JSON.parse(store.getItem(KEY) ?? '{}');
    return v && typeof v === 'object' && !Array.isArray(v) ? (v as Record<string, string>) : {};
  } catch {
    return {};
  }
}

const loaderKind = (l: unknown) => str(l).toLowerCase().split('-')[0];
export const sameRelease = (a: PackIdentity, b: PackIdentity) =>
  !!a.catalogId && a.catalogId === b.catalogId && str(a.releaseId) === str(b.releaseId) && str(a.minecraft) === str(b.minecraft) && loaderKind(a.loader) === loaderKind(b.loader);
export const exactly = (a: PackIdentity, b: PackIdentity) => sameRelease(a, b) && str(a.loader) === str(b.loader) && !!a.fingerprint && a.fingerprint === b.fingerprint;

/**
 * Какую сборку гостя запускать к другу (30.11, владелец: «у сборок одинакового названия лаунчер выбирает не ту»).
 * Решают ФАЙЛЫ, а не названия: у своих сборок паспорт строится из имени папки (`local-<имя>`), и две разные сборки
 * «Minecraft 1.20.1 · Forge» считались одной. Порядок:
 *   1) `trust` — копия, которую лаунчер только что собрал/досинхронизировал для этого входа;
 *   2) точная — тот же каталог, версия и отпечаток (строгая проверка при запуске);
 *   3) моды байт в байт как в рецепте хозяина (SHA-1 файлов, служебные jar лаунчера не считаются);
 *   4) рецепта нет (сборка каталога VORDA/CurseForge/Modrinth): тот же каталог и версия — но не «local»;
 *   5) своя копия этого друга есть, но моды разошлись — `sync`: досинхронизировать и зайти;
 *   иначе null — интерфейс соберёт копию по рецепту.
 */
export async function pickFriendPack(
  want: PackIdentity | null,
  _hostSlug: string,
  library: LocalPack[],
  identityOf: (slug: string) => Promise<PackIdentity | null>,
  remembered: Record<string, string> = {},
  modsOf?: (slug: string) => Promise<string[]>,
  recipe?: unknown,
  trust?: string | null,
): Promise<Match> {
  if (trust && library.some((p) => p.slug === trust)) return { slug: trust, exact: false };
  const mc = str(want?.minecraft);
  const kind = loaderKind(want?.loader);
  const wantMods = recipeMods(recipe);
  const mine = want?.catalogId ? remembered[want.catalogId] : undefined;
  const fits = library.filter((p) => !mc || p.minecraft === mc);
  const order = [...fits.filter((p) => p.slug === mine), ...fits.filter((p) => p.slug !== mine)].slice(0, 12);
  const local = str(want?.releaseId) === 'local' || str(want?.catalogId).startsWith('local-');
  for (const p of order) {
    const id = await identityOf(p.slug).catch(() => null);
    if (!id || (mc && str(id.minecraft) !== mc) || (kind && loaderKind(id.loader) !== kind)) continue;
    if (want && !local && exactly(want, id)) return { slug: p.slug, exact: true };
    if (wantMods && modsOf) {
      const have = await modsOf(p.slug).catch(() => null);
      if (have && sameSet(have, wantMods)) return { slug: p.slug, exact: false };
      continue;
    }
    if (want && !local && sameRelease(want, id)) return { slug: p.slug, exact: false };
  }
  if (mine && library.some((p) => p.slug === mine)) return wantMods ? { slug: mine, exact: false, sync: true } : { slug: mine, exact: false };
  return null;
}

/** SHA-1 модов из рецепта хозяина (null — рецепта с файлами нет) */
export function recipeMods(recipe: unknown): string[] | null {
  const files = recipe && typeof recipe === 'object' ? (recipe as { files?: unknown }).files : null;
  if (!Array.isArray(files)) return null;
  const out: string[] = [];
  for (const f of files) {
    const path = str((f as { path?: unknown })?.path).toLowerCase();
    const sha = str((f as { sha1?: unknown })?.sha1).toLowerCase();
    const name = path.replace(/^mods\//, '');
    if (!/^[0-9a-f]{40}$/.test(sha) || isOurs(name)) continue;
    out.push(sha);
  }
  return [...new Set(out)].sort();
}
const isOurs = (name: string) => name === 'vorda-nexus.jar' || name.startsWith('vorda-link') || name.startsWith('vorda-boost-') || name.startsWith('vorda-genesis');
const sameSet = (a: string[], b: string[]) => {
  const x = [...new Set(a.map((h) => h.toLowerCase()))].sort();
  return x.length === b.length && x.every((h, i) => h === b[i]);
};
