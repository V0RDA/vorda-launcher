// Свои обложки сборок (выбраны в «Собрать свою»): хранятся у лаунчера, на этом ПК — ядро обложку не задаёт.
// Значение — адрес готового кадра (/backgrounds/baked/…) или data:image/webp (своя картинка, ≤ ~200 КБ).
import type { Instance } from '../bridge';

const KEY = 'vorda.cover.';
const MAX = 400_000;

export function isCoverValue(v: unknown): v is string {
  return typeof v === 'string' && v.length < MAX && (v.startsWith('/backgrounds/baked/') || /^data:image\/(webp|jpeg|png);base64,[A-Za-z0-9+/=]+$/.test(v));
}

export function getLocalCover(slug: string): string | null {
  try {
    const v = localStorage.getItem(KEY + slug);
    return isCoverValue(v) ? v : null;
  } catch {
    return null;
  }
}

export function setLocalCover(slug: string, cover: string | null) {
  try {
    if (cover && isCoverValue(cover)) localStorage.setItem(KEY + slug, cover);
    else localStorage.removeItem(KEY + slug);
  } catch {
    /* нет места — останется сгенерированная обложка */
  }
}

/** Подставить свои обложки в список сборок (своя важнее обложки из ядра). */
export function withLocalCovers<T extends Pick<Instance, 'slug' | 'cover'>>(list: T[]): T[] {
  return list.map((i) => {
    const c = getLocalCover(i.slug);
    return c ? { ...i, cover: c } : i;
  });
}

/** Картинка → обложка 16:9 (обрезка по центру), 960×540 WebP. */
export async function fileToCover(file: Blob): Promise<string> {
  const bmp = await createImageBitmap(file);
  const W = 960;
  const H = 540;
  const k = Math.max(W / bmp.width, H / bmp.height);
  const sw = W / k;
  const sh = H / k;
  const cv = document.createElement('canvas');
  cv.width = W;
  cv.height = H;
  const x = cv.getContext('2d')!;
  x.imageSmoothingQuality = 'high';
  x.drawImage(bmp, (bmp.width - sw) / 2, (bmp.height - sh) / 2, sw, sh, 0, 0, W, H);
  bmp.close();
  let q = 0.86;
  let url = cv.toDataURL('image/webp', q);
  while (url.length > MAX - 1000 && q > 0.4) url = cv.toDataURL('image/webp', (q -= 0.12));
  cv.width = 0;
  return url;
}
