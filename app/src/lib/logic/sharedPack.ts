// «Друг поделился сборкой» (29.11, жалоба 23d1dc22: «друг не может прислать сборку, а я не могу её установить»).
// Сайт хранит ссылку playvorda.ru/p/<код> в одном из трёх видов (site/lib/service.mjs cleanSharedPack):
//   custom  — своя сборка: версия, загрузчик и моды (проект Modrinth/CurseForge);
//   catalog — сборка целиком: CurseForge/Modrinth (тот же файл) или сборка VORDA (/packs/ru/<id>.mrpack);
//   recipe  — так делился старый лаунчер 1.x: сборка каталога и/или точные файлы модов.
// Лаунчер 2.0 понимал только custom — ссылки 1.x и сборки CurseForge/Modrinth ставились пустыми и падали.
import type { Loader, SharedPack } from '../bridge/types';
import type { CatalogKind, ItemRef } from '../bridge/content';

const LOADERS: Record<string, Loader> = { forge: 'Forge', neoforge: 'NeoForge', fabric: 'Fabric', quilt: 'Quilt', vanilla: 'Vanilla' };
type Raw = Record<string, unknown>;
const str = (x: unknown) => (typeof x === 'string' ? x : typeof x === 'number' && Number.isFinite(x) ? String(x) : '');
/** «forge-47.4.0» → Forge */
export function loaderOf(x: unknown): Loader | null {
  const k = str(x).toLowerCase().split('-')[0];
  return LOADERS[k] ?? null;
}
const kindOf = (x: unknown): SharedPack['items'][number]['kind'] => (x === 'shader' || x === 'shaderpack' ? 'shader' : x === 'resourcepack' ? 'resourcepack' : 'mod');
const CF = /^\d{1,9}$/;
const MR = /^[A-Za-z0-9]{6,12}$/;

function catalogOf(c: Raw | null): SharedPack['catalog'] {
  if (!c) return null;
  const source = c.source === 'curseforge' ? 'curseforge' : c.source === 'modrinth' ? 'modrinth' : null;
  const projectId = str(c.projectId);
  if (!source || !(source === 'curseforge' ? CF : MR).test(projectId)) return null;
  const fileId = str(c.fileId);
  return { source, projectId, fileId: fileId && (source === 'curseforge' ? /^\d{1,10}$/ : MR).test(fileId) ? fileId : null };
}

