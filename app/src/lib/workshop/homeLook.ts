// Образ из Мастерской для персонажа на главной: скин и плащ, которые игрок надел (localStorage vorda.workshop.look).
// Каталог вещей грузится лениво; если чего-то нет — скин по умолчанию, без плаща.
import { skinUrl } from './skins';
import { capeTexture } from './texture';
import type { Look } from './look';

type Row = [string, string, string, string, string, string, string, Record<string, unknown>?];

export async function homeLook(): Promise<{ skin: string; cape: string | null; slim: boolean }> {
  let look: Partial<Look> | null = null;
  try {
    look = JSON.parse(localStorage.getItem('vorda.workshop.look') || 'null');
  } catch {
    look = null;
  }
  const fallback = { skin: '/skins/arcanist.png', cape: '/skins/cape-sakura.png', slim: false };
  if (!look) return fallback;
  const slim = look.model === 'slim';
  if (look.skin === 'custom' && look.customSkin) return { skin: look.customSkin, cape: await capeOf(look.cape), slim };
  const rows = await loadRows();
  // «Скин аккаунта» (29.11): его текстуры у лаунчера нет — показываем базовый скин, как раньше при explorer
  if (look.skin === 'account') return { skin: skinUrl({ id: 'account', m: 'png', p: '' }), cape: await capeOf(look.cape, rows), slim };
  const s = rows.find((r) => r[0] === 'skin' && r[1] === look!.skin);
  return { skin: s ? skinUrl({ id: s[1], m: s[5], p: s[6] }) : fallback.skin, cape: await capeOf(look.cape, rows), slim };
}

let rowsP: Promise<Row[]> | null = null;
function loadRows(): Promise<Row[]> {
  rowsP ??= import('./catalog.json').then((m) => (m.default as unknown as { rows: Row[] }).rows).catch(() => []);
  return rowsP;
}
async function capeOf(id: string | undefined, rows?: Row[]): Promise<string | null> {
  if (!id || id === 'none') return null;
  const r = (rows ?? (await loadRows())).find((x) => x[0] === 'cape' && x[1] === id);
  return r ? capeTexture(r[5], r[6]) : null;
}
