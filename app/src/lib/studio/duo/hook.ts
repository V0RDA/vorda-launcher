// Студия вдвоём: вставки для панелей модулей — по одной строке, без знания о сети и сессии.
//   onDuoChanged(slug, 'quests', reload)  — друг поменял, файлы уже записаны: перечитать документ;
//   duoSaved(slug, 'quests')              — я сохранил: отправить мои правки;
//   duoHere(slug, {m, scope, sel, cur})   — где я (глава, квест, курсор на холсте).
// Нет сессии — вызовы ничего не делают. Договор — docs/handoff/studio-duo.md.
import type { Here, ModuleId } from './types';

type Listener = (m: ModuleId) => void;
const listeners = new Map<string, Set<Listener>>();

interface Active {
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

export function duoSaved(slug: string, m: ModuleId) {
  void active.get(slug)?.saved(m);
}

export function duoHere(slug: string, h: Here) {
  active.get(slug)?.here(h);
}

export function duoActive(slug: string): boolean {
  return active.has(slug);
}
