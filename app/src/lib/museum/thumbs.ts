// Превью построек для ленты: один скрытый WebGL-рендер на всё приложение, очередь по одной, кэш в памяти.
// Текстуры — из файлов игры на этом ПК (museum_textures), как и в большом просмотре.
import { BuildRenderer, drawIsometric } from './renderer';
import { museum, type Card, type Look } from './api';
import { colorLook } from './demo';
import type { Build } from './vmus';

const cache = new Map<string, Promise<string>>();
const builds = new Map<string, Promise<{ build: Build; look: Look; card: Card }>>();
let renderer: BuildRenderer | null | undefined;
let canvas: HTMLCanvasElement | null = null;
let queue: Promise<unknown> = Promise.resolve();

/** Постройка с сайта и её внешний вид (кэш на сессию; повторное открытие не тратит просмотр и трафик). */
export function openBuild(id: string) {
  let hit = builds.get(id);
  if (!hit) {
    hit = museum.open(id).then(async ({ card, build }) => ({ card, build, look: await lookFor(build) }));
    hit.catch(() => builds.delete(id));
    builds.set(id, hit);
  }
  return hit;
}

/** Внешний вид из файлов игры; ядро недоступно — нейтральные цвета. */
export async function lookFor(build: Build, slug?: string | null): Promise<Look> {
  try {
    return await museum.textures(build.palette, build.mc, slug);
  } catch {
    return colorLook(build.palette);
  }
}

function surface() {
  if (renderer === undefined) {
    canvas = document.createElement('canvas');
    canvas.style.cssText = 'position:fixed;left:-10000px;top:0;width:320px;height:200px;pointer-events:none';
    document.body.appendChild(canvas);
    renderer = BuildRenderer.create(canvas, { keep: true });
  }
  return renderer;
}

export function thumbnail(key: string, build: Build, look: Look): Promise<string> {
  let hit = cache.get(key);
  if (hit) return hit;
  hit = (queue = queue.then(async () => {
    const r = surface();
    if (!r || !canvas) {
      const c = document.createElement('canvas');
      c.width = 320;
      c.height = 200;
      Object.defineProperty(c, 'clientWidth', { value: 320 });
      Object.defineProperty(c, 'clientHeight', { value: 200 });
      drawIsometric(c, build, look);
      return c.toDataURL('image/png');
    }
    await r.load(build, look);
    r.hour = 13;
    r.draw();
    return canvas.toDataURL('image/png');
  })) as Promise<string>;
  cache.set(key, hit);
  hit.catch(() => cache.delete(key));
  return hit;
}

export function forget(key: string) {
  cache.delete(key);
  builds.delete(key);
}
