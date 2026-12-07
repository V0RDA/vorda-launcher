// Студия: publish — вызовы ядра. В лаунчере — команды studio_publish_* (src-tauri/src/studio_publish/commands.rs),
// в браузерном превью — мок (mock.ts). Общие файлы моста (bridge/types.ts, tauri.ts, mock.ts) не трогаем: вызовы модуля
// живут здесь, чтобы параллельные сессии Студии не правили одни и те же строки.
import { isTauri } from "$lib/bridge";
import { createMock } from "./mock";
import type {
  Diagnosis,
  ExportResult,
  FirstRunPreview,
  MenuKind,
  Overview,
  PageDraft,
  Patch,
  Plan,
  PublishState,
  Release,
  Stats,
  Target,
  Trial,
} from "./types";

type Invoke = <T>(cmd: string, args?: Record<string, unknown>) => Promise<T>;
let invokeP: Promise<Invoke> | null = null;
const invoke: Invoke = async (cmd, args) => {
  invokeP ??= import("@tauri-apps/api/core").then((m) => m.invoke as Invoke);
  try {
    return await (
      await invokeP
    )(cmd, args);
  } catch (e) {
    throw new Error(
      typeof e === "string"
        ? e
        : e instanceof Error
          ? e.message
          : "Что-то пошло не так.",
    );
  }
};

const tauri = {
  overview: (slug: string) =>
    invoke<Overview>("studio_publish_overview", { slug }),
  save: (slug: string, patch: Patch) =>
    invoke<PublishState>("studio_publish_save", { slug, patch }),
  diagnose: (slug: string) =>
    invoke<Diagnosis>("studio_publish_diagnose", { slug }),
  trialFinish: (slug: string, sinceMs: number) =>
    invoke<Trial>("studio_publish_trial_finish", { slug, sinceMs }),
  menuFile: (slug: string, kind: MenuKind, data: string | null) =>
    invoke<void>("studio_publish_menu_file", { slug, kind, data }),
  release: (slug: string, version: string, changelog: string) =>
    invoke<Release>("studio_publish_release", { slug, version, changelog }),
  rollback: (slug: string, version: string) =>
    invoke<string>("studio_publish_rollback", { slug, version }),
  exportPlan: (slug: string, target: Target) =>
    invoke<Plan>("studio_publish_export_plan", { slug, target }),
  export: (slug: string, target: Target, personal: boolean) =>
    invoke<ExportResult>("studio_publish_export", { slug, target, personal }),
  page: (slug: string) => invoke<PageDraft>("studio_publish_page", { slug }),
  openOut: (slug: string) => invoke<void>("studio_publish_open_out", { slug }),
  firstRunPreview: (slug: string) =>
    invoke<FirstRunPreview>("studio_publish_first_run_preview", { slug }),
  // Этап 2 (флаг VITE_VORDA_STUDIO_CATALOG, см. flag.ts): заявка в каталог и кабинет автора. Условие прямо здесь,
  // чтобы без флага Rollup выкинул и вызовы, и их имена.
  ...(import.meta.env.VITE_VORDA_STUDIO_CATALOG === "1"
    ? {
        submission: (slug: string) =>
          invoke<string>("studio_publish_submission", { slug }),
        stats: (slug: string) =>
          invoke<Stats>("studio_publish_stats", { slug }),
      }
    : ({} as CatalogApi)),
};

interface CatalogApi {
  submission: (slug: string) => Promise<string>;
  stats: (slug: string) => Promise<Stats>;
}

export type PublishApi = typeof tauri;

let mock: ReturnType<typeof createMock> | null = null;
export const api: PublishApi = isTauri
  ? tauri
  : ((mock ??= createMock()) as unknown as PublishApi);

/** Файл из <input type="file"> → base64 (WebView не отдаёт путь к файлу). */
export async function fileBase64(file: File): Promise<string> {
  const buf = new Uint8Array(await file.arrayBuffer());
  let bin = "";
  for (let i = 0; i < buf.length; i += 0x8000)
    bin += String.fromCharCode(...buf.subarray(i, i + 0x8000));
  return btoa(bin);
}
