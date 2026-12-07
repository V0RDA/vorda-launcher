// Облачные миры VORDA+ (docs/features/cloud-worlds.md): состояние для страницы сборки и автосохранение после игры.
// Ядро — src-tauri/src/cloud_world.rs (команды cloud_world_*), сайт — site/lib/cloud/worlds.mjs (ручки worlds/*).
// Мост общий с Музеем (museumBackend): сырые команды ядра и vorda_api, без правок типизированного моста.
import { museumBackend as B } from '../museum/api';
import { toasts } from '../state/toasts.svelte';
import { on, type GameState } from '../bridge';

export interface VersionView {
  id: string;
  state: 'open' | 'ready';
  createdAt: string;
  readyAt: string | null;
  device: { id: string | null; name: string | null };
  files: number;
  rawBytes: number;
  storedBytes: number;
  newBytes: number;
  pinned: boolean;
  keptUntil: string | null;
  note: string | null;
  head: boolean;
  digest: string | null;
}
export interface CloudWorld {
  id: string;
  kind: 'cloud' | 'showcase';
  key: string;
  name: string;
  pack: { id: string; name: string | null } | null;
  updatedAt: string;
  versions: number;
  head: VersionView | null;
}
export interface Overview {
  plus: { active: boolean; endsAt: string | null; graceUntil: string | null };
  quota: { used: number; limit: number; keep: number };
  worlds: CloudWorld[];
  hidden: number;
  offer: { title: string; text: string } | null;
}
export interface LocalWorld {
  folder: string;
  enabled: boolean;
  base: string | null;
  syncedAt: string | null;
  busy: boolean;
}
export type Outcome =
  | { result: 'upToDate'; version: VersionView }
  | { result: 'uploaded'; version: VersionView; sentBytes: number }
  | { result: 'cloudNewer'; cloud: VersionView }
  | { result: 'conflict'; cloud: VersionView; mine: { files: number; rawBytes: number; base: string | null; baseAt: string | null } }
  | { result: 'busy'; message: string }
  | { result: 'needPlus'; message: string }
  | { result: 'quota'; message: string; used: number; limit: number; need: number };
export interface Progress {
  slug: string;
  world: string;
  stage: string;
  doneBytes: number;
  totalBytes: number;
}

const isTauri = typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;

export const bytes = (n: number) =>
  n >= 1e9 ? (n / 1e9).toFixed(1).replace('.', ',') + ' ГБ' : n >= 1e6 ? Math.round(n / 1e6) + ' МБ' : Math.max(1, Math.round(n / 1e3)) + ' КБ';

export const cloudApi = {
  overview: async () => (await B()).api<Overview>('GET', 'worlds'),
  world: async (id: string) => (await B()).api<CloudWorld & { history: VersionView[] }>('GET', 'worlds/' + id),
  pin: async (version: string, pinned: boolean) => (await B()).api<{ ok: true }>('PUT', 'worlds/versions/' + version, { pinned }),
  drop: async (version: string) => (await B()).api<{ ok: true }>('DELETE', 'worlds/versions/' + version, {}),
  local: async (slug: string) => (await B()).call<LocalWorld[]>('cloud_world_local', { slug }),
  sync: async (slug: string, world: string, opts: { resolve?: 'mine'; kind?: 'showcase' } = {}) =>
    (await B()).call<Outcome>('cloud_world_sync', { slug, world, resolve: opts.resolve ?? null, kind: opts.kind ?? null }),
  restore: async (slug: string, world: string, version: string, asNew: string | null) =>
    (await B()).call<string>('cloud_world_restore', { slug, world, version, asNew }),
};

/** Ключ мира в облаке — как в ядре: «<сборка>/<папка мира>». */
export const keyOf = (slug: string, folder: string) => `${slug}/${folder}`;

