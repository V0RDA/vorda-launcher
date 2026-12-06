// Воркер голов (06.12): получает текстуру скина (ImageBitmap) и выбор Skin+, рисует голову растеризатором
// (render.ts) в OffscreenCanvas и отдаёт PNG. Основной поток в это время не занят — список друзей не дёргается.
import { renderHead, type Tex } from './render';
import { colorsOf, EMPTY, faceFrame, loadCatalog, type Selection } from '../../skins/skinplus';

interface Job {
  id: number;
  bitmap: ImageBitmap;
  size: number;
  skinplus: Partial<Selection> | null;
}

self.onmessage = async (e: MessageEvent<Job>) => {
  const { id, bitmap, size, skinplus } = e.data;
  try {
    const c = new OffscreenCanvas(bitmap.width, bitmap.height);
    const x = c.getContext('2d', { willReadFrequently: true })!;
    x.drawImage(bitmap, 0, 0);
    bitmap.close();
    const img = x.getImageData(0, 0, c.width, c.height);
    const skin: Tex = { w: c.width, h: c.height, data: img.data };
    let sp: Parameters<typeof renderHead>[2] = null;
    if (skinplus && (skinplus.hair || skinplus.face || skinplus.acc?.length)) {
      const cat = await loadCatalog();
      const sel: Selection = { ...EMPTY, ...skinplus, acc: skinplus.acc ?? [], colors: skinplus.colors ?? {} } as Selection;
      const colors = colorsOf(sel, cat);
      const fd = sel.face ? cat.faces[sel.face] : null;
      const tone = sel.colors.skin ? parseInt(sel.colors.skin.slice(1), 16) : null;
      sp = { cat, sel, colors, face: fd ? { w: fd.size, h: fd.size, data: faceFrame(fd, sel.expr, 0, colors, tone) } : null };
    }
    const out = renderHead(skin, size, sp);
    const oc = new OffscreenCanvas(size, size);
    oc.getContext('2d')!.putImageData(new ImageData(out.data as Uint8ClampedArray<ArrayBuffer>, size, size), 0, 0);
    const blob = await oc.convertToBlob({ type: 'image/png' });
    (self as unknown as Worker).postMessage({ id, blob });
  } catch (err) {
    (self as unknown as Worker).postMessage({ id, error: String((err as Error)?.message ?? err) });
  }
};
