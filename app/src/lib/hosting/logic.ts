// Логика экрана «Сервер 24/7» без Svelte: подписи состояний, часы игры, размеры, перенос мира частями.
import type { HostJob, HostServer, HostResult, PackedWorld, WorldUpload } from '../bridge/hosting';
import { WORLD_CHUNK } from '../bridge/hosting';

export const plural = (n: number, f: [string, string, string]) => {
  const a = Math.abs(n) % 100;
  const b = a % 10;
  return f[a > 10 && a < 20 ? 2 : b > 1 && b < 5 ? 1 : b === 1 ? 0 : 2];
};

/** «12 ч 30 мин», «45 мин», «0 мин» */
export function hoursText(minutes: number): string {
  const m = Math.max(0, Math.floor(minutes));
  const h = Math.floor(m / 60);
  const r = m % 60;
  if (!h) return `${r} мин`;
  return r ? `${h} ч ${r} мин` : `${h} ч`;
}

export function sizeText(bytes: number): string {
  if (bytes < 1024) return `${bytes} Б`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(bytes < 10 * 1024 ? 1 : 0).replace('.', ',')} КБ`;
  if (bytes < 1024 ** 3) return `${(bytes / 1024 / 1024).toFixed(bytes < 10 * 1024 * 1024 ? 1 : 0).replace('.', ',')} МБ`;
  return `${(bytes / 1024 ** 3).toFixed(1).replace('.', ',')} ГБ`;
}

export type Tone = 'ok' | 'warn' | 'bad' | 'idle';
/** Что написать у названия сервера и каким цветом */
export function statusOf(s: Pick<HostServer, 'state' | 'stage' | 'suspended' | 'error'> & Partial<Pick<HostServer, 'world' | 'archived' | 'restoring'>>): { label: string; tone: Tone } {
  if (s.state === 'running') return { label: 'В сети', tone: 'ok' };
  if ((s.state === 'starting' || s.state === 'creating') && s.restoring && s.stage !== 'problem') return { label: 'Восстанавливаем мир', tone: 'warn' };
  if (s.state === 'starting') {
    if (s.stage === 'problem') return { label: 'Проблема при запуске', tone: 'bad' };
    return { label: s.stage === 'boot' ? 'Включается' : s.stage === 'install' ? 'Ставим и настраиваем' : 'Запускается', tone: 'warn' };
  }
  if (s.state === 'creating') return { label: 'Создаётся', tone: 'warn' };
  if (s.state === 'stopping') return { label: 'Засыпает', tone: 'warn' };
  if (s.state === 'sleeping') {
    if (s.suspended) return { label: 'Спит: закончились ворды', tone: 'idle' };
    return { label: s.archived || s.world ? 'Спит, мир сохранён' : 'Спит', tone: 'idle' };
  }
  return { label: s.stage === 'failed' ? 'Не достроился' : 'Ошибка', tone: 'bad' };
}

/** Шаги стройки (как замок на сайте): фундамент → стены → башни → ворота → флаг */
export const STEPS: { id: 'vm' | 'boot' | 'install' | 'launch' | 'ready'; label: string }[] = [
  { id: 'vm', label: 'Создаём' },
  { id: 'boot', label: 'Включаем' },
  { id: 'install', label: 'Ставим' },
  { id: 'launch', label: 'Запускаем' },
  { id: 'ready', label: 'В сети' },
];
export function stepIndex(s: Pick<HostServer, 'state' | 'stage'>): number {
  if (s.state === 'running') return 4;
  const stage = s.stage === 'problem' ? 'install' : s.stage;
  const i = STEPS.findIndex((x) => x.id === stage);
  return i < 0 ? -1 : i;
}

/** Сколько вордов нужно на `hours` часов игры по ставке сервера (то, что откроется в «Пополнить») */
export const costOf = (s: Pick<HostServer, 'perHour'>, hours: number) => Math.ceil(s.perHour * hours);

/** Путь «config/paper.yml» → ['config', 'paper.yml'] и обратно */
export const crumbs = (path: string) => (path ? path.split('/') : []);
export const joinPath = (dir: string, name: string) => (dir ? `${dir}/${name}` : name);

/** История команд консоли: ↑/↓ как в терминале, повтор подряд не дублируется, не больше 50 */
export class CommandHistory {
  #items: string[] = [];
  #at = 0;
  push(cmd: string) {
    if (cmd && this.#items[this.#items.length - 1] !== cmd) this.#items.push(cmd);
    if (this.#items.length > 50) this.#items.shift();
    this.#at = this.#items.length;
  }
  up(): string | null {
    if (!this.#items.length) return null;
    this.#at = Math.max(0, this.#at - 1);
    return this.#items[this.#at];
  }
  down(): string {
    this.#at = Math.min(this.#items.length, this.#at + 1);
    return this.#items[this.#at] ?? '';
  }
}

/** Ждать, пока агент на ВМ выполнит задание (опрос раз в `every` мс, не дольше `timeout`). */
export async function waitJob(get: () => Promise<HostJob>, { every = 600, timeout = 30_000 } = {}): Promise<HostJob | null> {
  const until = Date.now() + timeout;
  while (Date.now() < until) {
    await new Promise((r) => setTimeout(r, every));
    const j = await get().catch(() => null);
    if (j && (j.state === 'done' || j.state === 'failed')) return j;
  }
  return null;
}

/** Отправка мира частями. Источник — упаковка ядра (мир сборки) или .zip с диска (в браузере/WebView). */
export interface WorldSource {
  name: string;
  size: number;
  sha256: string;
  chunks: number;
  part(n: number): Promise<string>;
  done?(): void;
}
export interface UploadApi {
  begin(a: { name: string; size: number; sha256: string }): Promise<HostResult<WorldUpload>>;
  part(a: { upload: string; n: number; data: string }): Promise<HostResult<WorldUpload>>;
  finish(a: { upload: string }): Promise<HostResult<{ upload: WorldUpload }>>;
  cancel(a: { upload: string }): Promise<void>;
}
export type UploadOutcome = { ok: true; upload: WorldUpload } | { ok: false; message: string; canceled?: boolean };

/**
 * Шлёт части по порядку; упавшую часть повторяет до 3 раз (сеть моргнула). `signal` — «Отменить».
 * onProgress(sent, total) — для полоски.
 */
export async function sendWorld(src: WorldSource, api: UploadApi, onProgress: (sent: number, total: number) => void, signal?: AbortSignal): Promise<UploadOutcome> {
  const begun = await api.begin({ name: src.name, size: src.size, sha256: src.sha256 });
  if (!begun.ok) {
    src.done?.();
    return { ok: false, message: begun.message };
  }
  const up = begun.value;
  try {
    for (let n = 0; n < up.chunks; n++) {
      if (signal?.aborted) {
        await api.cancel({ upload: up.id });
        return { ok: false, message: 'Перенос отменён.', canceled: true };
      }
      const data = await src.part(n);
      let r: HostResult<WorldUpload> | null = null;
      for (let attempt = 0; attempt < 3; attempt++) {
        r = await api.part({ upload: up.id, n, data }).catch((e) => ({ ok: false as const, message: e instanceof Error ? e.message : String(e) }));
        if (r.ok) break;
        await new Promise((res) => setTimeout(res, 400 * (attempt + 1)));
      }
      if (!r?.ok) return { ok: false, message: r?.message ?? 'Часть мира не загрузилась.' };
      onProgress(n + 1, up.chunks);
    }
    const fin = await api.finish({ upload: up.id });
    return fin.ok ? { ok: true, upload: fin.value.upload } : { ok: false, message: fin.message };
  } finally {
    src.done?.();
  }
}

/** Мир, упакованный ядром → источник для sendWorld */
export function packedSource(p: PackedWorld, chunk: (n: number) => Promise<string>, drop: () => void): WorldSource {
  return { name: p.name, size: p.size, sha256: p.sha256, chunks: p.chunks, part: chunk, done: drop };
}

const toB64 = (bytes: Uint8Array) => {
  let s = '';
  for (let i = 0; i < bytes.length; i += 0x8000) s += String.fromCharCode(...bytes.subarray(i, i + 0x8000));
  return btoa(s);
};
const hex = (buf: ArrayBuffer) => [...new Uint8Array(buf)].map((b) => b.toString(16).padStart(2, '0')).join('');

/** .zip с диска (выбран в окне файла) → источник для sendWorld. Проверяет подпись ZIP. */
export async function zipSource(file: File): Promise<WorldSource | string> {
  if (!/\.zip$/i.test(file.name)) return 'Нужен архив .zip с папкой мира (внутри — level.dat).';
  const head = new Uint8Array(await file.slice(0, 4).arrayBuffer());
  if (head[0] !== 0x50 || head[1] !== 0x4b) return 'Это не ZIP-архив.';
  const all = await file.arrayBuffer();
  const sha256 = hex(await crypto.subtle.digest('SHA-256', all));
  const chunks = Math.max(1, Math.ceil(file.size / WORLD_CHUNK));
  return {
    name: file.name.replace(/\.zip$/i, '').slice(0, 60),
    size: file.size,
    sha256,
    chunks,
    part: async (n) => toB64(new Uint8Array(all, n * WORLD_CHUNK, Math.min(WORLD_CHUNK, file.size - n * WORLD_CHUNK))),
  };
}
export { toB64 as base64 };

/* ---------- L15: вкладка «Сервер 24/7» — игроки, бэкапы, калькулятор ---------- */

/** Ник Minecraft для команд консоли (op, kick, ban…): только латиница, цифры и «_», 3–16 знаков — без подстановки команд */
/* ---------- Сервер со сборкой или модами (22.11) ---------- */
/** Ядра модового сервера, которые ставит агент ВМ (site/lib/hosting/spec.mjs MOD_CORES) */
export const MOD_CORES = ['fabric', 'forge', 'neoforge'] as const;
export type ModCore = (typeof MOD_CORES)[number];
export type HostPack =
  | { source: 'vorda'; catalogId: string; releaseId: string; name: string }
  | { source: 'modrinth' | 'curseforge'; projectId: string; fileId: string | null; name: string };
/**
 * Сборка из библиотеки → то, что сервер ставит (по pack_identity ядра, те же id, что у «Войти к другу»):
 * cf-<id>/cf-<file> — CurseForge, mr-<id>/mr-<версия> — Modrinth, остальное — каталог VORDA. Своя локальная сборка
 * (local-…), ванилла и Quilt на сервер так не ставятся — null.
 */
export function packSpecOf(id: { catalogId: string; releaseId: string; name: string; minecraft: string; loader: string } | null): { pack: HostPack; core: ModCore; minecraft: string } | null {
  if (!id || id.catalogId.startsWith('local-')) return null;
  const core = id.loader.split('-')[0] as ModCore;
  if (!MOD_CORES.includes(core)) return null;
  const m = /^(cf|mr)-(.+)$/.exec(id.catalogId);
  if (m) {
    const source = m[1] === 'cf' ? 'curseforge' : 'modrinth';
    const file = new RegExp(`^${m[1]}-(.+)$`).exec(id.releaseId)?.[1] ?? null;
    return { pack: { source, projectId: m[2], fileId: file, name: id.name }, core, minecraft: id.minecraft };
  }
  return { pack: { source: 'vorda', catalogId: id.catalogId, releaseId: id.releaseId, name: id.name }, core, minecraft: id.minecraft };
}
/** Тариф, которого хватит: по числу модов (как подсказки тарифов: лёгкие сборки — Старт, сотни модов — Большая) */
export function planFor(mods: number | null): 'start' | 'company' | 'big' {
  if (mods === null) return 'company';
  return mods > 180 ? 'big' : mods > 40 ? 'company' : 'start';
}

export const NICK = /^[A-Za-z0-9_]{3,16}$/;

/** Ответ сервера на `list` — «There are 2 of a max of 6 players online: Steve, Alex». Берётся последний. */
export function parseOnline(lines: string[]): { count: number; max: number; names: string[] } | null {
  for (let i = lines.length - 1; i >= 0; i--) {
    const m = /There are (\d+) of a max(?: of)? (\d+) players online:?\s*(.*)$/i.exec(lines[i]);
    if (m) {
      const names = m[3]
        .split(',')
        .map((x) => x.trim())
        .filter((x) => NICK.test(x));
      return { count: Number(m[1]), max: Number(m[2]), names };
    }
  }
  return null;
}

/** ops.json / banned-players.json / whitelist.json → ники (битый файл — пустой список) */
export function namesOf(json: string | null | undefined): string[] {
  try {
    const a = JSON.parse(json || '[]') as unknown;
    return Array.isArray(a) ? a.map((x) => (x && typeof x === 'object' ? String((x as { name?: unknown }).name ?? '') : '')).filter((x) => NICK.test(x)) : [];
  } catch {
    return [];
  }
}

/** Папка бэкапа агента: backups/2026-11-02_19-40-05[-auto] → дата и «авто/вручную». Чужие имена — как есть. */
export function backupInfo(name: string): { at: Date | null; auto: boolean; label: string } {
  const m = /^(\d{4})-(\d{2})-(\d{2})_(\d{2})-(\d{2})-(\d{2})(-auto)?$/.exec(name);
  if (!m) return { at: null, auto: false, label: name };
  const at = new Date(Number(m[1]), Number(m[2]) - 1, Number(m[3]), Number(m[4]), Number(m[5]), Number(m[6]));
  return { at, auto: !!m[7], label: at.toLocaleString('ru-RU', { day: 'numeric', month: 'long', hour: '2-digit', minute: '2-digit' }) };
}

/** Калькулятор: сколько вордов уйдёт за неделю и за месяц (30 дней), если играть `hoursPerWeek` часов в неделю */
export function playCost(perHour: number, hoursPerWeek: number): { week: number; month: number } {
  const h = Math.max(0, hoursPerWeek);
  return { week: Math.ceil(perHour * h), month: Math.ceil((perHour * h * 30) / 7) };
}
