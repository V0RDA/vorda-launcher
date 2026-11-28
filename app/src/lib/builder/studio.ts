// Конструктор сборки во вкладке «Сборки» (OWNER-22-11, L7): шаги версия → загрузчик → что добавить.
// Здесь только чистая логика (тест — studio.test.ts): подсказки к версиям, какой загрузчик советовать,
// что сейчас за шаг и что будет после кнопки.
import type { Loader } from '../bridge/types';

export type StudioStep = 'version' | 'loader' | 'content';
export type ModLoader = Exclude<Loader, 'Vanilla'>;
export const MOD_LOADERS: ModLoader[] = ['Fabric', 'Forge', 'NeoForge', 'Quilt'];

/** Версии, с которых обычно начинают, и чем они хороши — без рекламы, по делу. */
export const POPULAR: { v: string; note: string }[] = [
  { v: '1.21.1', note: 'Свежие моды на NeoForge и Fabric' },
  { v: '1.20.1', note: 'Больше всего модов: Create, техника, магия' },
  { v: '1.19.2', note: 'Много больших сборок и аддонов' },
  { v: '1.18.2', note: 'Новые пещеры и горы, проверенные моды' },
  { v: '1.16.5', note: 'Классика: огромный выбор модов' },
  { v: '1.12.2', note: 'Старые легендарные моды' },
  { v: '1.7.10', note: 'Thaumcraft, IndustrialCraft 2 — классика модов, только Forge' },
];

export const LOADER_TEXT: Record<Loader, string> = {
  Fabric: 'Лёгкий и быстрый. Sodium, Iris и много модов на оптимизацию',
  Forge: 'Больше всего модов до 1.20.1: Create, техника, магия',
  NeoForge: 'Продолжение Forge. Большие новые моды выходят здесь',
  Quilt: 'Похож на Fabric и запускает его моды',
  Vanilla: 'Чистый Minecraft. Можно добавить ресурспаки',
};

/** «1.20.1» → [1, 20, 1]; снапшоты и мусор — null. */
export function parseMc(v: string): [number, number, number] | null {
  const m = /^(\d+)\.(\d+)(?:\.(\d+))?$/.exec(v.trim());
  return m ? [+m[1], +m[2], +(m[3] ?? 0)] : null;
}

export function cmpMc(a: string, b: string): number {
  const x = parseMc(a);
  const y = parseMc(b);
  if (!x || !y) return x ? -1 : y ? 1 : 0;
  return x[0] - y[0] || x[1] - y[1] || x[2] - y[2];
}

/**
 * Какой загрузчик советовать: на 1.20.2+ основные моды на NeoForge, на 1.20.1 и ниже — Forge.
 * Если советуемого для версии нет — первый из доступных, Fabric в приоритете.
 */
export function recommendLoader(mc: string, available: ModLoader[] | null = null): ModLoader | null {
  const p = parseMc(mc);
  const want: ModLoader = p && cmpMc(mc, '1.20.2') >= 0 ? 'NeoForge' : 'Forge';
  if (!available) return want;
  if (available.includes(want)) return want;
  return (['Fabric', 'Forge', 'NeoForge', 'Quilt'] as ModLoader[]).find((l) => available.includes(l)) ?? null;
}

/** Только релизы, новые первыми, без повторов. */
export function releases(list: string[]): string[] {
  return [...new Set(list.filter((v) => parseMc(v)))].sort((a, b) => cmpMc(b, a));
}

/** Плитки версий: новейший релиз (если его нет среди популярных) + популярные, которые есть у ядра. */
export function versionTiles(all: string[]): { v: string; note: string; tag?: string }[] {
  const rel = releases(all);
  const known = rel.length ? new Set(rel) : null;
  const tiles: { v: string; note: string; tag?: string }[] = POPULAR.filter((p) => !known || known.has(p.v)).map((p) => ({ ...p }));
  const newest = rel[0];
  if (newest && !tiles.some((t) => t.v === newest)) tiles.unshift({ v: newest, note: 'Самая новая игра, модов под неё пока меньше', tag: 'новая' });
  const top = tiles.find((t) => t.v === '1.20.1');
  if (top) top.tag = 'больше всего модов';
  return tiles;
}

/** Текущий шаг: первый незаполненный, а если всё выбрано — тот, что открыл игрок. */
export function stepOf(s: { version: string | null; loader: Loader | null; want: StudioStep }): StudioStep {
  if (!s.version) return 'version';
  if (!s.loader) return s.want === 'version' ? 'version' : 'loader';
  return s.want;
}

/** «Что дальше» — короткими шагами, что произойдёт по главной кнопке. */
export function nextSteps(s: { loader: Loader | null; files: number; sizeText: string | null; hasCart: boolean; bad?: number }): string[] {
  if (!s.loader) return ['Выбери версию и загрузчик', 'Добавь моды или готовый набор', 'Нажми «Собрать» — остальное сделаем сами'];
  if (s.bad) return [`Убери то, что не подходит к этой версии (${s.bad}) — или смени версию`, 'Создадим сборку и скачаем остальное', 'Проверим, что всё запустится — и можно играть'];
  const out = ['Создадим сборку в Библиотеке'];
  if (s.files > 0) out.push(`Скачаем ${s.files} ${s.files % 10 === 1 && s.files % 100 !== 11 ? 'файл' : [2, 3, 4].includes(s.files % 10) && ![12, 13, 14].includes(s.files % 100) ? 'файла' : 'файлов'}${s.sizeText ? ` (≈ ${s.sizeText})` : ''}`);
  else if (s.loader === 'Vanilla') out.push('Minecraft скачается при первом запуске');
  else if (!s.hasCart) out.push('Моды можно добавить и потом — во вкладке «Содержимое»');
  out.push('Проверим, что всё запустится — и можно играть');
  return out;
}

