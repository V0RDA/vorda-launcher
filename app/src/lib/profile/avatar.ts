// Свой аватар: проверка файла по байтам (не по имени и не по MIME браузера), размер картинки из заголовка —
// до декодирования, и геометрия обрезки (круг на квадрате). Чистые функции — avatar.test.ts.

export const LIMITS = { maxFile: 10 * 1024 * 1024, maxSide: 4096, minSide: 128, out: 256, maxOutBytes: 300_000 } as const;
export type ImgType = 'png' | 'jpeg' | 'webp' | 'gif';

/** Тип по сигнатуре; SVG, HTML и всё прочее — null. */
export function sniffType(b: Uint8Array): ImgType | null {
  if (b.length >= 8 && [137, 80, 78, 71, 13, 10, 26, 10].every((v, i) => b[i] === v)) return 'png';
  if (b.length >= 3 && b[0] === 0xff && b[1] === 0xd8 && b[2] === 0xff) return 'jpeg';
  if (b.length >= 12 && String.fromCharCode(...b.slice(0, 4)) === 'RIFF' && String.fromCharCode(...b.slice(8, 12)) === 'WEBP') return 'webp';
  if (b.length >= 6 && /^GIF8[79]a$/.test(String.fromCharCode(...b.slice(0, 6)))) return 'gif';
  return null;
}

/** Ширина и высота из заголовка файла (первые ~64 КБ), без декодирования. null — не нашли. */
export function imageSize(b: Uint8Array, t: ImgType): { w: number; h: number } | null {
  const be16 = (i: number) => (b[i] << 8) | b[i + 1];
  const le16 = (i: number) => b[i] | (b[i + 1] << 8);
  const be32 = (i: number) => ((b[i] << 24) | (b[i + 1] << 16) | (b[i + 2] << 8) | b[i + 3]) >>> 0;
  if (t === 'png') return b.length >= 24 ? { w: be32(16), h: be32(20) } : null;
  if (t === 'gif') return b.length >= 10 ? { w: le16(6), h: le16(8) } : null;
  if (t === 'webp') {
    const chunk = String.fromCharCode(...b.slice(12, 16));
    if (chunk === 'VP8 ' && b.length >= 30) return { w: le16(26) & 0x3fff, h: le16(28) & 0x3fff };
    if (chunk === 'VP8L' && b.length >= 25) {
      const v = b[21] | (b[22] << 8) | (b[23] << 16) | (b[24] << 24);
      return { w: (v & 0x3fff) + 1, h: ((v >>> 14) & 0x3fff) + 1 };
    }
    if (chunk === 'VP8X' && b.length >= 30) return { w: 1 + (b[24] | (b[25] << 8) | (b[26] << 16)), h: 1 + (b[27] | (b[28] << 8) | (b[29] << 16)) };
    return null;
  }
  // JPEG: идём по маркерам до SOF0..SOF15 (кроме DHT C4, JPG C8, DAC CC)
  let i = 2;
  while (i + 9 < b.length) {
    if (b[i] !== 0xff) return null;
    const m = b[i + 1];
    if (m === 0xff) { i++; continue; }
    if (m >= 0xc0 && m <= 0xcf && m !== 0xc4 && m !== 0xc8 && m !== 0xcc) return { w: be16(i + 7), h: be16(i + 5) };
    if (m === 0xd8 || (m >= 0xd0 && m <= 0xd7) || m === 0x01) { i += 2; continue; }
    i += 2 + be16(i + 2);
  }
  return null;
}

/** Проверка файла до чтения в память картинкой. Текст ошибки — для человека. */
export function checkFile(size: number, head: Uint8Array): { ok: true; type: ImgType; w: number; h: number } | { ok: false; message: string } {
  if (size > LIMITS.maxFile) return { ok: false, message: 'Файл больше 10 МБ. Выбери картинку поменьше.' };
  const type = sniffType(head);
  if (!type) {
    const text = new TextDecoder().decode(head.slice(0, 256)).trimStart().toLowerCase();
    return { ok: false, message: text.startsWith('<svg') || text.startsWith('<?xml') ? 'SVG не подходит — выбери PNG, JPEG, WebP или GIF.' : 'Это не картинка. Подходят PNG, JPEG, WebP и GIF.' };
  }
  const s = imageSize(head, type);
  if (!s || !s.w || !s.h) return { ok: false, message: 'Картинка повреждена.' };
  if (s.w > LIMITS.maxSide || s.h > LIMITS.maxSide) return { ok: false, message: `Слишком большое разрешение (${s.w}×${s.h}). Подойдёт до ${LIMITS.maxSide}×${LIMITS.maxSide}.` };
  if (Math.min(s.w, s.h) < LIMITS.minSide) return { ok: false, message: `Слишком маленькая картинка (${s.w}×${s.h}). Нужно хотя бы ${LIMITS.minSide} px по короткой стороне.` };
  return { ok: true, type, ...s };
}

/** Вид в окне обрезки: масштаб (px окна на px картинки) и сдвиг центра картинки от центра окна, px окна. */
export interface View {
  scale: number;
  x: number;
  y: number;
}
/** Наименьший масштаб: картинка закрывает квадрат обрезки целиком (короткой стороной). */
export const minScale = (w: number, h: number, box: number) => box / Math.min(w, h);
export const MAX_ZOOM = 6;

/** Не дать увести картинку так, чтобы в квадрате обрезки появилась пустота. */
export function clampView(v: View, w: number, h: number, box: number): View {
  const min = minScale(w, h, box);
  const scale = Math.max(min, Math.min(min * MAX_ZOOM, v.scale));
  const mx = Math.max(0, (w * scale - box) / 2);
  const my = Math.max(0, (h * scale - box) / 2);
  return { scale, x: Math.max(-mx, Math.min(mx, v.x)), y: Math.max(-my, Math.min(my, v.y)) };
}

/** Приблизить колесом вокруг точки (px от центра окна): точка под курсором остаётся на месте. */
export function zoomAt(v: View, factor: number, px: number, py: number, w: number, h: number, box: number): View {
  const next = clampView({ ...v, scale: v.scale * factor }, w, h, box);
  const k = next.scale / v.scale;
  return clampView({ scale: next.scale, x: px - (px - v.x) * k, y: py - (py - v.y) * k }, w, h, box);
}

/** Какой квадрат исходной картинки попадёт в аватар: {sx, sy, size} в пикселях картинки. */
export function cropRect(v: View, w: number, h: number, box: number): { sx: number; sy: number; size: number } {
  const size = box / v.scale;
  return { sx: w / 2 - v.x / v.scale - size / 2, sy: h / 2 - v.y / v.scale - size / 2, size };
}

/** Длина данных PNG по data URL (base64) — для проверки лимита сайта до отправки. */
export const dataUrlBytes = (url: string) => Math.floor(((url.length - url.indexOf(',') - 1) * 3) / 4);
