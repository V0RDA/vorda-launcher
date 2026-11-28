// Статичные кадры сцен для миниатюр (лист выбора фона, профиль). Кинематографичные сцены — готовые
// запечённые картинки (ничего не считается); остальные — кадр 2D-сцены, по очереди и в простое, кэш на сеанс.
import { SceneRenderer } from './renderer';
import { SCENE_BY_ID } from './scenes';
import { BAKED, bakedThumb, bakedUrl } from './baked';

const cache = new Map<string, Promise<string>>();
let chain: Promise<unknown> = Promise.resolve();

const idle = () => new Promise<void>((r) => ('requestIdleCallback' in window ? requestIdleCallback(() => r(), { timeout: 400 }) : setTimeout(r, 16)));

/** Кадр сцены id размером w×h (CSS-пиксели) → URL картинки. */
export function sceneStill(id: string, w = 480, h = 270): Promise<string> {
  if (BAKED.has(id)) return Promise.resolve(w > 600 ? bakedUrl(id) : bakedThumb(id));
  const key = `${id}:${w}x${h}`;
  const hit = cache.get(key);
  if (hit) return hit;
  const p = (chain = chain.then(async () => {
    await idle();
    const spec = SCENE_BY_ID[id] ?? SCENE_BY_ID.studio;
    const cv = document.createElement('canvas');
    // тот же масштаб блоков, что на экране (≈320 текселей в высоту), 2 пикселя на тексель — браузер уменьшит сам
    const r = new SceneRenderer(cv, spec, { animate: false, quality: 'balance', parallax: false, texelsHigh: 320 });
    r.resize(Math.round((320 * w) / h) * 2, 640, 1);
    const blob = await new Promise<Blob | null>((res) => cv.toBlob(res, 'image/webp', 0.9));
    r.dispose();
    return blob ? URL.createObjectURL(blob) : '';
  })) as Promise<string>;
  cache.set(key, p);
  return p;
}
