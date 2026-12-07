// Студия: recipes — общее состояние панели: обзор сборки, черновик правок, названия и иконки предметов.
import { getContext, setContext } from 'svelte';
import { api } from './api';
import { normalize } from './logic';
import type { DraftReport, Overview, Page, Progress, Query, Spec } from './types';

/** Как часто спрашивать ядро о ходе чтения сборки: первые 2 с чаще (повторное открытие — доли секунды) */
export const POLL_MS = 350;
const POLL_FAST_MS = 150;

const KEY = Symbol('studio-recipes');

export class RecipesCtx {
  slug: string;
  o = $state<Overview | null>(null);
  spec = $state<Spec>(normalize(null));
  report = $state<DraftReport | null>(null);
  names = $state<Record<string, string>>({});
  /** Русские названия не-предметов: `loot:…`, `entity:…`, `feature:…`, `dimension:…`, `profession:…` */
  titles = $state<Record<string, string>>({});
  icons = $state<Record<string, string>>({});
  /** Иконки, которых правда нет (ядро ответило без них) — тогда буква */
  missing = $state<Record<string, true>>({});
  saving = $state(false);
  /** Сборка ещё читается — ход чтения (null — прочитана) */
  progress = $state<Progress | null>(null);
  /** Меняется, когда данных стало больше (частичный список пополнился, сборка дочитана): вкладки спрашивают заново */
  rev = $state(0);
  private alive = true;
  /** Автор правил черновик, пока читалась сборка: черновик с диска его правки не затирает */
  private touched = false;
  private asked = new Set<string>();
  private urgent: string[] = [];
  private later: string[] = [];
  private running = 0;
  private kickT: ReturnType<typeof setTimeout> | null = null;
  private seen: IntersectionObserver | null = null;
  private watched = new Map<Element, string>();
  private timer: ReturnType<typeof setTimeout> | null = null;

  constructor(slug: string) {
    this.slug = slug;
  }

  /** Обзор сборки. Пока ядро читает моды — спрашиваем снова, показывая ход и уже прочитанное. true — ждали чтения. */
  async load(): Promise<boolean> {
    this.alive = true;
    this.touched = false;
    let waited = false;
    let seen = '';
    const started = Date.now();
    for (;;) {
      const o = await api.overview(this.slug);
      if (!this.alive) return waited;
      this.names = { ...this.names, ...o.names };
      if (!o.loading) {
        this.o = o;
        this.progress = null;
        if (!this.touched) this.spec = normalize(o.draft);
        this.rev++;
        break;
      }
      waited = true;
      if (!this.o || this.o.loading) this.o = o; // до конца чтения — частичные числа; прочитанное ранее не затираем
      this.progress = o.loading;
      if (!this.touched) this.spec = normalize(o.draft);
      // частичный список пополнился — вкладки перечитают
      const mark = o.loading.partial ? `${o.counts.recipes}:${o.counts.items}` : '';
      if (mark !== seen) {
        seen = mark;
        if (mark) this.rev++;
      }
      await new Promise((r) => setTimeout(r, Date.now() - started < 2000 ? POLL_FAST_MS : POLL_MS));
      if (!this.alive) return waited;
    }
    await this.plan();
    return waited;
  }

  /** Автор ушёл из «Рецептов»: перестать спрашивать и остановить чтение (прочитанное останется в кэше на диске). */
  stop() {
    this.alive = false;
    if (this.progress) void api.query(this.slug, { what: 'stop' }).catch(() => {});
    this.seen?.disconnect();
  }

  /** Любая правка черновика: сразу в интерфейс, в ядро — с задержкой (черновик сохраняется на диск). */
  set(next: Spec) {
    this.spec = next;
    this.touched = true;
    if (this.timer) clearTimeout(this.timer);
    this.timer = setTimeout(() => void this.plan(), 350);
  }

  async plan() {
    this.saving = true;
    try {
      this.report = await api.draft(this.slug, $state.snapshot(this.spec) as Spec);
      this.need(this.report.changes.map((c) => c.icon ?? '').filter(Boolean));
    } catch (e) {
      this.report = { changes: [], conflicts: [], warnings: [], error: (e as Error).message, target: '', files: [] };
    } finally {
      this.saving = false;
    }
  }

  async query<T>(q: Query): Promise<Page<T>> {
    const p = await api.query<T>(this.slug, q);
    this.names = { ...this.names, ...p.names };
    if (p.titles) this.titles = { ...this.titles, ...p.titles };
    this.need(Object.keys(p.names));
    return p;
  }

  /** Иконка на экране — в первую очередь (пачкой с другими видимыми). */
  want(id: string) {
    if (!id) return;
    if (this.asked.has(id)) {
      const i = this.later.indexOf(id);
      if (i < 0) return;
      this.later.splice(i, 1); // ещё не спрашивали — поднять наверх
    }
    this.asked.add(id);
    this.urgent.push(id);
    this.kick();
  }

  /** Иконки, которые скоро понадобятся (строки ниже, всплывающие подсказки) — в фоне, после видимых. */
  need(ids: string[]) {
    for (const id of ids) {
      if (!id || this.asked.has(id)) continue;
      this.asked.add(id);
      this.later.push(id);
    }
    this.kick();
  }

  /** Следить, когда значок появится на экране (один наблюдатель на панель). */
  watch(el: Element, id: string): () => void {
    if (typeof IntersectionObserver === 'undefined') {
      this.want(id);
      return () => {};
    }
    this.seen ??= new IntersectionObserver(
      (list) => {
        for (const e of list) {
          if (!e.isIntersecting) continue;
          const id = this.watched.get(e.target);
          this.seen?.unobserve(e.target);
          this.watched.delete(e.target);
          if (id) this.want(id);
        }
      },
      { rootMargin: '160px' },
    );
    this.watched.set(el, id);
    this.seen.observe(el);
    return () => {
      this.seen?.unobserve(el);
      this.watched.delete(el);
    };
  }

  private kick() {
    if (this.kickT) return;
    this.kickT = setTimeout(() => {
      this.kickT = null;
      this.pump();
    }, 16);
  }

  /** Две пачки одновременно: видимые — по 200, фоновые — по 400. */
  private pump() {
    while (this.running < 2 && (this.urgent.length || this.later.length)) {
      const batch = this.urgent.length ? this.urgent.splice(0, 200) : this.later.splice(0, 400);
      this.running++;
      api
        .icons(this.slug, batch)
        .then((got) => {
          for (const id of batch) {
            const v = got[id];
            if (v) this.icons[id] = v;
            else this.missing[id] = true;
          }
        })
        .catch(() => {
          for (const id of batch) this.missing[id] = true;
        })
        .finally(() => {
          this.running--;
          this.pump();
        });
    }
  }

  name(id: string): string {
    if (id.startsWith('#')) return this.names[id] ?? `любой ${id.slice(1)}`;
    return this.names[id] ?? pretty(id);
  }

  /** Русское название не-предмета: вид — loot | entity | feature | dimension | profession. */
  title(kind: string, id: string): string {
    return this.titles[`${kind}:${id}`] ?? pretty(id);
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
