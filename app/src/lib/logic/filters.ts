// Фильтрация и сортировка каталога. В приложении это делает Rust (ТЗ §2),
// здесь — эталон для мока и тестов; поведение должно совпадать с ядром.
import { needMb } from './memory';
import type { CatalogFilters, CatalogQuery, Fit, Genre, Loader, PackSummary, Sort, SystemInfo } from '../bridge/types';
import type { IconName } from '../icons/icons';

export const GENRES: { id: Genre; label: string; icon: IconName }[] = [
  { id: 'rpg', label: 'RPG', icon: 'sword' },
  { id: 'survival', label: 'Выживание', icon: 'pickaxe' },
  { id: 'technology', label: 'Техника', icon: 'settings' },
  { id: 'cozy', label: 'Уют', icon: 'mug' },
  { id: 'horror', label: 'Хоррор', icon: 'skull' },
  { id: 'skyblock', label: 'Скайблок', icon: 'island' },
  { id: 'pokemon', label: 'Покемоны', icon: 'pokeball' },
  { id: 'performance', label: 'Быстрый FPS', icon: 'bolt' },
  { id: 'other', label: 'Другое', icon: 'more' },
];

/** Загрузчики для фильтра каталога: свой значок и одна строка «что это». */
export const LOADERS: { id: Loader; icon: IconName; hint: string }[] = [
  { id: 'Forge', icon: 'forge', hint: 'Больше всего сборок до 1.20' },
  { id: 'NeoForge', icon: 'neoforge', hint: 'Наследник Forge, 1.20.2 и новее' },
  { id: 'Fabric', icon: 'fabric', hint: 'Лёгкий, быстро выходит под новые версии' },
  { id: 'Quilt', icon: 'quilt', hint: 'Ответвление Fabric, ставит его моды' },
];

/** Версии, под которые больше всего сборок, — отдельной группой сверху списка. */
export const POPULAR_VERSIONS = ['1.21.1', '1.20.1', '1.19.2', '1.18.2', '1.16.5', '1.12.2', '1.7.10'];

/** Сравнить версии Minecraft по числам: 26.1.2 > 1.21.11 > 1.21.4 > 1.21. */
export function cmpVersion(a: string, b: string): number {
  const x = a.split(/[.-]/).map((n) => parseInt(n, 10) || 0);
  const y = b.split(/[.-]/).map((n) => parseInt(n, 10) || 0);
  for (let i = 0; i < Math.max(x.length, y.length); i++) {
    const d = (x[i] ?? 0) - (y[i] ?? 0);
    if (d) return d;
  }
  return 0;
}

/** Группы для выпадающего списка версий: «Популярные» (в порядке POPULAR_VERSIONS), затем все — новые сверху. */
export function groupVersions(list: readonly string[]): { label: string; items: string[] }[] {
  const uniq = [...new Set(list)];
  const popular = POPULAR_VERSIONS.filter((v) => uniq.includes(v));
  const all = uniq.slice().sort((a, b) => cmpVersion(b, a));
  return [
    ...(popular.length ? [{ label: 'Популярные', items: popular }] : []),
    ...(all.length ? [{ label: 'Все версии · новые сверху', items: all }] : []),
  ];
}

export const SORTS: { id: Sort; label: string }[] = [
  { id: 'popular', label: 'Популярные' },
  { id: 'fit', label: 'Под мой ПК' },
  { id: 'new', label: 'Обновлённые' },
  { id: 'name', label: 'По названию' },
];

export const emptyFilters = (): CatalogFilters => ({
  genres: [],
  version: null,
  loader: null,
  fitsMyPc: false,
  withFriends: false,
});

export function activeCount(f: CatalogFilters): number {
  return f.genres.length + (f.version ? 1 : 0) + (f.loader ? 1 : 0) + (f.fitsMyPc ? 1 : 0) + (f.withFriends ? 1 : 0);
}

/** Сколько памяти нужно сборке (как ядро: catalog need_mb). minRamMb — значение ядра или автора, оно важнее. */
export function neededRamMb(p: Pick<PackSummary, 'minRamMb' | 'modCount'> & Partial<Pick<PackSummary, 'loader' | 'version' | 'genres'>>): number {
  if (p.minRamMb) return p.minRamMb;
  return needMb(p.modCount, p.loader ?? null, p.version ?? null, p.genres ?? []);
}

/**
 * «Потянет мой ПК»: зелёный — памяти с запасом (игра + 3 ГБ системе) и ≥ 6 потоков,
 * жёлтый — впритык, красный — не хватает. Без данных о ПК — unknown.
 */
export function fitFor(p: Pick<PackSummary, 'minRamMb' | 'modCount'> & { fit?: Fit }, sys: SystemInfo | null): Fit {
  if (p.fit) return p.fit;
  if (!sys || !sys.ramMb) return 'unknown';
  const need = neededRamMb(p);
  const free = sys.ramMb - 3072;
  if (free >= need && sys.cpuThreads >= 6) return 'good';
  if (sys.ramMb - 2048 >= need) return 'maybe';
  return 'bad';
}

export const FIT_LABEL: Record<Fit, string> = {
  good: 'Потянет',
  maybe: 'Впритык',
  bad: 'Тяжело',
  unknown: 'ПК не проверен',
};

function norm(s: string): string {
  return s.toLowerCase().replace(/ё/g, 'е');
}

export function matches(p: PackSummary, q: CatalogQuery, sys: SystemInfo | null): boolean {
  const f = q.filters;
  if (f.genres.length && !f.genres.some((g) => p.genres.includes(g))) return false;
  if (f.version && !p.versions.includes(f.version)) return false;
  if (f.loader && p.loader !== f.loader) return false;
  if (f.withFriends && p.friendsPlaying.length === 0) return false;
  if (f.fitsMyPc && fitFor(p, sys) === 'bad') return false;
  const t = norm(q.text.trim());
  if (t) {
    const hay = norm(`${p.name} ${p.phrase} ${p.author}`);
    if (!t.split(/\s+/).every((w) => hay.includes(w))) return false;
  }
  return true;
}

const FIT_RANK: Record<Fit, number> = { good: 0, maybe: 1, unknown: 2, bad: 3 };

export function sortPacks(list: PackSummary[], sort: Sort, sys: SystemInfo | null): PackSummary[] {
  const out = list.slice();
  switch (sort) {
    case 'name':
      out.sort((a, b) => a.name.localeCompare(b.name, 'ru'));
      break;
    case 'fit':
      out.sort((a, b) => FIT_RANK[fitFor(a, sys)] - FIT_RANK[fitFor(b, sys)] || (b.installable ? 1 : 0) - (a.installable ? 1 : 0) || (b.downloads ?? 0) - (a.downloads ?? 0));
      break;
    case 'new':
      out.sort((a, b) => (b.installable ? 1 : 0) - (a.installable ? 1 : 0) || (b.downloads ?? 0) - (a.downloads ?? 0));
      break;
    default:
      // «Популярные»: сначала сборки VORDA (ставятся в один клик), затем по загрузкам
      out.sort((a, b) => (b.installable ? 1 : 0) - (a.installable ? 1 : 0) || (b.downloads ?? 0) - (a.downloads ?? 0));
  }
  return out;
}

export function queryCatalog(all: PackSummary[], q: CatalogQuery, sys: SystemInfo | null) {
  const filtered = sortPacks(
    all.filter((p) => matches(p, q, sys)),
    q.sort,
    sys,
  );
  return { items: filtered.slice(q.offset, q.offset + q.limit), total: filtered.length, offset: q.offset };
}
