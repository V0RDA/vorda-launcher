// Студия: quests — своя картинка PNG для квеста, главы или достижения.
// Ядро кладёт её в сборку (kubejs/assets или ресурс-пак vorda_studio_icons) и отдаёт текстуру;
// в книге это предмет ftbquests:custom_icon с этой текстурой.
import { api, forgetIcon } from './api';
import type { ItemRef } from './types';

export const CUSTOM_ICON = 'ftbquests:custom_icon';
const MAX = 512 * 1024;

export type PictureKind = 'icon' | 'image' | 'tile';

/** Ширина и высота PNG из заголовка (или null — не PNG). */
export function pngSize(bytes: Uint8Array): [number, number] | null {
  const sig = [0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a];
  if (bytes.length < 24 || sig.some((b, i) => bytes[i] !== b)) return null;
  const dv = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
  return [dv.getUint32(16), dv.getUint32(20)];
}

/**
 * Проверка до отправки (как в ядре, icons.rs check_kind). Пусто — всё хорошо.
 * icon и tile — квадрат 16–512; image (картинка на холсте главы) — стороны 8–1024, не длиннее 16:1. Всё — до 512 КБ.
 */
export function checkPng(bytes: Uint8Array, kind: PictureKind = 'icon'): string {
  const size = pngSize(bytes);
  if (!size) return 'Нужна картинка PNG.';
  if (bytes.length > MAX) return 'Картинка больше 512 КБ — уменьши её.';
  const [w, h] = size;
  if (kind === 'image') {
    if (w < 8 || h < 8 || w > 1024 || h > 1024) return `Картинка ${w}×${h}: каждая сторона — от 8 до 1024 точек.`;
    if (Math.max(w, h) > Math.min(w, h) * 16) return `Картинка ${w}×${h} слишком вытянутая.`;
    return '';
  }
  if (w !== h) return `Картинка должна быть квадратной (сейчас ${w}×${h}).`;
  if (w < 16 || w > 512) return `Размер — от 16 до 512 точек (сейчас ${w}×${h}).`;
  return '';
}

/** Открыть выбор файла и положить картинку в сборку. null — отменили. Ошибки — исключением, по-русски. */
export function pickPicture(slug: string, title: string): Promise<ItemRef | null> {
  return new Promise((resolve, reject) => {
    const input = document.createElement('input');
    input.type = 'file';
    input.accept = 'image/png';
    input.onchange = async () => {
      const f = input.files?.[0];
      if (!f) return resolve(null);
      try {
        const bytes = new Uint8Array(await f.arrayBuffer());
        const bad = checkPng(bytes);
        if (bad) throw new Error(bad);
        const texture = (await api.iconPut(slug, title || f.name.replace(/\.png$/i, ''), bytes)).texture ?? '';
        forgetIcon(texture);
        resolve({ id: CUSTOM_ICON, count: 1, texture });
      } catch (e) {
        reject(e instanceof Error ? e : new Error(String(e)));
      }
    };
    input.oncancel = () => resolve(null);
    input.click();
  });
}

/** Выбрать PNG с диска. null — отменили. */
export function pickPng(): Promise<Uint8Array | null> {
  return new Promise((resolve, reject) => {
    const input = document.createElement('input');
    input.type = 'file';
    input.accept = 'image/png';
    input.onchange = async () => {
      const f = input.files?.[0];
      if (!f) return resolve(null);
      try {
        resolve(new Uint8Array(await f.arrayBuffer()));
      } catch (e) {
        reject(e instanceof Error ? e : new Error(String(e)));
      }
    };
    input.oncancel = () => resolve(null);
    input.click();
  });
}

/** Положить PNG в сборку текстурой Студии; размер — из заголовка. Ошибки — исключением, по-русски. */
export async function putPicture(slug: string, title: string, bytes: Uint8Array, kind: PictureKind): Promise<{ texture: string; w: number; h: number }> {
  const bad = checkPng(bytes, kind);
  if (bad) throw new Error(bad);
  const [w, h] = pngSize(bytes)!;
  const texture = (await api.iconPut(slug, title, bytes, kind)).texture ?? '';
  forgetIcon(texture);
  forgetIcon(`tex:${texture}`);
  return { texture, w, h };
}

/** Что показывать иконкой: своя картинка или предмет. */
export const iconId = (it: { id: string; texture?: string } | null | undefined): string | null => (it ? (it.texture ?? it.id) : null);