/** Ответ сайта GET pack-links/<код> → то, что показывает и ставит лаунчер. null — ссылка пустая или чужого вида. */
export function parseSharedPack(code: string, pack: unknown): SharedPack | null {
  if (!pack || typeof pack !== 'object') return null;
  const p = pack as Raw;
  const base = { code, name: str(p.name).slice(0, 80) || 'Сборка друга', minecraft: '', loader: null as Loader | null, catalogId: null as string | null, catalog: null as SharedPack['catalog'], items: [] as SharedPack['items'], manual: 0 };
  if (p.kind === 'catalog' && p.source === 'vorda') {
    const id = /^\/packs\/ru\/([a-z0-9-]{2,60})\.mrpack$/.exec(str(p.projectId))?.[1];
    return id ? { ...base, catalogId: id } : null;
  }
  if (p.kind === 'catalog') {
    const catalog = catalogOf(p);
    return catalog ? { ...base, catalog } : null;
  }
  if (p.kind === 'recipe' && p.recipe && typeof p.recipe === 'object') {
    const r = p.recipe as Raw;
    const files = Array.isArray(r.files) ? (r.files as Raw[]) : [];
    const items = files
      .filter((f) => (f.source === 'curseforge' ? CF : MR).test(str(f.projectId)))
      .map((f) => ({ name: str(f.path).replace(/^mods\//, '').replace(/\.jar$/i, ''), kind: 'mod' as const, source: (f.source === 'curseforge' ? 'curseforge' : 'modrinth') as 'curseforge' | 'modrinth', projectId: str(f.projectId), ...(/^[a-f0-9]{40}$/i.test(str(f.sha1)) ? { sha1: str(f.sha1).toLowerCase() } : {}) }));
    const catalog = catalogOf(r.catalog && typeof r.catalog === 'object' ? (r.catalog as Raw) : null);
    const out = { ...base, name: str(r.name).slice(0, 80) || base.name, minecraft: str(r.minecraft), loader: loaderOf(r.loader), catalog, items: catalog ? [] : items, manual: catalog ? 0 : files.length - items.length };
    // 30.11: и сборка без модов — достаточно версии и загрузчика (гость создаст такую же)
    return out.catalog || out.items.length || (out.minecraft && out.loader) ? out : null;
  }
  // custom (и старое поле catalogId — на всякий случай)
  const items = (Array.isArray(p.items) ? (p.items as Raw[]) : [])
    .filter((i) => (i.source === 'curseforge' ? CF : MR).test(str(i.projectId)))
    .map((i) => ({ name: str(i.name).slice(0, 80) || str(i.projectId), kind: kindOf(i.kind), source: (i.source === 'curseforge' ? 'curseforge' : 'modrinth') as 'curseforge' | 'modrinth', projectId: str(i.projectId) }));
  const catalogId = /^[a-z0-9-]{2,120}$/.test(str(p.catalogId)) ? str(p.catalogId) : null;
  if (!items.length && !catalogId) return null;
  return { ...base, minecraft: str(p.minecraft), loader: loaderOf(p.loader), catalogId, items };
}

/** Сборка CurseForge/Modrinth по ссылке vorda://pack/cf-<id> | mr-<id> (так делился лаунчер 2.0.0). */
export function catalogRef(id: string): SharedPack['catalog'] {
  const m = /^(cf|mr)-([a-z0-9]{1,20})$/i.exec(id);
  if (!m) return null;
  return catalogOf({ source: m[1].toLowerCase() === 'cf' ? 'curseforge' : 'modrinth', projectId: m[2] });
}

/** Моды своей сборки → позиции для catalog_build (план ядра сам добавит зависимости и проверит совместимость). */
export function shareItemRefs(items: SharedPack['items']): ItemRef[] {
  const seen = new Set<string>();
  const out: ItemRef[] = [];
  for (const i of items) {
    const key = `${i.source === 'curseforge' ? 'cf' : 'mr'}:${i.projectId}`;
    if (seen.has(key)) continue;
    seen.add(key);
    // 30.11: точная версия, как у друга (SHA-1 файла из рецепта; только Modrinth) — ядро возьмёт ровно её
    const sha1 = (i as { sha1?: string }).sha1;
    out.push({ key, kind: i.kind as CatalogKind, title: i.name || null, ...(sha1 && i.source !== 'curseforge' ? { sha1 } : {}) });
  }
  return out.slice(0, 300); // как catalog_build ядра
}

/** Подпись под названием: «Minecraft 1.20.1 · Forge · 42 мода», «Сборка с CurseForge». */
export function sharedPackLine(p: SharedPack, plural: (n: number, f: [string, string, string]) => string): string {
  if (p.catalog) return p.catalog.source === 'curseforge' ? 'Сборка с CurseForge — поставим целиком' : 'Сборка с Modrinth — поставим целиком';
  if (p.catalogId) return 'Сборка из каталога VORDA';
  const mods = p.items.filter((i) => i.kind === 'mod').length;
  return [p.minecraft && `Minecraft ${p.minecraft}`, p.loader, `${mods} ${plural(mods, ['мод', 'мода', 'модов'])}`].filter(Boolean).join(' · ');
}

/** Ссылка на сборку в тексте сообщения (чат друзей): playvorda.ru/p/<код> или /discover/<id каталога>. */
export function packLinkIn(text: string): { kind: 'share'; code: string } | { kind: 'pack'; id: string } | null {
  const p = /(?:https?:\/\/)?(?:www\.)?playvorda\.ru\/p\/([A-Za-z0-9_-]{22})(?![A-Za-z0-9_-])/.exec(text);
  if (p) return { kind: 'share', code: p[1] };
  const d = /(?:https?:\/\/)?(?:www\.)?playvorda\.ru\/discover\/([a-z0-9-]{1,120})(?![a-z0-9-])/.exec(text);
  if (!d) return null;
  return catalogRef(d[1]) ? { kind: 'share', code: d[1] } : { kind: 'pack', id: d[1] };
}
