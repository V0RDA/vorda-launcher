// Палитра сборки для ИИ-строителя v2 (services/ai-builder/V2-FORMAT.md §1): блоки модов этой сборки, чтобы сцена
// строилась из них. Вид блока — та же сборка, что у 3D-правки (ядро: studio_world_preview kind "look"): по форме модели
// и имени — вид (full, log, slab…), цвета — средние по текстуре, текстура — PNG 16×16. Ваниль не шлём: она есть всегда.
import type { BlockLook, Look } from '$lib/museum/api';
import { banned } from './edits';

export type PaletteKind = 'full' | 'log' | 'slab' | 'stairs' | 'fence' | 'wall' | 'pane' | 'glass' | 'leaves' | 'cross' | 'carpet' | 'lantern' | 'light';
export interface PaletteBlock {
  id: string;
  kind: PaletteKind;
  forms?: { slab?: string; stairs?: string };
  light: number;
  colors: { side: string; top?: string };
  tex?: { side: string; top?: string };
}
export interface Palette {
  pack: string;
  loader: string;
  blocks: PaletteBlock[];
}

export const MAX_BLOCKS = 200;
/** Тело запроса до 600 КБ — с запасом на описание и поля. */
export const MAX_BODY = 560_000;
const MAX_TEX = 4096;

const ID = /^[a-z0-9_.-]{1,80}:[a-z0-9_./-]{1,80}$/;
// Что строитель всё равно не поставит красиво: руды, техника, жидкости, порталы, кровати, головы
const SKIP = /(^|_)ore$|_ore_|^raw_|portal|fluid|_bucket$|_bed$|_head$|_skull$|spawner|infested|_sapling$|_crop$|_seeds$|^potted_|_wall_(sign|torch|banner|hanging_sign)$/;

/** Вид блока по имени, затем по форме модели (null — не годится для постройки). */
export function kindOf(id: string, look?: BlockLook): PaletteKind | null {
  const n = id.split(':')[1] ?? '';
  if (!ID.test(id) || banned(id) || SKIP.test(n)) return null;
  if (n.endsWith('_slab')) return 'slab';
  if (n.endsWith('_stairs')) return 'stairs';
  if (n.endsWith('_fence')) return 'fence';
  if (/_wall$/.test(n)) return 'wall';
  if (/_pane$|_bars$/.test(n)) return 'pane';
  if (n.endsWith('_carpet')) return 'carpet';
  if (/leaves$/.test(n)) return 'leaves';
  if (/lantern$/.test(n)) return 'lantern';
  if (/glass$/.test(n)) return 'glass';
  if (/(^|_)(lamp|light|glowstone|froglight|shroomlight)$/.test(n)) return 'light';
  if (/(_log|_wood|_stem|_hyphae|_pillar)$/.test(n)) return 'log';
  if (!look || look.kind === 'air' || look.kind === 'color' || look.kind === 'liquid') return null;
  if (look.kind === 'cross') return 'cross';
  const full = look.parts.length === 1 && look.parts[0].from.every((v) => v <= 0.01) && look.parts[0].to.every((v) => v >= 15.99) && look.parts[0].faces.every(Boolean);
  return full ? (look.translucent ? 'glass' : 'full') : null;
}

/** Ступени и плиты того же материала: `x_bricks` → `x_brick_slab`, `x_planks` → `x_slab`, `x_block` → `x_slab`. */
export function formsOf(id: string, all: Set<string>): { slab?: string; stairs?: string } | undefined {
  const [ns, n] = id.split(':');
  const bases = [n, n.replace(/s$/, ''), n.replace(/_planks$/, ''), n.replace(/_block$/, ''), n.replace(/_bricks$/, '_brick'), n.replace(/_tiles$/, '_tile')];
  const find = (suffix: string) => bases.map((b) => `${ns}:${b}_${suffix}`).find((x) => all.has(x));
  const slab = find('slab'),
    stairs = find('stairs');
  return slab || stairs ? { ...(slab ? { slab } : {}), ...(stairs ? { stairs } : {}) } : undefined;
}

const ORDER: PaletteKind[] = ['full', 'log', 'glass', 'leaves', 'light', 'lantern', 'fence', 'wall', 'pane', 'carpet', 'slab', 'stairs', 'cross'];

/** Кандидаты для запроса вида: блоки модов, похожие на строительные, — с запасом (вид отсеет лишнее). */
export function candidates(blocks: string[], max = 600): string[] {
  const mods = blocks.filter((b) => !b.startsWith('minecraft:') && ID.test(b) && !SKIP.test(b.split(':')[1]) && !banned(b));
  // плиты и ступени уйдут в формы — их вид не нужен
  return mods.filter((b) => !/_(slab|stairs)$/.test(b)).slice(0, max);
}

