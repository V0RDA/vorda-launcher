// Студия: recipes — вызовы ядра. В лаунчере — команды studio_recipes_* (src-tauri/src/studio_recipes.rs),
// в браузерном превью — мок (mock.ts). Общие файлы моста не трогаем: вызовы модуля живут здесь.
import { isTauri } from '$lib/bridge';
import { createMock } from './mock';
import type { ApplyReport, DraftReport, Overview, Page, Query, Spec } from './types';

type Invoke = <T>(cmd: string, args?: Record<string, unknown>) => Promise<T>;
let invokeP: Promise<Invoke> | null = null;
const invoke: Invoke = async (cmd, args) => {
  invokeP ??= import('@tauri-apps/api/core').then((m) => m.invoke as Invoke);
  try {
    return await (await invokeP)(cmd, args);
  } catch (e) {
    throw new Error(typeof e === 'string' ? e : e instanceof Error ? e.message : 'Что-то пошло не так.');
  }
};

const tauri = {
  overview: (slug: string) => invoke<Overview>('studio_recipes_overview', { slug }),
  query: <T>(slug: string, query: Query) => invoke<Page<T>>('studio_recipes_query', { slug, query }),
  icons: (slug: string, ids: string[]) => invoke<Record<string, string>>('studio_recipes_icons', { slug, ids }),
  draft: (slug: string, spec: Spec) => invoke<DraftReport>('studio_recipes_draft', { slug, spec }),
  apply: (slug: string, spec: Spec) => invoke<ApplyReport>('studio_recipes_apply', { slug, spec }),
  undo: (slug: string) => invoke<string[]>('studio_recipes_undo', { slug }),
};

export type RecipesApi = typeof tauri;

let mock: ReturnType<typeof createMock> | null = null;
export const api: RecipesApi = isTauri ? tauri : ((mock ??= createMock()) as unknown as RecipesApi);

