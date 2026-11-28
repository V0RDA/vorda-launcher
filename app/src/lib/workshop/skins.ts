// Откуда брать текстуру скина: готовые PNG (public/skins) или нарисованный лаунчером пресет.
import type { WItem } from './catalog';
import { presetSkin } from './texture';

const PNG = new Set(['explorer', 'sakura', 'arcanist']);

export function skinUrl(i: Pick<WItem, 'id' | 'm' | 'p'>): string {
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
