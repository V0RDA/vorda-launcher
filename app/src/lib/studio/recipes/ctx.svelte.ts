// Студия: recipes — общее состояние панели: обзор сборки, черновик правок, названия и иконки предметов.
import { getContext, setContext } from 'svelte';
import { duoLock, duoRev, duoRole, duoSaved } from '$lib/studio/duo/hook';
import { api } from './api';
import { normalize, rebase } from './logic';
import type { DraftReport, Overview, Page, Progress, Query, Spec, StatSnap } from './types';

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
  /** Сборка прочитана и уже на экране, а конфликты и одинаковые материалы ещё считаются в фоне */
  analyzing = $state(false);
  /** Меняется, когда данных стало больше (частичный список пополнился, сборка дочитана): вкладки спрашивают заново */
  rev = $state(0);
  /** «Студия вдвоём»: я гость — «Применить в игре», откат и «куда писать» у хозяина */
  guest = $state(false);
  /** «Характеристики»: снимок чисел из игры (агент VORDA Balance) — состояние; null — ещё не спрашивали */
  snap = $state<StatSnap | null>(null);
  private snapT: ReturnType<typeof setTimeout> | null = null;
  private alive = true;
  /** Черновик, каким он на диске (после загрузки или своего сохранения) — база для слияния с правкой друга */
  private base = '';
  /** Есть своя правка, ещё не сохранённая: после сохранения — отдать «Студии вдвоём» */
  private mine = false;
  /** Автор правил черновик, пока читалась сборка: черновик с диска его правки не затирает */
  private touched = false;
  private asked = new Set<string>();
  private urgent: string[] = [];
  private later: string[] = [];
  private running = 0;
  /** Пачки, которые ядро не отдало (ошибка вызова) — один повтор, потом «иконки нет» */
  private retried = new Set<string>();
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
    this.mine = false;
    this.guest = duoRole(this.slug) === 'guest';
    let waited = false;
    let seen = '';
    let shown = 0;
    const started = Date.now();
    for (;;) {
      this.duoSeen = duoRev(this.slug, 'recipes');
      const o = await api.overview(this.slug);
      if (!this.alive) return waited;
      this.names = { ...this.names, ...o.names };
      if (!o.loading) {
        this.o = o;
        this.progress = null;
        this.analyzing = !!o.analyzing;
        if (!this.touched) this.spec = normalize(o.draft);
        this.base = JSON.stringify(normalize(o.draft));
        if (!shown) {
          shown = Date.now();
          this.rev++;
        }
        // рецепты уже на экране, конфликты досчитываются в фоне — черновик отдаём ядру после них (иначе
        // ядро посчитало бы их второй раз); долго ждали конфликтов — вкладку не переключаем
        if (!o.analyzing) break;
        if (Date.now() - shown > 1500) waited = true;
        await new Promise((r) => setTimeout(r, POLL_MS));
        if (!this.alive) return waited;
        continue;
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

  /** «Студия вдвоём»: правка друга уже записана в черновик на диске — перечитать. Своя неотправленная правка
   *  не теряется: сливается с его по полям и элементам и уходит следом. */
  async duoReload() {
    this.guest = duoRole(this.slug) === 'guest';
    this.duoSeen = duoRev(this.slug, 'recipes');
    const o = await api.overview(this.slug);
    if (!this.alive) return;
    this.names = { ...this.names, ...o.names };
    if (!o.loading) this.o = o;
    const theirs = normalize(o.draft);
    const base = this.base ? normalize(JSON.parse(this.base)) : theirs;
    const pending = this.mine || this.timer !== null;
    this.spec = pending ? rebase(base, $state.snapshot(this.spec) as Spec, theirs) : theirs;
    this.base = JSON.stringify(theirs);
    this.mine = pending && JSON.stringify(this.spec) !== this.base;
    if (this.timer) clearTimeout(this.timer);
    this.timer = null;
    await this.plan();
  }

  /** Автор ушёл из «Рецептов»: перестать спрашивать и остановить чтение (прочитанное останется в кэше на диске). */
  stop() {
    this.alive = false;
    if (this.snapT) clearTimeout(this.snapT);
    if (this.progress) void api.query(this.slug, { what: 'stop' }).catch(() => {});
    this.seen?.disconnect();
  }

  /** Любая правка черновика: сразу в интерфейс, в ядро — с задержкой (черновик сохраняется на диск). */
  set(next: Spec) {
    this.spec = next;
    this.touched = true;
    this.mine = true;
    if (this.timer) clearTimeout(this.timer);
    this.timer = setTimeout(() => {
      this.timer = null;
      void this.plan();
    }, 350);
  }

  /** «Студия вдвоём»: сколько записей друга в черновик я уже перечитал (duoRev). */
  private duoSeen = 0;

  async plan() {
    this.saving = true;
    const sent = $state.snapshot(this.spec) as Spec;
    const mine = this.mine;
    this.mine = false;
    try {
      // черновик пишем по очереди с правками друга; если друг записал его после моего перечитывания — свою копию
      // не пишем (затёрла бы его правку): duoReload сольёт обе и запишет (тест на двух профилях, 08.12)
      const report = await duoLock(this.slug, 'recipes', async () => (duoRev(this.slug, 'recipes') === this.duoSeen ? api.draft(this.slug, sent) : null));
      if (!report) {
        this.mine ||= mine;
        return;
      }
      this.report = report;
      this.base = JSON.stringify(sent);
      if (mine) duoSaved(this.slug, 'recipes');
      this.need(this.report.changes.map((c) => c.icon ?? '').filter(Boolean));
    } catch (e) {
      this.mine ||= mine;
      this.report = { changes: [], conflicts: [], warnings: [], error: (e as Error).message, target: '', files: [] };
    } finally {
      this.saving = false;
    }
  }

  /**
   * Снимок агента: состояние, а с run — запуск (≈15–20 с, сборка поднимается сервером без мира). Пока идёт — спрашиваем
   * снова; закончился — rev++, вкладки перечитывают числа. После «Применить» это и есть проверка: игра читает новые числа.
   */
  async snapStatus(run = false) {
    if (this.snapT) clearTimeout(this.snapT);
    this.snapT = null;
    const was = this.snap?.state;
    try {
      const p = await api.query<StatSnap>(this.slug, { what: 'statsnap', text: run ? 'run' : '' });
      this.snap = p.rows[0] ?? null;
    } catch (e) {
      this.snap = { state: 'error', error: (e as Error).message };
    }
    if (this.snap?.state === 'running') {
      if (this.alive) this.snapT = setTimeout(() => void this.snapStatus(), 700);
    } else if (was === 'running') {
      this.rev++;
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
          // ошибка вызова (сборка ещё читается, сбой) — не «иконки нет»: один повтор чуть позже
          const again = batch.filter((id) => !this.retried.has(id));
          for (const id of batch) if (this.retried.has(id)) this.missing[id] = true;
          if (again.length) {
            for (const id of again) this.retried.add(id);
            setTimeout(() => {
              this.later.push(...again);
              this.kick();
            }, 1500);
          }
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