/** Выбор до 200 блоков: сначала полные и брёвна, потом стекло, листва, свет, ограды…; формы — у своих основ. */
export function choose(ids: string[], looks: (BlockLook | undefined)[], all: Set<string>, max = MAX_BLOCKS): { id: string; kind: PaletteKind; forms?: { slab?: string; stairs?: string }; at: number }[] {
  const rows = ids.map((id, at) => ({ id, at, kind: kindOf(id, looks[at]) })).filter((r): r is { id: string; at: number; kind: PaletteKind } => !!r.kind);
  rows.sort((a, b) => ORDER.indexOf(a.kind) - ORDER.indexOf(b.kind) || a.id.localeCompare(b.id));
  return rows.slice(0, max).map((r) => {
    const forms = r.kind === 'full' || r.kind === 'log' ? formsOf(r.id, all) : undefined;
    return forms ? { ...r, forms } : r;
  });
}

const hex = (r: number, g: number, b: number) => '#' + [r, g, b].map((v) => Math.round(v).toString(16).padStart(2, '0')).join('');

/** Текстура (data URL) → средний цвет и PNG 16×16 base64 (первый кадр анимации). */
async function sample(url: string, tint: number | null): Promise<{ color: string; png: string } | null> {
  if (!url.startsWith('data:image/png;base64,')) return null;
  const img = new Image();
  await new Promise<void>((res, rej) => {
    img.onload = () => res();
    img.onerror = () => rej(new Error('png'));
    img.src = url;
  }).catch(() => null);
  if (!img.width) return null;
  const cv = document.createElement('canvas');
  cv.width = cv.height = 16;
  const g = cv.getContext('2d', { willReadFrequently: true });
  if (!g) return null;
  g.imageSmoothingEnabled = false;
  g.drawImage(img, 0, 0, img.width, Math.min(img.width, img.height), 0, 0, 16, 16);
  const px = g.getImageData(0, 0, 16, 16).data;
  let r = 0,
    gg = 0,
    b = 0,
    n = 0;
  for (let i = 0; i < px.length; i += 4)
    if (px[i + 3] > 128) {
      r += px[i];
      gg += px[i + 1];
      b += px[i + 2];
      n++;
    }
  if (!n) return null;
  const t = tint === null ? [1, 1, 1] : [((tint >> 16) & 255) / 255, ((tint >> 8) & 255) / 255, (tint & 255) / 255];
  const png = cv.toDataURL('image/png').slice('data:image/png;base64,'.length);
  return { color: hex((r / n) * t[0], (gg / n) * t[1], (b / n) * t[2]), png };
}

/** Палитра сборки. look(ids) — вид блоков (ядро); пусто — у сборки нет модов или игра не скачана. */
export async function buildPalette(blocks: string[], pack: string, loader: string, look: (ids: string[]) => Promise<Look | null>): Promise<Palette | null> {
  const ids = candidates(blocks);
  if (!ids.length) return null;
  const lk = await look(ids).catch(() => null);
  if (!lk) return null;
  const all = new Set(blocks);
  const out: PaletteBlock[] = [];
  let size = 200;
  for (const r of choose(ids, lk.blocks, all)) {
    const b = lk.blocks[r.at];
    const faces = b?.parts[0]?.faces ?? [];
    const sideFace = faces[2] ?? faces.find(Boolean) ?? null;
    const topFace = faces[0] ?? null;
    const side = sideFace ? await sample(lk.textures[sideFace.tex] ?? '', sideFace.tint ? b.tint : null) : null;
    if (!side) continue;
    const top = topFace && topFace.tex !== sideFace?.tex ? await sample(lk.textures[topFace.tex] ?? '', topFace.tint ? b.tint : null) : null;
    const block: PaletteBlock = { id: r.id, kind: r.kind, light: r.kind === 'light' || r.kind === 'lantern' ? 15 : 0, colors: top ? { side: side.color, top: top.color } : { side: side.color } };
    if (r.forms) block.forms = r.forms;
    const tex = { side: side.png, ...(top ? { top: top.png } : {}) };
    const texLen = tex.side.length + (tex.top?.length ?? 0);
    // текстуры — пока помещаемся в тело запроса; дальше только цвета (рендер их и так берёт)
    if (tex.side.length <= MAX_TEX && (tex.top?.length ?? 0) <= MAX_TEX && size + texLen < MAX_BODY - 40_000) {
      block.tex = tex;
      size += texLen;
    }
    size += 200;
    out.push(block);
  }
  return out.length ? { pack: pack.slice(0, 80), loader, blocks: out } : null;
}
