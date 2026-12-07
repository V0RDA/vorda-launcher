// Студия: quests — своя картинка PNG для квеста, главы или достижения.
// Ядро кладёт её в сборку (kubejs/assets или ресурс-пак vorda_studio_icons) и отдаёт текстуру;
// в книге это предмет ftbquests:custom_icon с этой текстурой.
import { api, forgetIcon } from './api';
import type { ItemRef } from './types';

export const CUSTOM_ICON = 'ftbquests:custom_icon';
const MAX = 512 * 1024;

/** Проверка до отправки: PNG, квадрат 16–512 px, до 512 КБ. Пусто — всё хорошо. */
export function checkPng(bytes: Uint8Array): string {
  const sig = [0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a];
  if (bytes.length < 24 || sig.some((b, i) => bytes[i] !== b)) return 'Нужна картинка PNG.';
  if (bytes.length > MAX) return 'Картинка больше 512 КБ — уменьши её.';
  const dv = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
  const w = dv.getUint32(16);
  const h = dv.getUint32(20);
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
        const { texture } = await api.iconPut(slug, title || f.name.replace(/\.png$/i, ''), bytes);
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

/** Что показывать иконкой: своя картинка или предмет. */
export const iconId = (it: { id: string; texture?: string } | null | undefined): string | null => (it ? (it.texture ?? it.id) : null);
