// Студия: recipes — общее состояние панели: обзор сборки, черновик правок, названия и иконки предметов.
import { getContext, setContext } from 'svelte';
import { api } from './api';
import { normalize } from './logic';
import type { DraftReport, Overview, Page, Query, Spec } from './types';

const KEY = Symbol('studio-recipes');

export class RecipesCtx {
  slug: string;
  o = $state<Overview | null>(null);
  spec = $state<Spec>(normalize(null));
  report = $state<DraftReport | null>(null);
  names = $state<Record<string, string>>({});
  icons = $state<Record<string, string>>({});
  saving = $state(false);
  private asked = new Set<string>();
  private timer: ReturnType<typeof setTimeout> | null = null;

  constructor(slug: string) {
    this.slug = slug;
  }

  async load() {
    const o = await api.overview(this.slug);
    this.o = o;
    this.spec = normalize(o.draft);
    this.names = { ...this.names, ...o.names };
    await this.plan();
  }

  /** Любая правка черновика: сразу в интерфейс, в ядро — с задержкой (черновик сохраняется на диск). */
  set(next: Spec) {
    this.spec = next;
    if (this.timer) clearTimeout(this.timer);
    this.timer = setTimeout(() => void this.plan(), 350);
  }

  async plan() {
    this.saving = true;
    try {
      this.report = await api.draft(this.slug, $state.snapshot(this.spec) as Spec);
      void this.need(this.report.changes.map((c) => c.icon ?? '').filter(Boolean));
    } catch (e) {
      this.report = { changes: [], conflicts: [], warnings: [], error: (e as Error).message, target: '', files: [] };
    } finally {
      this.saving = false;
    }
  }

  async query<T>(q: Query): Promise<Page<T>> {
    const p = await api.query<T>(this.slug, q);
    this.names = { ...this.names, ...p.names };
    void this.need(Object.keys(p.names));
    return p;
  }

  /** Подгрузить иконки предметов, которых ещё не спрашивали. */
  async need(ids: string[]) {
    const fresh = [...new Set(ids)].filter((i) => i && !i.startsWith('#') && !this.asked.has(i)).slice(0, 120);
    if (!fresh.length) return;
    fresh.forEach((i) => this.asked.add(i));
    try {
      const got = await api.icons(this.slug, fresh);
      if (Object.keys(got).length) this.icons = { ...this.icons, ...got };
    } catch {
      /* без иконок — буквы */
    }
  }

  name(id: string): string {
    if (id.startsWith('#')) return `любой ${id.slice(1)}`;
    return this.names[id] ?? pretty(id);
  }
}

function pretty(id: string): string {
  const p = (id.split(':')[1] ?? id).split('/').pop() ?? id;
  const s = p.replace(/_/g, ' ');
  return s.charAt(0).toUpperCase() + s.slice(1);
}

export function provide(c: RecipesCtx) {
  setContext(KEY, c);
  return c;
}

export function useCtx(): RecipesCtx {
  return getContext<RecipesCtx>(KEY);
}
