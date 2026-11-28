// Фон главного экрана: «Сборки» (по умолчанию), готовая живая сцена или свой файл игрока.
// Выбор — в localStorage, свой файл — в IndexedDB профиля WebView (только на этом ПК, никуда не отправляется).

export type BgKind = 'packs' | 'scene' | 'photo' | 'custom';
export type Dim = 0 | 1 | 2;
export interface BgChoice {
  kind: BgKind;
  /** id сцены или готового фото */
  id?: string;
  /** Затемнение под текст: 0 — слабое, 1 — среднее, 2 — сильное */
  dim: Dim;
  /** Живой 3D-фон (для мощных ПК). По умолчанию выключен: показывается запечённый кадр. */
  live?: boolean;
}
export type CustomKind = 'image' | 'gif' | 'video';
export interface Crop {
  /** Точка фокуса 0…1 */
  x: number;
  y: number;
  /** Приближение 1…3 */
  z: number;
}
export interface CustomBg {
  blob: Blob;
  kind: CustomKind;
  name: string;
  w: number;
  h: number;
  crop: Crop;
  at: number;
}

const KEY = 'vorda.home.bg';
const MB = 1024 * 1024;
export const LIMITS: Record<CustomKind, number> = { image: 25 * MB, gif: 20 * MB, video: 80 * MB };
export const MAX_VIDEO_SEC = 60;
/** Меньше — предупреждаем о мыле */
export const MIN_GOOD = { w: 1280, h: 720 };
/** Больше — уменьшаем при сохранении (картинки) */
export const MAX_SIDE = { w: 3840, h: 2160 };

export function parseChoice(raw: string | null): BgChoice {
  try {
    const v = JSON.parse(raw ?? 'null') as Partial<BgChoice> | null;
    if (!v || typeof v !== 'object') return { kind: 'packs', dim: 1 };
    const kind: BgKind = v.kind === 'scene' || v.kind === 'photo' || v.kind === 'custom' ? v.kind : 'packs';
    const dim: Dim = v.dim === 0 || v.dim === 2 ? v.dim : 1;
    if ((kind === 'scene' || kind === 'photo') && (typeof v.id !== 'string' || !/^[a-z0-9-]{1,40}$/.test(v.id))) return { kind: 'packs', dim };
    const live = v.live === true ? { live: true } : {};
    return kind === 'scene' || kind === 'photo' ? { kind, id: v.id, dim, ...live } : { kind, dim, ...live };
  } catch {
    return { kind: 'packs', dim: 1 };
  }
}

/** Вид файла по MIME/имени или null — не поддерживается. */
export function kindOf(type: string, name: string): CustomKind | null {
  const t = type.toLowerCase();
  const n = name.toLowerCase();
  if (t === 'image/gif' || n.endsWith('.gif')) return 'gif';
  if (/^image\/(png|jpe?g|webp|avif|bmp)$/.test(t) || /\.(png|jpe?g|webp|avif|bmp)$/.test(n)) return 'image';
  if (/^video\/(mp4|webm)$/.test(t) || /\.(mp4|webm)$/.test(n)) return 'video';
  return null;
}

/** Проверка файла до чтения: тип и размер. Текст ошибки — для игрока. */
export function checkFile(type: string, name: string, size: number): { ok: true; kind: CustomKind } | { ok: false; error: string } {
  const kind = kindOf(type, name);
  if (!kind) return { ok: false, error: 'Подходят картинки PNG, JPG, WebP, GIF и видео MP4 или WebM.' };
  if (size <= 0) return { ok: false, error: 'Файл пустой.' };
  if (size > LIMITS[kind]) return { ok: false, error: `Файл больше ${Math.round(LIMITS[kind] / MB)} МБ — выбери поменьше.` };
  return { ok: true, kind };
}

/** Подсказка по размеру картинки (null — всё хорошо). */
export function sizeHint(w: number, h: number): string | null {
  if (w < MIN_GOOD.w || h < MIN_GOOD.h) return `Маловато: ${w}×${h}. На большом экране будет мыльно — лучше 1920×1080 и больше.`;
  return null;
}

/** Во сколько раз уменьшить картинку, чтобы она покрывала 4K, но не больше. */
export function downscale(w: number, h: number): number {
  const k = Math.max(MAX_SIDE.w / w, MAX_SIDE.h / h);
  return k < 1 ? k : 1;
}

export function clampCrop(c: Partial<Crop>): Crop {
  const f = (v: unknown, lo: number, hi: number, d: number) => (typeof v === 'number' && Number.isFinite(v) ? Math.min(hi, Math.max(lo, v)) : d);
  return { x: f(c.x, 0, 1, 0.5), y: f(c.y, 0, 1, 0.5), z: f(c.z, 1, 3, 1) };
}

/* ---------------- IndexedDB ---------------- */

function db(): Promise<IDBDatabase> {
  return new Promise((res, rej) => {
    const r = indexedDB.open('vorda-bg', 1);
    r.onupgradeneeded = () => r.result.createObjectStore('files');
    r.onsuccess = () => res(r.result);
    r.onerror = () => rej(r.error);
  });
}
async function tx<T>(mode: IDBTransactionMode, fn: (s: IDBObjectStore) => IDBRequest<T>): Promise<T> {
  const d = await db();
  try {
    return await new Promise<T>((res, rej) => {
      const q = fn(d.transaction('files', mode).objectStore('files'));
      q.onsuccess = () => res(q.result);
      q.onerror = () => rej(q.error);
    });
  } finally {
    d.close();
  }
}
export const loadCustom = () => tx<CustomBg | undefined>('readonly', (s) => s.get('custom') as IDBRequest<CustomBg | undefined>).catch(() => undefined);
export const saveCustom = (c: CustomBg) => tx('readwrite', (s) => s.put(c, 'custom'));
export const dropCustom = () => tx('readwrite', (s) => s.delete('custom')).catch(() => undefined);

/* ---------------- состояние ---------------- */

class HomeBg {
  choice = $state<BgChoice>(parseChoice(typeof localStorage !== 'undefined' ? localStorage.getItem(KEY) : null));
  /** Свой файл поменялся — HomeBackdrop перечитывает */
  rev = $state(0);
  /** Есть ли сохранённый свой фон (для листа выбора) */
  hasCustom = $state(false);
  active = $derived(this.choice.kind !== 'packs');

  set(c: BgChoice) {
    this.choice = c;
    try {
      localStorage.setItem(KEY, JSON.stringify(c));
    } catch {
      /* нет хранилища — выбор живёт до закрытия */
    }
  }
  async setCustom(c: CustomBg) {
    await saveCustom(c);
    this.hasCustom = true;
    this.rev++;
    this.set({ kind: 'custom', dim: this.choice.dim });
  }
  async removeCustom() {
    await dropCustom();
    this.hasCustom = false;
    this.rev++;
    if (this.choice.kind === 'custom') this.set({ kind: 'packs', dim: this.choice.dim });
  }
  async probe() {
    this.hasCustom = !!(await loadCustom());
  }
}

export const homeBg = new HomeBg();
