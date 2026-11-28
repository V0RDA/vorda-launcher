// Кэш посчитанных кадров 3D-фона (IndexedDB профиля WebView): без видеокарты кадр считается один раз.
const DB = 'vorda-bg3d';
/** Поднять при изменении сцен/шейдеров — старые кадры не подхватятся */
export const STILL_VERSION = 6;

function open(): Promise<IDBDatabase> {
  return new Promise((res, rej) => {
    const r = indexedDB.open(DB, 1);
    r.onupgradeneeded = () => r.result.createObjectStore('stills');
    r.onsuccess = () => res(r.result);
    r.onerror = () => rej(r.error);
  });
}
async function run<T>(mode: IDBTransactionMode, fn: (s: IDBObjectStore) => IDBRequest<T>): Promise<T | undefined> {
  try {
    const d = await open();
    try {
      return await new Promise<T>((res, rej) => {
        const q = fn(d.transaction('stills', mode).objectStore('stills'));
        q.onsuccess = () => res(q.result);
        q.onerror = () => rej(q.error);
      });
    } finally {
      d.close();
    }
  } catch {
    return undefined;
  }
}
export const stillKey = (id: string, w: number, h: number, extra = '') => `${STILL_VERSION}:${id}:${w}x${h}${extra}`;
export const getStill = (k: string) => run<Blob>('readonly', (s) => s.get(k) as IDBRequest<Blob>);
export async function putStill(k: string, b: Blob) {
  await run('readwrite', (s) => s.put(b, k));
  // держим не больше 24 кадров: старые версии и размеры убираем
  const keys = (await run<IDBValidKey[]>('readonly', (s) => s.getAllKeys())) ?? [];
  const stale = keys.filter((x) => !String(x).startsWith(STILL_VERSION + ':'));
  const extra = keys.length - stale.length - 24;
  for (const x of [...stale, ...keys.filter((x) => String(x).startsWith(STILL_VERSION + ':')).slice(0, Math.max(0, extra))]) await run('readwrite', (s) => s.delete(x));
}