class CloudState {
  overview = $state<Overview | null>(null);
  local = $state<Record<string, LocalWorld[]>>({});
  /** «slug/world» → ход загрузки */
  progress = $state<Record<string, Progress>>({});
  /** «slug/world» → итог, который ждёт решения игрока (конфликт, облако новее, место кончилось) */
  pending = $state<Record<string, Outcome>>({});
  error = $state('');
  #started = false;
  #running = new Set<string>();

  async start() {
    if (this.#started || !isTauri) return;
    this.#started = true;
    const { listen } = await import('@tauri-apps/api/event');
    void listen<Progress>('vorda:cloud', (e) => {
      const p = e.payload;
      this.progress = { ...this.progress, [keyOf(p.slug, p.world)]: p };
    });
    // Автосохранение: игра сборки закрылась — миры с включённым облаком уходят в облако сами (ядро ждёт, пока
    // игра отпустит session.lock, и шлёт только изменившиеся части).
    let last: GameState = { state: 'idle' };
    void on('game-state', (g) => {
      if (last.state === 'running' && g.state !== 'running') void this.afterGame(last.slug);
      last = g;
    });
  }

  async refresh(slug?: string) {
    try {
      this.overview = await cloudApi.overview();
      if (slug) this.local = { ...this.local, [slug]: await cloudApi.local(slug) };
      this.error = '';
    } catch (e) {
      this.error = e instanceof Error ? e.message : String(e);
    }
  }

  cloudOf(slug: string, folder: string) {
    return this.overview?.worlds.find((w) => w.key === keyOf(slug, folder)) ?? null;
  }

  async afterGame(slug: string) {
    const list = await cloudApi.local(slug).catch(() => [] as LocalWorld[]);
    for (const w of list.filter((x) => x.enabled)) await this.sync(slug, w.folder, { quiet: true });
  }

  /** Сохранить мир в облако. quiet — автосохранение: тост только если нужно решение игрока. */
  async sync(slug: string, folder: string, opts: { resolve?: 'mine'; quiet?: boolean } = {}): Promise<Outcome | null> {
    const key = keyOf(slug, folder);
    if (this.#running.has(key)) return null;
    this.#running.add(key);
    try {
      const r = await cloudApi.sync(slug, folder, { resolve: opts.resolve });
      const { [key]: _, ...rest } = this.pending;
      this.pending = r.result === 'conflict' || r.result === 'cloudNewer' || r.result === 'quota' ? { ...rest, [key]: r } : rest;
      if (r.result === 'uploaded' && !opts.quiet) toasts.ok('Мир в облаке', `«${folder}»: отправлено ${bytes(r.sentBytes)} — остальное уже было там.`);
      if (r.result === 'conflict') toasts.show({ title: `«${folder}»: две разные версии`, text: 'Мир меняли на другом ПК. Выбери, какую оставить — ничего не потеряется.', icon: 'cloud' });
      if (r.result === 'quota') toasts.error('Место в облаке кончилось', r.message);
      if ((r.result === 'busy' || r.result === 'needPlus') && !opts.quiet) toasts.show({ title: 'Облако', text: r.message, icon: 'cloud' });
      await this.refresh(slug);
      return r;
    } catch (e) {
      if (!opts.quiet) toasts.error('Облако', e instanceof Error ? e.message : String(e));
      return null;
    } finally {
      this.#running.delete(key);
      const { [key]: _, ...rest } = this.progress;
      this.progress = rest;
    }
  }

  async restore(slug: string, folder: string, version: string, asNew: string | null) {
    const name = await cloudApi.restore(slug, folder, version, asNew);
    toasts.ok(asNew ? 'Копия — новым миром' : 'Мир возвращён', asNew ? `«${name}» рядом с прежним.` : `«${name}» как в выбранной копии. Прежний — в Машине времени.`);
    const { [keyOf(slug, folder)]: _, ...rest } = this.pending;
    this.pending = rest;
    await this.refresh(slug);
    return name;
  }
}

export const cloud = new CloudState();
