// Студия: quests — какие символы есть в шрифте TTF/OTF (таблица cmap, форматы 4 и 12).
// Minecraft рисует символ только из провайдеров своего шрифта: чего нет в TTF — в игре квадратик.
// Поэтому и предпросмотр, и проверка при загрузке смотрят сюда, а не на то, что браузер подставит сам.
import { type Glyph, McFont, type Provider } from './font';
import type { Tex } from './raster';

export function cmapOf(b: Uint8Array): Set<number> | null {
  try {
    const v = new DataView(b.buffer, b.byteOffset, b.byteLength);
    const n = v.getUint16(4);
    let cmap = -1;
    for (let i = 0; i < n; i++) {
      const r = 12 + i * 16;
      if (String.fromCharCode(b[r], b[r + 1], b[r + 2], b[r + 3]) === 'cmap') cmap = v.getUint32(r + 8);
    }
    if (cmap < 0) return null;
    const subs = v.getUint16(cmap + 2);
    let best = -1, bestFmt = 0;
    for (let i = 0; i < subs; i++) {
      const pid = v.getUint16(cmap + 4 + i * 8), eid = v.getUint16(cmap + 6 + i * 8);
      const off = cmap + v.getUint32(cmap + 8 + i * 8);
      const fmt = v.getUint16(off);
      const unicode = pid === 0 || (pid === 3 && (eid === 1 || eid === 10));
      if (!unicode) continue;
      if (fmt === 12 && bestFmt !== 12) (best = off), (bestFmt = 12);
      else if (fmt === 4 && !bestFmt) (best = off), (bestFmt = 4);
    }
    if (best < 0) return null;
    const out = new Set<number>();
    if (bestFmt === 12) {
      const groups = v.getUint32(best + 12);
      for (let g = 0; g < groups; g++) {
        const p = best + 16 + g * 12;
        const s = v.getUint32(p), e = v.getUint32(p + 4), gid = v.getUint32(p + 8);
        for (let c = s; c <= e && c - s < 0x10000; c++) if (gid + (c - s)) out.add(c);
      }
      return out;
    }
    const seg = v.getUint16(best + 6) / 2;
    const ends = best + 14, starts = ends + seg * 2 + 2, deltas = starts + seg * 2, ranges = deltas + seg * 2;
    for (let i = 0; i < seg; i++) {
      const e = v.getUint16(ends + i * 2), s = v.getUint16(starts + i * 2);
      const d = v.getInt16(deltas + i * 2), ro = v.getUint16(ranges + i * 2);
      for (let c = s; c <= e && c !== 0xffff; c++) {
        let gid: number;
        if (!ro) gid = (c + d) & 0xffff;
        else {
          const at = ranges + i * 2 + ro + (c - s) * 2;
          gid = at + 1 < b.length ? v.getUint16(at) : 0;
          if (gid) gid = (gid + d) & 0xffff;
        }
        if (gid) out.add(c);
      }
    }
    return out;
  } catch {
    return null;
  }
}

/** Есть ли в шрифте русские буквы (А–я, Ё, ё) */
export function hasCyrillic(cm: Set<number> | null): boolean {
  if (!cm) return true; // не разобрали — не пугаем
  for (let c = 0x410; c <= 0x44f; c++) if (!cm.has(c)) return false;
  return cm.has(0x401) && cm.has(0x451);
}

/**
 * Где TTF-глиф встаёт по высоте (замерено в игре 1.20.1 на Comic Sans 9 и 11 и Segoe Print 11, точность ±1 px):
 * строка шрифта = верх строки текста + подъём шрифта (в точках GUI) − 3, а shift по Y сдвигает вниз вдвое.
 */
export const ttfBaseline = (ascentGui: number, shiftY: number) => ascentGui - 3 + 2 * shiftY;
let ttfSeq = 0;
const EMPTY: Tex = { w: 1, h: 1, px: new Uint8Array(4) };

/**
 * TTF-провайдер Minecraft через шрифт браузера: высота size×oversample — от верха подъёма до низа спуска
 * (stbtt_ScaleForPixelHeight), глиф рисуется в oversample раз крупнее и сжимается, shift — сдвиг в точках GUI.
 * Символа нет в таблице cmap — null (в игре квадратик), браузер свой шрифт не подставит.
 */
export async function ttfFont(bytes: Uint8Array<ArrayBuffer>, p: Provider): Promise<McFont | null> {
  if (typeof FontFace === 'undefined' || typeof OffscreenCanvas === 'undefined') return null;
  const cmap = cmapOf(bytes);
  const family = `vordaTtf${++ttfSeq}`;
  const face = new FontFace(family, bytes.buffer);
  await face.load();
  (globalThis as unknown as { document?: { fonts: FontFaceSet } }).document?.fonts.add(face);
  const size = p.size ?? 11, over = Math.max(1, p.oversample ?? 1);
  const [sx = 0, sy = 0] = p.shift ?? [];
  const skip = new Set([...(Array.isArray(p.skip) ? p.skip.join('') : (p.skip ?? ''))].map((c) => c.codePointAt(0)!));
  const g = new OffscreenCanvas(8, 8).getContext('2d')!;
  g.font = `100px ${family}`;
  const m = g.measureText('Ag');
  const px = (size * over * 100) / Math.max(1, m.fontBoundingBoxAscent + m.fontBoundingBoxDescent);
  const asc = (m.fontBoundingBoxAscent * px) / 100;
  const css = `${px}px ${family}`;
  return McFont.fromTtf((cp): Glyph | null => {
    if ((cmap && !cmap.has(cp)) || skip.has(cp)) return null;
    const ch = String.fromCodePoint(cp);
    g.font = css;
    const mm = g.measureText(ch);
    const adv = mm.width / over;
    const left = Math.ceil(Math.max(0, mm.actualBoundingBoxLeft));
    const w = Math.ceil(mm.actualBoundingBoxRight) + left + 2;
    const h = Math.ceil(asc + mm.actualBoundingBoxDescent) + 2;
    if (cp === 32 || w <= 2 || mm.actualBoundingBoxRight <= 0) return { tex: EMPTY, x: 0, y: 0, w: 0, h: 0, scale: 1 / over, up: 0, adv };
    const cv = new OffscreenCanvas(w, h);
    const gg = cv.getContext('2d', { willReadFrequently: true })!;
    gg.font = css;
    gg.fillStyle = '#fff';
    gg.fillText(ch, 1 + left, 1 + asc);
    const d = gg.getImageData(0, 0, w, h);
    return { tex: { w, h, px: d.data }, x: 0, y: 0, w, h, scale: 1 / over, up: ttfBaseline(asc / over, sy) - (1 + asc) / over, adv, dx: 2 * sx - (1 + left) / over };
  });
}
