// Студия: translate — вызовы ядра. В лаунчере — команды studio_translate_* (src-tauri/src/studio_translate/commands.rs),
// лимит VORDA AI — с сайта через vorda_api (белый список account.rs: studio/translate/quota). В браузере — мок (mock.ts).
// Общие файлы моста (bridge/types.ts, tauri.ts, mock.ts) не трогаем — как модуль publish.
import { isTauri } from '$lib/bridge';
import { createMock } from './mock';
import type { ApplyReport, Edit, Quota, Report, RowPage, RowQuery, RunOptions, RunStatus, Summary } from './types';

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

/** Лимит по умолчанию, если сайт старше маршрута или нет связи: показываем без цифр дня. */
export const QUOTA_FALLBACK: Quota = { enabled: true, signedIn: true, plus: false, daily: 0, used: 0, remaining: 0, resetsAt: '', price: { free: true, text: 'Бесплатно' }, plusDaily: 0 };

export function quotaOf(status: number, data: Partial<Quota> | null): Quota {
  if (status === 401) return { ...QUOTA_FALLBACK, signedIn: false };
  if (status >= 300 || !data || typeof data.daily !== 'number') return QUOTA_FALLBACK;
  return { ...QUOTA_FALLBACK, ...data, price: data.price ?? QUOTA_FALLBACK.price };
}

const tauri = {
  scan: (slug: string) => invoke<Report>('studio_translate_scan', { slug }),
  summary: (slug: string) => invoke<Summary>('studio_translate_summary', { slug }),
  rows: (slug: string, query: RowQuery) => invoke<RowPage>('studio_translate_rows', { slug, query }),
  edit: (slug: string, edits: Edit[]) => invoke<number>('studio_translate_edit', { slug, edits }),
  run: (slug: string, options: RunOptions) => invoke<void>('studio_translate_run', { slug, options }),
  status: (slug: string) => invoke<RunStatus>('studio_translate_status', { slug }),
  cancel: (slug: string) => invoke<boolean>('studio_translate_cancel', { slug }),
  apply: (slug: string) => invoke<ApplyReport>('studio_translate_apply', { slug }),
  undo: (slug: string) => invoke<string>('studio_translate_undo', { slug }),
  async quota(): Promise<Quota> {
    const r = await invoke<{ status: number; data: Partial<Quota> | null }>('vorda_api', { method: 'GET', route: 'studio/translate/quota' }).catch(() => null);
    return r ? quotaOf(r.status, r.data) : QUOTA_FALLBACK;
  },
};

export type TranslateApi = typeof tauri;

let mock: ReturnType<typeof createMock> | null = null;
export const api: TranslateApi = isTauri ? tauri : ((mock ??= createMock()) as unknown as TranslateApi);