// ---------- Аддоны в корзине (OWNER-22-11, L23) ----------

/** Аддон в корзине помнит базовый мод: `from = 'addon:<ключ базы>'`. */
export const addonFrom = (baseKey: string) => `addon:${baseKey}`;
export const addonBase = (from: string): string | null => (from.startsWith('addon:') ? from.slice(6) : null);

/** Аддоны, чей базовый мод убрали из корзины: по базе — их ключи. */
export function orphans(cart: { key: string; from: string }[]): { base: string; keys: string[] }[] {
  const have = new Set(cart.map((c) => c.key));
  const out = new Map<string, string[]>();
  for (const c of cart) {
    const b = addonBase(c.from);
    if (b && !have.has(b)) out.set(b, [...(out.get(b) ?? []), c.key]);
  }
  return [...out].map(([base, keys]) => ({ base, keys }));
}

/** «forge-1.20.1-1.3.3», «CreateDragonsPlus-1.11.9.jar» → коротко для строки аддона. */
export function shortVersion(v: string | null): string {
  if (!v) return '';
  const s = v.replace(/\.jar$/i, '');
  return s.length > 22 ? `${s.slice(0, 21)}…` : s;
}

// ---------- Итог сборки (владелец 27.11: «итог сверху, проблемы сгруппированы и свёрнуты, кнопки внизу») ----------

export type ResultGroupId = 'replaced' | 'java' | 'version' | 'deps' | 'conflict' | 'other';
export interface ResultRow {
  key: string;
  title: string;
  ok: boolean;
  message: string;
  replacedBy?: string | null;
}
export interface ResultGroup {
  id: ResultGroupId;
  title: string;
  /** одна причина на группу — чтобы не повторять её у каждого мода */
  why: string;
  items: { key: string; title: string; text: string }[];
}

const GROUP_TITLE: Record<ResultGroupId, (n: number) => string> = {
  replaced: (n) => `${n} ${n === 1 ? 'мод заменён' : n < 5 ? 'мода заменены' : 'модов заменены'} равноценными`,
  java: (n) => `${n} — нужна другая версия Java`,
  version: (n) => `${n} — нет версии под эту игру`,
  deps: (n) => `${n} — не нашлась нужная библиотека`,
  conflict: (n) => `${n} — конфликт с другими модами`,
  other: (n) => `${n} — не встали по другой причине`,
};
const GROUP_WHY: Record<ResultGroupId, string> = {
  replaced: 'Оригинал не встаёт на эту версию — поставили мод, который делает то же самое.',
  java: 'Моды требуют более новую Java, чем у сборки. Обнови лаунчер — он сам поставит нужную Java.',
  version: 'У автора нет файла под эту версию Minecraft и загрузчик.',
  deps: 'Модам нужна библиотека, которой нет под эту версию.',
  conflict: 'Мод не уживается с тем, что уже в сборке.',
  other: '',
};

/** Первая фраза причины, без «Сборка не изменена:» — коротко для строки списка. */
export function shortWhy(message: string): string {
  const m = message.replace(/^Сборка не изменена:\s*/, '').trim();
  const first = (m.match(/^.*?[.!?](\s|$)/)?.[0] ?? m).trim().replace(/\.$/, '');
  return first.length > 140 ? first.slice(0, 139) + '…' : first;
}

export function groupOf(r: ResultRow): ResultGroupId | null {
  if (r.ok) return r.replacedBy ? 'replaced' : null;
  const m = r.message;
  if (/требует Java/i.test(m)) return 'java';
  if (/Нет версии|не для этой сборки|нет файла|под (Fabric|Forge|NeoForge|Quilt)|Minecraft \d/i.test(m)) return 'version';
  if (/Не хватает мода|зависимост|библиотек/i.test(m)) return 'deps';
  if (/конфликт|несовмест|ломает|не уживается/i.test(m)) return 'conflict';
  return 'other';
}

/** Итог: сколько встало, сколько заменено, проблемы по причинам (замены — первыми). */
export function summarizeBuild(results: ResultRow[]): { total: number; ok: number; replaced: number; failed: number; groups: ResultGroup[] } {
  const order: ResultGroupId[] = ['replaced', 'java', 'version', 'deps', 'conflict', 'other'];
  const by = new Map<ResultGroupId, ResultGroup>();
  for (const r of results) {
    const g = groupOf(r);
    if (!g) continue;
    if (!by.has(g)) by.set(g, { id: g, title: '', why: GROUP_WHY[g], items: [] });
    by.get(g)!.items.push({ key: r.key, title: r.title, text: g === 'replaced' ? `→ ${r.replacedBy}` : shortWhy(r.message) });
  }
  const groups = order.filter((id) => by.has(id)).map((id) => {
    const g = by.get(id)!;
    return { ...g, title: GROUP_TITLE[id](g.items.length) };
  });
  const ok = results.filter((r) => r.ok).length;
  return { total: results.length, ok, replaced: results.filter((r) => r.ok && r.replacedBy).length, failed: results.length - ok, groups };
}
