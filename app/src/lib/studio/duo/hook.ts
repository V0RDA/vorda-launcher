// Студия вдвоём: вставки для панелей модулей — по одной строке, без знания о сети и сессии.
//   onDuoChanged(slug, 'quests', reload)  — друг поменял, файлы уже записаны: перечитать документ;
//   duoSaved(slug, 'quests')              — я сохранил: отправить мои правки;
//   duoHere(slug, {m, scope, sel, cur})   — где я (глава, квест, курсор на холсте).
// Нет сессии — вызовы ничего не делают. Договор — docs/handoff/studio-duo.md.
import type { Here, ModuleId } from './types';

type Listener = (m: ModuleId) => void;
const listeners = new Map<string, Set<Listener>>();

interface Active {
  readonly role: 'host' | 'guest';
  saved(m: ModuleId): unknown;
  here(h: Here): void;
}
const active = new Map<string, Active>();

/** Сессия этой сборки появилась или закрылась (зовёт store.svelte.ts). */
export function setActive(slug: string, s: Active | null) {
  if (s) active.set(slug, s);
  else active.delete(slug);
}

export function emitChanged(slug: string, m: ModuleId) {
  for (const l of listeners.get(slug) ?? []) {
    try {
      l(m);
    } catch {
      /* панель упала на перечитывании — сессия живёт дальше */
    }
  }
}

/** Подписка панели: зовётся, когда правка друга уже записана в файлы сборки. Возвращает отписку. */
export function onDuoChanged(slug: string, m: ModuleId, reload: () => void): () => void {
  const l: Listener = (x) => {
    if (x === m) reload();
  };
  if (!listeners.has(slug)) listeners.set(slug, new Set());
  listeners.get(slug)!.add(l);
  return () => listeners.get(slug)?.delete(l);
}

const lockKey = (slug: string, m: ModuleId) => `${slug}/${m}`;
const locks = new Map<string, Promise<unknown>>();
const revs = new Map<string, number>();

/** Запись файла модуля по очереди: автосохранение панели и правки друга (ядро сливает их в тот же файл) не
 *  пишут одновременно — иначе запись панели со старой копией затирала правку друга (тест на двух профилях, 08.12).
 *  Без сессии — просто очередь записей панели. */
export function duoLock<T>(slug: string, m: ModuleId, job: () => Promise<T>): Promise<T> {
  const k = lockKey(slug, m);
  const next = (locks.get(k) ?? Promise.resolve()).then(job, job);
  locks.set(k, next.catch(() => undefined));
  return next;
}

/** Сколько раз правки друга записали модуль на диск. Панель запоминает его, когда перечитывает файл, и перед своей
 *  записью сверяет: изменился — значит, её копия старая, сначала перечитать (onDuoChanged уже в пути). */
export function duoRev(slug: string, m: ModuleId): number {
  return revs.get(lockKey(slug, m)) ?? 0;
}

/** Для сессии: правки друга записаны (вызывать внутри duoLock, до emitChanged). */
export function bumpRev(slug: string, m: ModuleId) {
  const k = lockKey(slug, m);
  revs.set(k, (revs.get(k) ?? 0) + 1);
}

export function duoSaved(slug: string, m: ModuleId) {
  void active.get(slug)?.saved(m);
}

export function duoHere(slug: string, h: Here) {
  active.get(slug)?.here(h);
}

export function duoActive(slug: string): boolean {
  return active.has(slug);
}

/** Кто я в Студии вдвоём этой сборки: 'guest' — прятать действия хозяина («Применить в игре», источник мира,
 *  куда писать рецепты, выпуск); 'host' или null (сессии нет) — всё как обычно. Не реактивно: читать при показе. */
export function duoRole(slug: string): 'host' | 'guest' | null {
  return active.get(slug)?.role ?? null;
}
