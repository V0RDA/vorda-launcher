// «Ателье игроков»: пиксели → картинка (data URL) для миниатюр, манекена и гардероба. Холст создаётся один раз,
// готовые картинки кэшируются по содержимому (до 200): лента из десятков работ не перерисовывается на каждый кадр.
import type { WItem } from '../workshop/catalog';
import type { AtelierOwned } from '../bridge/atelier';
import { capeLayout } from './grid';

const cache = new Map<string, string>();
let cv: HTMLCanvasElement | null = null;
function draw(px: number[], w: number, h: number): string {
  if (typeof document === 'undefined') return '';
  cv ??= document.createElement('canvas');
  cv.width = w;
  cv.height = h;
  const x = cv.getContext('2d');
  if (!x) return '';
  const img = x.createImageData(w, h);
  for (let i = 0; i < px.length; i++) {
    const p = px[i];
    if (p < 0) continue;
    img.data[i * 4] = p >> 16;
    img.data[i * 4 + 1] = (p >> 8) & 255;
    img.data[i * 4 + 2] = p & 255;
    img.data[i * 4 + 3] = 255;
  }
  x.putImageData(img, 0, 0);
  return cv.toDataURL('image/png');
}
function cached(key: string, make: () => string): string {
  const hit = cache.get(key);
  if (hit) return hit;
  const url = make();
  if (cache.size >= 200) cache.delete(cache.keys().next().value!);
  cache.set(key, url);
  return url;
}
/** Рисунок как есть (миниатюра в ленте, холст граффити). */
export const pictureUrl = (px: number[], w: number, h: number) => cached(`p${w}x${h}:${px.join(',')}`, () => draw(px, w, h));
/** Текстура плаща 64×32 для манекена — та же раскладка, что получит мод с сайта. */
export const capeUrl = (px: number[]) => cached(`c:${px.join(',')}`, () => draw(capeLayout(px), 64, 32));

/** Купленные и свои одобренные плащи — вещами Мастерской: «Моё», «Плащи», надеть и сохранить образ как обычно. */
export function atelierItems(owned: AtelierOwned[]): WItem[] {
  return owned
    .filter((o) => o.slot === 'cape' && o.pixels.length === 160)
    .map((o) => ({
      key: 'cape:' + o.item, slot: 'cape', id: o.item, name: o.name, rarity: 'common', sub: 'atelier', m: 'atelier', p: '', kind: null,
      source: 'shop', price: null, how: o.mine ? 'Твоя работа из Ателье' : `Ателье · автор ${o.author.nickname}`, streak: null, soon: false, duo: false,
      small: false, aura: null, owned: true, origin: null, ref: null, about: null, pose: 0, tex: capeUrl(o.pixels),
    }));
}
