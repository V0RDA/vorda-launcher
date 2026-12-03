// Лента друзей (правая колонка «Друзей», 04.12): ленивые страницы по 15, фильтр, реакции сразу (откат при ошибке).
// Живёт между заходами на страницу: вернулся в «Друзья» в течение минуты — лента та же, без нового запроса.
import { call, type FeedItem, type FeedKind, type FeedReaction } from '../bridge';

export type FeedFilter = FeedKind | 'all';
const PAGE = 15;
/** Больше — не держим: старые выпадают (DOM ленты не растёт бесконечно) */
const MAX_ITEMS = 240;
const FRESH_MS = 60_000;

class FeedState {
  items = $state.raw<FeedItem[]>([]);
  filter = $state<FeedFilter>('all');
  loading = $state(false);
  done = $state(false);
  error = $state<string | null>(null);
  #next: string | null = null;
  #at = 0;
  #gen = 0;

  /** Первая страница (или ничего, если лента свежая) */
  async open() {
    if (this.items.length && Date.now() - this.#at < FRESH_MS) return;
    await this.reload();
  }
  async reload() {
    this.#next = null;
    this.done = false;
    this.error = null;
    this.items = [];
    await this.more();
  }
  setFilter(f: FeedFilter) {
    if (f === this.filter) return;
    this.filter = f;
    void this.reload();
  }
  /** Следующая страница: зовёт полоска-наблюдатель в конце ленты */
  async more() {
    if (this.loading || this.done) return;
    const gen = ++this.#gen;
    this.loading = true;
    try {
      const page = await call('friends_feed', { before: this.#next, kind: this.filter, limit: PAGE });
      if (gen !== this.#gen) return;
      const have = new Set(this.items.map((x) => x.id));
      this.items = [...this.items, ...page.items.filter((x) => !have.has(x.id))].slice(0, MAX_ITEMS);
      this.#next = page.next;
      this.done = !page.next || this.items.length >= MAX_ITEMS;
      this.#at = Date.now();
    } catch (e) {
      if (gen === this.#gen) this.error = (e as Error)?.message || 'Лента сейчас недоступна.';
    } finally {
      if (gen === this.#gen) this.loading = false;
    }
  }
  /** Реакция: сразу на экране, потом сайт; ошибка — вернуть как было */
  async react(id: string, kind: FeedReaction) {
    const it = this.items.find((x) => x.id === id);
    if (!it) return;
    const on = !it.mine.includes(kind);
    const before = { reactions: it.reactions, mine: it.mine };
    this.#patch(id, { reactions: { ...it.reactions, [kind]: Math.max(0, (it.reactions[kind] ?? 0) + (on ? 1 : -1)) }, mine: on ? [...it.mine, kind] : it.mine.filter((k) => k !== kind) });
    try {
      this.#patch(id, await call('feed_react', { id, kind, on }));
    } catch {
      this.#patch(id, before);
    }
  }
  #patch(id: string, p: Pick<FeedItem, 'reactions' | 'mine'>) {
    this.items = this.items.map((x) => (x.id === id ? { ...x, ...p } : x));
  }
}

export const feed = new FeedState();
