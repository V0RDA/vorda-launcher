// Студия: quests — вызовы ядра (src-tauri/src/studio_quests.rs: studio_quests_*), в браузерном превью — мок (mock.ts).
// Общие файлы моста не трогаем: вызовы модуля живут здесь, как у world и publish.
import { isTauri } from '$lib/bridge';
import { createMock } from './mock';
import type { AdvModel, AdvSaveResult, Book, Chapter, DraftOptions, ItemPage, LoadResult, Registry, SaveResult } from './types';

type Invoke = <T>(cmd: string, args?: Record<string, unknown>) => Promise<T>;
let invokeP: Promise<Invoke> | null = null;
const invoke: Invoke = async (cmd, args) => {
  invokeP ??= import('@tauri-apps/api/core').then((m) => m.invoke as Invoke);
  try {
    return await (await invokeP)(cmd, args);
  } catch (e) {
    const text = typeof e === 'string' ? e : e instanceof Error ? e.message : 'Что-то пошло не так.';
    throw new Error(/^unknown command/.test(text) ? 'Этого ещё нет в твоей версии лаунчера.' : text);
  }
};

const tauri = {
  load: (slug: string, lang: string | null = null) => invoke<LoadResult>('studio_quests_load', { slug, lang }),
  save: (slug: string, model: Book) => invoke<SaveResult>('studio_quests_save', { slug, model }),
  create: (slug: string) => invoke<void>('studio_quests_create', { slug }),
  undo: (slug: string) => invoke<string[]>('studio_quests_undo', { slug }),
  items: (slug: string, text: string, filter = '', offset = 0, limit = 60) => invoke<ItemPage>('studio_quests_items', { slug, text, filter, offset, limit }),
  icons: (slug: string, ids: string[]) => invoke<Record<string, string>>('studio_quests_icons', { slug, ids }),
  names: (slug: string, ids: string[]) => invoke<Record<string, string>>('studio_quests_names', { slug, ids }),
  draft: (slug: string, o: DraftOptions) => invoke<Chapter>('studio_quests_draft', { slug, namespace: o.namespace, title: o.title, size: o.size, rewards: o.rewards, russian: o.russian }),
  advSave: (slug: string, model: AdvModel, target: string) => invoke<AdvSaveResult>('studio_quests_adv_save', { slug, model, target }),
  registry: (slug: string) => invoke<Registry>('studio_quests_registry', { slug }),
  /** Своя картинка PNG → текстура `vorda_studio:textures/studio/….png` в сборке.
   *  kind: icon — квадрат 16–512; image — картинка на холсте главы (любая форма); tile — плитка фона книги;
   *  font — свой шрифт TTF/OTF (≤2 МБ) → `vorda_studio:<имя>` (ответ: font вместо texture). */
  iconPut: (slug: string, title: string, png: Uint8Array, kind: 'icon' | 'image' | 'tile' | 'font' = 'icon') =>
    invoke<{ texture?: string; font?: string; place: string }>('studio_quests_icon_put', { slug, title, png: Array.from(png), kind }),
};

export type QuestsApi = typeof tauri;

let mock: ReturnType<typeof createMock> | null = null;
export const api: QuestsApi = isTauri ? tauri : ((mock ??= createMock()) as unknown as QuestsApi);

// Иконки предметов: общий кэш на панель, просим пачками (ядро отдаёт до 120 за раз)
const cache = new Map<string, string | null>();
/** Иконки, которые ещё грузятся (показываем пустую клетку слота) */
const pending = new Set<string>();
let queue = new Set<string>();
let timer: ReturnType<typeof setTimeout> | null = null;
const waiters = new Set<() => void>();

export function iconOf(id: string): string | null | undefined {
  const k = id.replace(/^#/, '');
  return pending.has(k) ? undefined : cache.get(k);
}

/** Текстура из сборки для холста (картинка главы, фигура FTB, фон темы): `ns:item/x` или `ns:textures/x.png`. */
export const texId = (path: string) => `tex:${path}`;

/** Своя картинка только что записана — сбросить её из кэша, чтобы перечитать. */
export function forgetIcon(id: string): void {
  cache.delete(id);
}

/** Попросить иконки; `done` вызывается, когда пачка пришла */
export function wantIcons(slug: string, ids: Iterable<string>, done: () => void): void {
  let any = false;
  for (const raw of ids) {
    const id = raw.replace(/^#/, '');
    if (!cache.has(id) && /^(tex:|assets?:)?[a-z0-9_.-]+:[a-z0-9_./-]+$/.test(id)) {
      queue.add(id);
      pending.add(id);
      any = true;
    } else if (pending.has(id)) {
      any = true;
    }
  }
  if (!any) return;
  waiters.add(done);
  schedule(slug);
}

function schedule(slug: string): void {
  timer ??= setTimeout(() => void flush(slug), 30);
}

async function flush(slug: string): Promise<void> {
  timer = null;
  const batch = [...queue].slice(0, 120);
  queue = new Set([...queue].slice(120));
  for (const id of batch) cache.set(id, null);
  try {
    const got = await api.icons(slug, batch);
    for (const [k, v] of Object.entries(got)) cache.set(k, v);
  } catch {
    /* без иконок — пустые клетки */
  }
  for (const id of batch) pending.delete(id);
  const ws = [...waiters];
  waiters.clear();
  ws.forEach((w) => w());
  if (queue.size) schedule(slug);
}
