// Состояние каталога живёт дольше страницы: вернулся со страницы сборки — фильтры и прокрутка на месте.
import { call, type CatalogFilters, type PackSummary, type Sort } from '../bridge';
import { emptyFilters, GENRES, LOADERS, SORTS } from '../logic/filters';

export const PAGE = 48;

// Выбор фильтров и сортировки переживает перезапуск лаунчера (22.11, L3): только в этом окне, без ядра.
const KEY = 'vorda.catalog.v1';
type Saved = { filters: CatalogFilters; sort: Sort };

/** Прочитать сохранённый выбор; всё незнакомое (в т. ч. старый «RU-сборки») отбрасывается. */
export function readSaved(raw: string | null): Saved | null {
  try {
    const o = raw ? JSON.parse(raw) : null;
    if (!o || typeof o !== 'object') return null;
    const f = o.filters ?? {};
    const genres = Array.isArray(f.genres) ? f.genres.filter((g: unknown) => GENRES.some((x) => x.id === g)) : [];
    return {
      filters: {
        genres,
        version: typeof f.version === 'string' && f.version.length < 16 ? f.version : null,
        loader: LOADERS.some((l) => l.id === f.loader) ? f.loader : null,
        fitsMyPc: f.fitsMyPc === true,
        withFriends: f.withFriends === true,
      },
      sort: SORTS.some((x) => x.id === o.sort) ? o.sort : 'popular',
    };
  } catch {
    return null;
  }
}
function load(): Saved | null {
  try {
    return readSaved(localStorage.getItem(KEY));
  } catch {
    return null;
  }
}
const saved = load();

class CatalogState {
  text = $state('');
  filters = $state<CatalogFilters>(saved?.filters ?? emptyFilters());
  sort = $state<Sort>(saved?.sort ?? 'popular');
  view = $state<'grid' | 'list'>('grid');
  panel = $state(true);
  total = $state<number | null>(null);
  /** Разреженный массив: страницы по 48 подгружаются по мере прокрутки */
  items = $state.raw<(PackSummary | undefined)[]>([]);
  scrollTop = 0;
  versions = $state.raw<string[]>([]);
  error = $state<string | null>(null);
  #gen = 0;
  #pending = new Set<number>();

  /** Сбросить выдачу и загрузить первую страницу (после смены поиска/фильтров/сортировки). */
  async reload() {
    const gen = ++this.#gen;
    this.#pending.clear();
    this.error = null;
    try {
      const r = await call('catalog_query', { query: this.#q(0) });
      if (gen !== this.#gen) return;
      const arr: (PackSummary | undefined)[] = new Array(r.total);
      r.items.forEach((p, i) => (arr[i] = p));
      this.items = arr;
      this.total = r.total;
      this.scrollTop = 0;
    } catch (e) {
      if (gen === this.#gen) this.error = (e as Error).message;
    }
  }

  /** Догрузить страницы, покрывающие диапазон индексов. */
  ensure(from: number, to: number) {
    if (this.total === null) return;
    for (let p = Math.floor(from / PAGE); p <= Math.floor(Math.min(to, this.total - 1) / PAGE); p++) {
      if (this.items[p * PAGE] || this.#pending.has(p)) continue;
      this.#pending.add(p);
      const gen = this.#gen;
      void call('catalog_query', { query: this.#q(p * PAGE) }).then((r) => {
        this.#pending.delete(p);
        if (gen !== this.#gen) return;
        const arr = this.items.slice();
        r.items.forEach((it, i) => (arr[p * PAGE + i] = it));
        this.items = arr;
      });
    }
  }

  #q(offset: number) {
    return { text: this.text, filters: $state.snapshot(this.filters) as CatalogFilters, sort: this.sort, offset, limit: PAGE };
  }

  reset() {
    this.text = '';
    this.filters = emptyFilters();
    this.save();
    void this.reload();
  }

  /** Запомнить фильтры и сортировку до следующего запуска. */
  save() {
    try {
      localStorage.setItem(KEY, JSON.stringify({ filters: $state.snapshot(this.filters), sort: this.sort }));
    } catch {
      /* приватный режим / нет места — просто не запомним */
    }
  }
}

export const catalog = new CatalogState();
