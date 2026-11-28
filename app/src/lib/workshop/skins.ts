// Откуда брать текстуру скина: готовые PNG (public/skins) или нарисованный лаунчером пресет.
import type { WItem } from './catalog';
import { presetSkin } from './texture';

const PNG = new Set(['explorer', 'sakura', 'arcanist']);

/** Скин аккаунта (Ely.by/Microsoft) лаунчер не знает заранее — в примерке показываем базовый скин VORDA. */
export function skinUrl(i: Pick<WItem, 'id' | 'm' | 'p'>): string {
  if (i.id === 'account') return '/skins/explorer.png';
  if (PNG.has(i.id) || i.m === 'png') return PNG.has(i.id) ? `/skins/${i.id}.png` : '/skins/explorer.png';
  return presetSkin(i.p || 'knight');
}

/** Свой скин: только PNG 64×64 (или 64×32 старого формата), до 1 МБ. Перерисовывается через canvas — без метаданных. */
export async function readSkinFile(file: File): Promise<{ ok: true; url: string; slim: boolean } | { ok: false; message: string }> {
  if (file.size > 1024 * 1024) return { ok: false, message: 'Скин больше 1 МБ — это точно скин Minecraft?' };
  const head = new Uint8Array(await file.slice(0, 8).arrayBuffer());
  if (![137, 80, 78, 71, 13, 10, 26, 10].every((b, k) => head[k] === b)) return { ok: false, message: 'Скин — это PNG-файл 64×64.' };
  const bmp = await createImageBitmap(file).catch(() => null);
  if (!bmp) return { ok: false, message: 'Файл повреждён.' };
  if (bmp.width !== 64 || (bmp.height !== 64 && bmp.height !== 32)) return { ok: false, message: `Скин должен быть 64×64, а этот — ${bmp.width}×${bmp.height}.` };
  const c = document.createElement('canvas');
  c.width = 64;
  c.height = 64;
  const x = c.getContext('2d', { willReadFrequently: true })!;
  x.drawImage(bmp, 0, 0);
  if (bmp.height === 32) {
    // старый формат: левые рука и нога — зеркала правых
    x.drawImage(c, 0, 16, 16, 16, 16, 48, 16, 16);
    x.drawImage(c, 40, 16, 16, 16, 32, 48, 16, 16);
  }
  // Узкие руки (Alex): у правой руки столбец x=54..55 на высоте 20..31 прозрачен
  const px = x.getImageData(54, 20, 2, 12).data;
  let clear = 0;
  for (let k = 3; k < px.length; k += 4) if (px[k] === 0) clear++;
  return { ok: true, url: c.toDataURL('image/png'), slim: clear === 24 };
}

/** Предел пакета образа мода Nexus для своего PNG (base64, NexusAppearance): больше — друзья видят «explorer». */
export const SKIN_WIRE_MAX = 27_000;

/**
 * 29.11: свой скин не длиннее SKIN_WIRE_MAX. Сначала — перекодировать 64×64 заново (обычно 2–6 КБ); если всё равно
 * длинный (шум, полупрозрачность) — огрубить цвета до 5, затем 4 бит на канал: на скине Minecraft разницы не видно.
 */
export async function fitSkin(dataUrl: string, max = SKIN_WIRE_MAX): Promise<string> {
  if (dataUrl.length <= max || typeof document === 'undefined') return dataUrl;
  const img = new Image();
  img.src = dataUrl;
  await img.decode().catch(() => undefined);
  if (!img.width) return dataUrl;
  const c = document.createElement('canvas');
  c.width = 64;
  c.height = 64;
  const x = c.getContext('2d', { willReadFrequently: true })!;
  x.drawImage(img, 0, 0, 64, 64);
  let out = c.toDataURL('image/png');
  for (const bits of [5, 4, 3]) {
    if (out.length <= max) break;
    const d = x.getImageData(0, 0, 64, 64);
    const step = 1 << (8 - bits);
    for (let k = 0; k < d.data.length; k += 4) {
      for (let ch = 0; ch < 3; ch++) d.data[k + ch] = Math.min(255, Math.round(d.data[k + ch] / step) * step);
      d.data[k + 3] = d.data[k + 3] < 128 ? 0 : 255; // полупрозрачность скину не нужна (второй слой: есть или нет)
    }
    x.putImageData(d, 0, 0);
    out = c.toDataURL('image/png');
  }
  return out.length < dataUrl.length ? out : dataUrl;
}
