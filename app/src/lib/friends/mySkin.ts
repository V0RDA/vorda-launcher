// Свой актуальный скин — на сайт (06.12): друзья видят на карточках и в профиле ту голову, что у тебя сейчас.
// Что надето: образ Мастерской (свой PNG, скин VORDA из каталога, VORDA Skin+ поверх своего PNG); «скин аккаунта» —
// скин входа Microsoft или Ely.by (ссылку сайт забирает сам с их серверов); без лицензии и без образа — по умолчанию.
// Отправляется только при изменении (отпечаток в localStorage), в свободное время браузера.
import { call } from '../bridge';

const KEY = 'vorda.skin.published';

type Payload = { png?: string; url?: string; slim: boolean; skinplus: Record<string, unknown> | null } | null;

/** PNG текстуры как base64 (через canvas: без метаданных; 64×64 или 64×32) */
async function pngOf(src: string): Promise<string | null> {
  const img = new Image();
  img.src = src;
  await img.decode();
  if (img.naturalWidth !== 64 || (img.naturalHeight !== 64 && img.naturalHeight !== 32)) return null;
  const c = document.createElement('canvas');
  c.width = 64;
  c.height = img.naturalHeight;
  c.getContext('2d')!.drawImage(img, 0, 0);
  const b64 = c.toDataURL('image/png').replace(/^data:image\/png;base64,/, '');
  return b64.length * 0.75 <= 16 * 1024 ? b64 : null;
}

/** Что надето сейчас — в виде запроса к сайту */
export async function currentSkin(): Promise<Payload> {
  const [{ readLook }, { homeLook }, sp] = await Promise.all([import('../workshop/homeWear'), import('../workshop/homeLook'), import('../skins/skinplus')]);
  const look = readLook();
  const slim = look?.model === 'slim';
  if (look?.skin && look.skin !== 'account') {
    const src = look.skin === 'custom' && look.customSkin ? look.customSkin : (await homeLook()).skin;
    const png = await pngOf(src).catch(() => null);
    if (png) {
      // Skin+ надевается поверх своего PNG — его выбор едет вместе со скином
      const plus = look.skinPlus && look.customSkin ? sp.toWire({ ...sp.EMPTY, ...(look.skinPlus as object), acc: ((look.skinPlus as { acc?: string[] }).acc ?? []), colors: ((look.skinPlus as { colors?: object }).colors ?? {}) } as never) : null;
      return { png, slim, skinplus: plus };
    }
  }
  // «скин аккаунта»: вход Microsoft или Ely.by — ссылку на текстуру сайт заберёт сам
  const acc = await call('game_accounts').then((l) => l.find((a) => a.active) ?? null).catch(() => null);
  if (acc && acc.kind !== 'offline' && acc.skinUrl && /^https?:\/\/(textures\.minecraft\.net|([\w-]+\.)?ely\.by)\//i.test(acc.skinUrl)) return { url: acc.skinUrl, slim: acc.slim, skinplus: null };
  return null;
}

async function digest(s: string): Promise<string> {
  const b = await crypto.subtle.digest('SHA-256', new TextEncoder().encode(s));
  return [...new Uint8Array(b)].map((x) => x.toString(16).padStart(2, '0')).join('');
}

let running: Promise<void> | null = null;
/** Отправить свой скин, если он поменялся с прошлого раза (для этого аккаунта VORDA) */
export function publishMySkin(me: string | null | undefined): Promise<void> {
  if (running) return running;
  running = (async () => {
    if (!me) return;
    const body = await currentSkin().catch(() => undefined);
    if (body === undefined) return;
    const print = me + '|' + (await digest(JSON.stringify(body)));
    if (localStorage.getItem(KEY) === print) return;
    await call('skin_publish', body);
    localStorage.setItem(KEY, print);
  })()
    .catch(() => {})
    .finally(() => (running = null));
  return running;
}
