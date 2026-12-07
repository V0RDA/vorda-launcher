// Студия вдвоём: вызовы ядра (src-tauri/src/studio_duo/commands.rs). В браузерном превью — MockCore.
// Общие файлы моста не трогаем — вызовы модуля живут здесь (как у publish/api.ts).
import { isTauri } from '$lib/bridge';
import { MockCore } from './mockcore';
import type { ConflictView, ModuleId, Op, Reply } from './types';

type Invoke = <T>(cmd: string, args?: Record<string, unknown>) => Promise<T>;
let invokeP: Promise<Invoke> | null = null;
export const invoke: Invoke = async (cmd, args) => {
  invokeP ??= import('@tauri-apps/api/core').then((m) => m.invoke as Invoke);
  try {
    return await (await invokeP)(cmd, args);
  } catch (e) {
    throw new Error(typeof e === 'string' ? e : e instanceof Error ? e.message : 'Что-то пошло не так.');
  }
};

export interface DuoApi {
  /** хозяин открывает сессию: база = сейчас; снимок документов для гостей */
  begin(slug: string): Promise<Partial<Record<ModuleId, unknown>>>;
  snapshot(slug: string): Promise<Partial<Record<ModuleId, unknown>>>;
  /** гость принимает документы хозяина; возвращает названия модулей, которые обновились */
  adopt(slug: string, docs: Partial<Record<ModuleId, unknown>>): Promise<string[]>;
  local(slug: string, m: ModuleId, by: string): Promise<Op[]>;
  hostReceive(slug: string, ops: Op[], by: string, fromHost: boolean): Promise<Reply>;
  guestReceive(slug: string, ops: Op[]): Promise<void>;
  /** «Оставить моё» → правка с новым «было»; «Взять» → null */
  resolve(slug: string, c: ConflictView, keepMine: boolean): Promise<Op | null>;
  journal(slug: string): Promise<Op[]>;
  undoOp(slug: string, seq: number, by: string): Promise<Op>;
  filePut(slug: string, m: ModuleId, name: string, data: string, fromHost: boolean): Promise<string>;
  fileGet(slug: string, m: ModuleId, name: string): Promise<{ name: string; size: number; data: string }>;
}

export const tauriApi: DuoApi = {
  begin: (slug) => invoke('studio_duo_begin', { slug }),
  snapshot: (slug) => invoke('studio_duo_snapshot', { slug }),
  adopt: (slug, docs) => invoke('studio_duo_adopt', { slug, docs }),
  local: (slug, m, by) => invoke('studio_duo_local', { slug, moduleId: m, by }),
  hostReceive: (slug, ops, by, fromHost) => invoke('studio_duo_host_receive', { slug, ops, by, fromHost }),
  guestReceive: (slug, ops) => invoke('studio_duo_guest_receive', { slug, ops }),
  resolve: (slug, conflict, keepMine) => invoke('studio_duo_resolve', { slug, conflict, keepMine }),
  journal: (slug) => invoke('studio_duo_journal', { slug }),
  undoOp: (slug, seq, by) => invoke('studio_duo_undo_op', { slug, seq, by }),
  filePut: (slug, m, name, data, fromHost) => invoke('studio_duo_file_put', { slug, moduleId: m, name, data, fromHost }),
  fileGet: (slug, m, name) => invoke('studio_duo_file_get', { slug, moduleId: m, name }),
};

/** Мок поверх MockCore — одна копия сборки «у меня». */
export function mockApi(core: MockCore, ms = 40): DuoApi {
  const later = <T>(x: T) => new Promise<T>((r) => setTimeout(() => r(x), ms));
  return {
    begin: async () => later(core.snapshot()),
    snapshot: async () => later(core.snapshot()),
    adopt: async (_s, docs) => {
      core.adopt(docs);
      return later(Object.keys(docs));
    },
    local: async (_s, m, by) => later(core.local(m, by)),
    hostReceive: async (_s, ops, by) => later(core.hostReceive(ops, by)),
    guestReceive: async (_s, ops) => later(core.guestReceive(ops)),
    resolve: async (_s, c, keep) => {
      if (keep) return later({ ...c.op, before: c.now });
      core.takeTheirs(c);
      return later(null);
    },
    journal: async () => later(core.journal.slice()),
    undoOp: async (_s, seq, by) => later(core.undoOp(seq, by)),
    filePut: async () => later('mock'),
    fileGet: async (_s, _m, name) => later({ name, size: 0, data: '' }),
  };
}

export const hasCore = isTauri;
