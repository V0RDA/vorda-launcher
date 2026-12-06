// Кэш голов друзей (06.12): голова рисуется один раз на скин и размер — в воркере (worker.ts), PNG ложится в Cache API
// по ключу «версия отрисовки | хеш текстуры | Skin+ | размер» и в память (адрес blob:). Сменил друг скин — у него
// новый хеш, значит новая картинка; старая просто перестаёт запрашиваться. Пока своей нет — голова скина VORDA по
// умолчанию, отрисованная тем же способом (без мигания: картинка меняется, когда новая уже декодирована).
import type { SkinRef } from '../../bridge';

/** Версия отрисовки: меняется — все головы перерисуются (старые ключи просто не найдутся) */
const VERSION = 1;
const CACHE = 'vorda-heads-v1';
const DEFAULT_SKIN = '/skins/explorer.png';
const MEM_MAX = 400;

const mem = new Map<string, string>();
const inflight = new Map<string, Promise<string>>();
let worker: Worker | null = null;
let seq = 0;
const waiting = new Map<number, { ok: (b: Blob) => void; fail: (e: Error) => void }>();

function getWorker(): Worker {
  if (worker) return worker;
  worker = new Worker(new URL('./worker.ts', import.meta.url), { type: 'module' });
  worker.onmessage = (e: MessageEvent<{ id: number; blob?: Blob; error?: string }>) => {
    const w = waiting.get(e.data.id);
    waiting.delete(e.data.id);
    if (!w) return;
    if (e.data.blob) w.ok(e.data.blob);
    else w.fail(new Error(e.data.error || 'голова не нарисовалась'));
  };
  return worker;
}

const spKey = (sp: SkinRef['skinplus']) => (sp ? JSON.stringify(sp) : '');
export const keyOf = (ref: SkinRef | null, size: number) => `${VERSION}|${ref ? ref.key : 'default'}|${spKey(ref?.skinplus ?? null)}|${size}`;

function remember(key: string, url: string) {
  mem.delete(key);
  mem.set(key, url);
  while (mem.size > MEM_MAX) {
    const [k, u] = mem.entries().next().value as [string, string];
    mem.delete(k);
    URL.revokeObjectURL(u);
  }
}
const cacheReq = (key: string) => new Request('https://heads.vorda.local/' + encodeURIComponent(key) + '.png');
async function fromCache(key: string): Promise<Blob | null> {
  try {
    if (typeof caches === 'undefined') return null;
    const r = await (await caches.open(CACHE)).match(cacheReq(key));
    return r ? await r.blob() : null;
  } catch {
    return null;
  }
}
async function toCache(key: string, blob: Blob) {
  try {
    if (typeof caches !== 'undefined') await (await caches.open(CACHE)).put(cacheReq(key), new Response(blob, { headers: { 'content-type': 'image/png' } }));
  } catch {
    /* без Cache API — только память */
  }
}

/** Текстура скина как ImageBitmap: с сайта — с CORS (сайт отдаёт Access-Control-Allow-Origin: *), иначе свой адрес */
async function bitmapOf(url: string): Promise<ImageBitmap> {
  const img = new Image();
  img.crossOrigin = 'anonymous';
  img.decoding = 'async';
  img.src = url;
  await img.decode();
  return createImageBitmap(img);
}

/** Голова готова в памяти — сразу (без ожидания) */
export const ready = (ref: SkinRef | null, size: number) => mem.get(keyOf(ref, size)) ?? null;

/** Адрес картинки головы (blob:). Ошибка текстуры — голова скина по умолчанию. */
export function headUrl(ref: SkinRef | null, size: number): Promise<string> {
  const key = keyOf(ref, size);
  const hit = mem.get(key);
  if (hit) return Promise.resolve(hit);
  let p = inflight.get(key);
  if (p) return p;
  p = (async () => {
    let blob = await fromCache(key);
    if (!blob) {
      const bitmap = await bitmapOf(ref?.url ?? DEFAULT_SKIN);
      const id = ++seq;
      blob = await new Promise<Blob>((ok, fail) => {
        waiting.set(id, { ok, fail });
        getWorker().postMessage({ id, bitmap, size, skinplus: ref?.skinplus ?? null }, [bitmap]);
      });
      void toCache(key, blob);
    }
    const url = URL.createObjectURL(blob);
    remember(key, url);
    return url;
  })()
    .catch(() => (ref ? headUrl(null, size) : Promise.reject(new Error('нет головы по умолчанию'))))
    .finally(() => inflight.delete(key));
  inflight.set(key, p);
  return p;
}

/** Текстура скина друга для манекена профиля: тот же адрес, но своим blob: (WebGL не возьмёт чужой адрес без CORS) */
const skinBlobs = new Map<string, Promise<string>>();
export function skinBlobUrl(ref: SkinRef | null): Promise<string> {
  if (!ref) return Promise.resolve(DEFAULT_SKIN);
  let p = skinBlobs.get(ref.key);
  if (!p) {
    p = bitmapOf(ref.url)
      .then(async (b) => {
        const c = new OffscreenCanvas(b.width, b.height);
        c.getContext('2d')!.drawImage(b, 0, 0);
        b.close();
        return URL.createObjectURL(await c.convertToBlob({ type: 'image/png' }));
      })
      .catch(() => DEFAULT_SKIN);
    skinBlobs.set(ref.key, p);
  }
  return p;
}

/** Для замеров: сколько голов в памяти */
export const memSize = () => mem.size;
