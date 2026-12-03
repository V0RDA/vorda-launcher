// Мок каталога для браузерного превью (`npm run dev` без Tauri). Ищет в настоящем Modrinth (открытое API, CORS),
// без сети — встроенные примеры. CurseForge в превью выключен: ключ живёт только в ядре/на сайте.
// Логика совместимости здесь упрощённая (MC + загрузчик); настоящая — в ядре (`content_catalog.rs`).
import type {
  BuildProgress, CatalogKind, Compat, ContentApi, ContentHit, ContentPage, ContentPlan, ContentProject, ContentQuery, ContentSet,
  ContentTarget, ContentVersion, ItemRef, PlanItem, ServerCore, Addon, AddonList, Featured,
} from './content';
import majorList from '../content/major-mods.json';
import { decodeEntities } from '../content/logic';

const MR = 'https://api.modrinth.com/v2';
const PLUGIN_PLATFORMS: Record<string, string[]> = {
  paper: ['paper', 'spigot', 'bukkit'],
  purpur: ['purpur', 'paper', 'spigot', 'bukkit'],
  folia: ['folia'],
  velocity: ['velocity'],
  bungeecord: ['bungeecord', 'waterfall'],
};
const SERVER = Object.keys(PLUGIN_PLATFORMS);
const LOADERS = ['fabric', 'forge', 'neoforge', 'quilt', 'babric', 'legacy-fabric', 'ornithe', 'iris', 'optifine', 'canvas', 'vanilla', 'datapack', 'minecraft', 'paper', 'purpur', 'folia', 'spigot', 'bukkit', 'velocity', 'bungeecord', 'waterfall', 'sponge', 'liteloader', 'modloader', 'rift'];

function fits(loader: string, mc: string): string[] {
  if (loader === 'quilt') return ['quilt', 'fabric'];
  if (loader === 'neoforge' && mc === '1.20.1') return ['neoforge', 'forge'];
  return ['fabric', 'forge', 'neoforge'].includes(loader) ? [loader] : [];
}
const shaderMod = (loader: string, mc: string) =>
  ['fabric', 'quilt'].includes(loader) || (loader === 'neoforge' && mc !== '1.20.1') ? 'iris' : loader === 'forge' && ['1.16.5', '1.18.2', '1.19.2', '1.20.1'].includes(mc) ? 'oculus' : null;

/** Как shader_support ядра (03.12): где нет Iris/Oculus — OptiFine (Forge и Minecraft без модов; Fabric 1.14–1.15 — OptiFabric). */
const ofPossible = (loader: string, mc: string) => {
  const [a, b] = mc.split('.').map(Number);
  return (loader === 'forge' || loader === 'vanilla') && (a > 1 || b >= 7);
};
const shaderSupport = (t: ContentTarget) => (t.optifine && ['forge', 'vanilla', 'fabric'].includes(t.loader) ? 'optifine' : (shaderMod(t.loader, t.minecraft) ?? (ofPossible(t.loader, t.minecraft) ? 'optifine' : null)));
const needsOptiFine = (t: ContentTarget) => !t.optifine && shaderSupport(t) === 'optifine';

export function mockCompat(kind: CatalogKind, loaders: string[], versions: string[], t: ContentTarget): Compat | null {
  const c = (status: Compat['status'], reason: string, needs: string[] = []): Compat => ({ status, reason, needs });
  const mcOk = versions.includes(t.minecraft);
  const server = SERVER.includes(t.loader);
  if (kind === 'modpack') return null;
  if (kind === 'plugin') {
    if (!server)
      return fits(t.loader, t.minecraft).some((l) => loaders.includes(l))
        ? mcOk ? c('ok', 'Есть версия-мод — заработает в твоём мире и у друзей через VORDA Link') : c('no', `Нет версии для Minecraft ${t.minecraft}`)
        : c('no', 'Только для сервера Paper: версии-мода под твою сборку нет — в обычном мире не запустится.');
    if (!PLUGIN_PLATFORMS[t.loader].some((p) => loaders.includes(p))) return c('no', 'Плагин не для этого ядра.');
    return mcOk || ['velocity', 'bungeecord'].includes(t.loader) ? c('ok', 'Подходит') : c('warning', `Автор не отметил ${t.minecraft} — обычно работает`);
  }
  if (kind === 'shader') {
    const s = shaderSupport(t);
    if (s === 'optifine') {
      if (loaders.length && !loaders.includes('optifine')) return c('no', 'Шейдер только для Iris — а здесь шейдеры работают через OptiFine');
      return t.optifine ? c('ok', 'Подходит — работает через OptiFine') : c('needs', 'Нужен OptiFine — включим сами (скачается с optifine.net)', ['optifine']);
    }
    return s ? c('needs', s === 'oculus' ? 'Нужен Oculus — добавим сами (или включи OptiFine в настройках сборки)' : 'Нужен Iris — добавим сами', [s]) : c('no', 'Для этой версии и загрузчика нет мода шейдеров (Iris, Oculus или OptiFine).');
  }
  if (kind === 'resourcepack') return mcOk || !versions.length ? c('ok', 'Подходит') : c('warning', 'Сделан для другой версии — может выглядеть иначе');
  if (server) return c('no', 'Моды не работают на сервере плагинов.');
  if (!mcOk) return c('no', `Нет версии для Minecraft ${t.minecraft}`);
  if (fits(t.loader, t.minecraft).some((l) => loaders.includes(l))) return c('ok', 'Подходит');
  if (loaders.includes('datapack')) return c('warning', 'Датапак — ставится в мир');
  return c('no', `Только для ${loaders.filter((l) => l !== 'datapack').join(', ')}`);
}

async function mr<T>(path: string): Promise<T> {
  const r = await fetch(MR + path, { headers: { Accept: 'application/json' } });
  if (r.status === 404) throw new Error('Не найдено на Modrinth.');
  if (!r.ok) throw new Error(`Modrinth не ответил (HTTP ${r.status}).`);
  return r.json() as Promise<T>;
}

interface MrHit {
  project_id: string; slug: string; title: string; description: string; author: string; icon_url: string | null; downloads: number;
  date_modified: string; categories: string[]; display_categories?: string[]; versions: string[]; project_type: string;
  client_side?: string; server_side?: string;
}
function hitOf(h: MrHit, kind: CatalogKind): ContentHit {
  const all = [...new Set([...(h.categories ?? []), ...(h.display_categories ?? [])])];
  const type = h.project_type === 'mod' ? kind : (h.project_type as CatalogKind);
  return {
    key: `mr:${h.project_id}`,
    kind: type,
    title: h.title,
    summary: h.description,
    authors: [h.author],
    icon: h.icon_url,
    downloads: h.downloads,
    updated: h.date_modified,
    categories: all.filter((x) => !LOADERS.includes(x)),
    loaders: all.filter((x) => LOADERS.includes(x)),
    gameVersions: h.versions ?? [],
    sources: [{ source: 'modrinth', id: h.project_id, slug: h.slug, url: `https://modrinth.com/${kind}/${h.slug}`, downloads: h.downloads }],
    compat: null,
    clientSide: h.client_side ?? null,
    serverSide: h.server_side ?? null,
  };
}

function facets(q: ContentQuery): string[][] {
  const f = [[`project_type:${q.kind}`]];
  const t = q.target;
  const only = !!t && q.onlyCompatible !== false;
  if (t) {
    let ls: string[] = [];
    if ((q.kind === 'mod' || q.kind === 'datapack') && !SERVER.includes(t.loader)) ls = fits(t.loader, t.minecraft);
    if (q.kind === 'datapack') ls.push('datapack');
    if (q.kind === 'plugin' && SERVER.includes(t.loader)) ls = PLUGIN_PLATFORMS[t.loader];
    if (ls.length) f.push(ls.map((l) => `categories:${l}`));
    if (only && t.minecraft && q.kind !== 'shader' && !['velocity', 'bungeecord'].includes(t.loader)) f.push([`versions:${t.minecraft}`]);
  }
  const g = q.category ? MR_GENRES[`${q.kind}:${q.category}`] : undefined;
  if (g) {
    if (g.cats.length) f.push(g.cats.map((c) => `categories:${c}`));
  } else if (q.category) f.push([`categories:${q.category}`]);
  return f;
}

/** Жанры ресурспаков и шейдеров на Modrinth — как `GENRES` в ядре (CurseForge-часть в превью не нужна). */
const MR_GENRES: Record<string, { cats: string[]; text?: string }> = {
  'resourcepack:vanilla-plus': { cats: ['vanilla-like', 'tweaks'] },
  'resourcepack:realistic': { cats: ['realistic'] },
  'resourcepack:medieval': { cats: ['themed'], text: 'medieval' },
  'resourcepack:pvp': { cats: ['combat'] },
  'resourcepack:cartoon': { cats: [], text: 'cartoon' },
  'resourcepack:minimal': { cats: ['simplistic'] },
  'shader:realistic': { cats: ['realistic', 'semi-realistic'] },
  'shader:potato': { cats: ['potato', 'low'] },
  'shader:vanilla-plus': { cats: ['vanilla-like'] },
  'shader:fantasy': { cats: ['fantasy'] },
  'shader:cinematic': { cats: ['screenshot', 'path-tracing'] },
  'shader:cartoon': { cats: ['cartoon'] },
};

const EMPTY_SOURCES = { modrinth: { state: 'ok' as const, message: null }, curseforge: { state: 'off' as const, message: 'В браузерном превью CurseForge выключен — в лаунчере он работает через ядро.' } };

async function search(q: ContentQuery): Promise<ContentPage> {
  const t0 = performance.now();
  const page = q.page ?? 0;
  if (q.kind === 'plugin' && q.target?.loader === 'vanilla')
    return { items: [], total: 0, page, pages: 0, stale: false, sources: EMPTY_SOURCES, notice: 'В чистом Minecraft плагины не работают. Выбери сборку с загрузчиком (покажем плагины с версией-модом) или сервер Paper.', tookMs: 0 };
  // Карты — только CurseForge, а он в превью выключен
  if (q.kind === 'world')
    return { items: [], total: 0, page, pages: 0, stale: false, sources: { modrinth: { state: 'off', message: 'На Modrinth карт нет — карты берём с CurseForge.' }, curseforge: EMPTY_SOURCES.curseforge }, notice: 'Карты есть только на CurseForge — в браузерном превью он выключен, в лаунчере карты появятся здесь.', tookMs: 0 };
  const asMod = q.kind === 'plugin' && !!q.target && !SERVER.includes(q.target.loader);
  const sort = q.sort ?? (q.text ? 'relevance' : 'downloads');
  const size = asMod ? 100 : 20;
  const params = new URLSearchParams({ facets: JSON.stringify(facets(q)), index: sort, offset: String(page * size), limit: String(size) });
  const gText = q.category ? MR_GENRES[`${q.kind}:${q.category}`]?.text : undefined;
  if (q.text || gText) params.set('query', q.text || gText!);
  try {
    const r = await mr<{ hits: MrHit[]; total_hits: number }>(`/search?${params}`);
    let items = r.hits.map((h) => hitOf(h, q.kind));
    if (q.target) {
      items = items.map((h) => ({ ...h, compat: mockCompat(h.kind, h.loaders, h.gameVersions, q.target!) }));
      if (q.onlyCompatible !== false) items = items.filter((h) => h.compat?.status !== 'no');
    }
    return { items, total: r.total_hits, page, pages: Math.ceil(r.total_hits / size), stale: false, sources: EMPTY_SOURCES, notice: items.length ? null : 'Ничего не нашлось.', tookMs: Math.round(performance.now() - t0) };
  } catch {
    const items = SAMPLE.filter((h) => h.kind === q.kind && (!q.text || h.title.toLowerCase().includes(q.text.toLowerCase()))).map((h) => ({
      ...h,
      compat: q.target ? mockCompat(h.kind, h.loaders, h.gameVersions, q.target) : null,
    }));
    return {
      items, total: items.length, page, pages: 1, stale: true,
      sources: { modrinth: { state: 'error', message: 'Нет связи с Modrinth — показываем сохранённое.' }, curseforge: EMPTY_SOURCES.curseforge },
      notice: items.length ? null : 'Нет связи с Modrinth.', tookMs: 0,
    };
  }
}

interface MrVersion { id: string; project_id: string; name: string; version_number: string; game_versions: string[]; loaders: string[]; version_type: ContentVersion['type']; date_published: string; downloads: number; files: { filename: string; size: number; primary: boolean }[]; dependencies: { project_id: string | null; version_id: string | null; dependency_type: string }[] }
const versionOf = (v: MrVersion): ContentVersion => {
  const f = v.files.find((x) => x.primary) ?? v.files[0];
  return {
    id: v.id, project: `mr:${v.project_id}`, name: v.name, number: v.version_number, gameVersions: v.game_versions, loaders: v.loaders, type: v.version_type,
    published: v.date_published, downloads: v.downloads, fileName: f?.filename ?? null, size: f?.size ?? 0,
    dependencies: v.dependencies.filter((d) => d.project_id).map((d) => ({ key: `mr:${d.project_id}`, kind: d.dependency_type })),
  };
};

function wanted(kind: CatalogKind, t: ContentTarget): string[] {
  if (kind === 'shader') return ['iris', 'optifine'];
  if (kind === 'resourcepack') return [];
  if (kind === 'plugin') return PLUGIN_PLATFORMS[t.loader] ?? [];
  return [...fits(t.loader, t.minecraft), ...(kind === 'datapack' ? ['datapack'] : [])];
}

function best(vs: ContentVersion[], kind: CatalogKind, t: ContentTarget): ContentVersion | null {
  const w = wanted(kind, t);
  const strict = kind !== 'resourcepack' && kind !== 'shader';
  const ok = vs.filter((v) => (!strict || v.gameVersions.includes(t.minecraft)) && (!w.length || v.loaders.some((l) => w.includes(l))));
  return ok.find((v) => v.type === 'release') ?? ok[0] ?? null;
}

async function project(key: string, target?: ContentTarget | null): Promise<ContentProject> {
  const id = key.replace(/^mr:/, '');
  const [p, vs, members] = await Promise.all([
    mr<Record<string, unknown> & { gallery: { url: string; title: string | null }[]; license: { id: string; name: string } }>(`/project/${id}`),
    mr<MrVersion[]>(`/project/${id}/version`),
    mr<{ user: { username: string } }[]>(`/project/${id}/members`).catch(() => []),
  ]);
  const kind = (p.project_type === 'mod' && (p.loaders as string[]).every((l) => SERVER.includes(l) || ['spigot', 'bukkit'].includes(l)) ? 'plugin' : p.project_type) as CatalogKind;
  const hit = hitOf({ ...(p as unknown as MrHit), project_id: p.id as string, author: '', versions: p.game_versions as string[], date_modified: p.updated as string, display_categories: p.loaders as string[] }, kind);
  hit.authors = members.map((m) => m.user.username).slice(0, 6);
  const versions = vs.map(versionOf);
  const b = target ? best(versions, kind, target) : null;
  if (target) hit.compat = mockCompat(kind, hit.loaders, hit.gameVersions, target);
  let dependencies: ContentProject['dependencies'] = [];
  const deps = b?.dependencies.filter((d) => d.kind === 'required' || d.kind === 'incompatible') ?? [];
  if (deps.length) {
    const names = await mr<{ id: string; title: string }[]>(`/projects?ids=${encodeURIComponent(JSON.stringify(deps.map((d) => d.key.slice(3))))}`).catch(() => []);
    dependencies = deps.map((d) => ({ key: d.key, kind: d.kind, title: names.find((n) => `mr:${n.id}` === d.key)?.title ?? d.key.slice(3) }));
  }
  const links = [{ label: 'Страница на Modrinth', url: hit.sources[0].url }];
  for (const [label, field] of [['Исходный код', 'source_url'], ['Сообщить об ошибке', 'issues_url'], ['Вики', 'wiki_url'], ['Discord', 'discord_url']] as const)
    if (typeof p[field] === 'string') links.push({ label, url: p[field] as string });
  return {
    ...hit,
    body: plain(String(p.body ?? '')),
    gallery: (p.gallery ?? []).slice(0, 12).map((g) => ({ url: g.url, title: g.title })),
    license: p.license?.id === 'LicenseRef-All-Rights-Reserved' ? 'Все права у автора' : p.license?.name || p.license?.id || null,
    links,
    versions: target ? [...versions].sort((a, z) => Number(z.gameVersions.includes(target.minecraft)) - Number(a.gameVersions.includes(target.minecraft))).slice(0, 60) : versions.slice(0, 60),
    best: b?.id ?? null,
    dependencies,
  };
}

/** Упрощённое «Markdown → текст» для превью (в ядре — `plain_text`). */
export function plain(md: string): string {
  return decodeEntities(md.replace(/<[^>]+>/g, ''))
    .replace(/!\[[^\]]*\]\([^)]*\)/g, '')
    .replace(/\[([^\]]*)\]\([^)]*\)/g, '$1')
    .replace(/[*`#]|__/g, '')
    .replace(/\n{3,}/g, '\n\n')
    .trim()
    .slice(0, 8000);
}

const SETS: Record<string, { title: string; text: string; icon: string; fabric: string[]; forge: string[]; kind?: CatalogKind }> = {
  optimization: { title: 'Оптимизация', text: 'Больше FPS и меньше памяти — проверенный рецепт VORDA', icon: 'bolt', fabric: ['ferrite-core', 'modernfix', 'lithium', 'sodium', 'entityculling'], forge: ['ferrite-core', 'modernfix', 'embeddium', 'entityculling'] },
  create: { title: 'Create и аддоны', text: 'Строишь механизмы, заводы и поезда', icon: 'wrench', fabric: ['create-fabric', 'createaddition', 'create-steam-n-rails', 'create-big-cannons'], forge: ['create', 'createaddition', 'create-steam-n-rails', 'create-enchantment-industry', 'create-big-cannons'] },
  magic: { title: 'Магия', text: 'Изучаешь заклинания, ритуалы и магические машины', icon: 'sparkles', fabric: ['wizards', 'spectrum', 'enchancement', 'botania'], forge: ['ars-nouveau', 'irons-spells-n-spellbooks', 'occultism', 'forbidden-arcanus', 'botania'] },
  adventure: { title: 'Приключения', text: 'Исследуешь новые биомы, данжи и крепости', icon: 'globe', fabric: ['terralith', 'when-dungeons-arise', 'yungs-better-dungeons', 'yungs-better-strongholds', 'dungeons-and-taverns', 'waystones'], forge: ['terralith', 'when-dungeons-arise', 'yungs-better-dungeons', 'yungs-better-strongholds', 'dungeons-and-taverns', 'waystones'] },
  qol: { title: 'Удобства', text: 'Рецепты, подсказки, миникарта и удобный инвентарь', icon: 'star', fabric: ['jei', 'jade', 'appleskin', 'mouse-tweaks', 'controlling', 'xaeros-minimap'], forge: ['jei', 'jade', 'appleskin', 'mouse-tweaks', 'controlling', 'xaeros-minimap'] },
  shaders: { title: 'Шейдеры', text: 'Красивый свет, тени и вода — Complementary + Iris/Oculus', icon: 'sun', fabric: ['sodium', 'complementary-reimagined'], forge: ['complementary-reimagined'], kind: 'shader' },
};

const MOCK_ALTS = [['jei', 'emi', 'rei'], ['xaeros-minimap', 'journeymap'], ['jade', 'wthit'], ['sodium', 'embeddium'], ['mouse-tweaks', 'inventory-profiles-next'], ['dynamic-fps', 'fpsreducer'], ['immediatelyfast', 'exordium'], ['appleskin', 'overflowing-bars']];

async function plan({ target, items }: { target?: ContentTarget | null; items: ItemRef[] }): Promise<ContentPlan> {
  const t = target ?? { minecraft: '1.21.1', loader: 'fabric' };
  const out: PlanItem[] = [];
  const added: PlanItem[] = [];
  const seen = new Set<string>();
  const queue: { ref: ItemRef; user: boolean; by?: string }[] = items.map((ref) => ({ ref, user: true }));
  if (items.some((i) => i.kind === 'shader')) {
    const m = shaderSupport(t) === 'optifine' ? null : shaderMod(t.loader, t.minecraft);
    if (m && !items.some((i) => i.key === `mr:${m}`)) queue.push({ ref: { key: `mr:${m}`, kind: 'mod', title: m === 'iris' ? 'Iris' : 'Oculus' }, user: false, by: 'шейдеров' });
  }
  // Как ядро (28.11): версии — волнами параллельно, а не по одному
  const vcache = new Map<string, Promise<ContentVersion[]>>();
  const versionsOf = (ref: ItemRef) => {
    const w = wanted(ref.kind, t);
    const q = new URLSearchParams();
    if (w.length) q.set('loaders', JSON.stringify(w));
    if (ref.kind === 'mod' || ref.kind === 'datapack') q.set('game_versions', JSON.stringify([t.minecraft]));
    const url = `/project/${ref.key.slice(3)}/version?${q}`;
    if (!vcache.has(url)) vcache.set(url, mr<MrVersion[]>(url).then((l) => l.map(versionOf)));
    return vcache.get(url)!;
  };
  // До 300 узлов, как PLAN_NODES в ядре: «полная сборка» VORDA AI — до 150 модов и их зависимости
  for (let n = 0; n < queue.length && n < 300; n++) {
    const { ref, user, by } = queue[n];
    const base: PlanItem = { key: ref.key, title: ref.title ?? '', kind: ref.kind, status: 'ok', reason: 'Подходит', requiredBy: by ? [by] : [], version: null, fileName: null, size: 0, source: 'modrinth', install: true };
    // Плагин в клиентскую сборку — его версия-мод (если есть)
    if (ref.kind === 'plugin' && !SERVER.includes(t.loader)) ref.kind = base.kind = 'mod';
    let vs: ContentVersion[] = [];
    // волна: следующие 48 из очереди уже в пути, пока разбираем этот
    for (const x of queue.slice(n + 1, n + 48)) void versionsOf(x.ref).catch(() => null);
    try {
      vs = await versionsOf(ref);
    } catch (e) {
      out.push({ ...base, status: 'no', reason: (e as Error).message, install: false });
      continue;
    }
    const v = best(vs, ref.kind, t);
    const key = v?.project ?? ref.key;
    if (seen.has(key)) continue;
    seen.add(key);
    if (!v) {
      (user ? out : added).push({ ...base, status: 'no', reason: items.find((i) => i.key === ref.key)?.kind === 'plugin' ? `Это плагин только для сервера: версии-мода под ${t.loader} ${t.minecraft} нет` : `Нет версии для Minecraft ${t.minecraft}`, install: false });
      continue;
    }
    const item: PlanItem = { ...base, key, version: v.number, fileName: v.fileName, size: v.size };
    if (ref.kind === 'datapack' && v.loaders.every((l) => l === 'datapack')) Object.assign(item, { status: 'warning', reason: 'Ставится в мир — добавишь после первого запуска', install: false });
    if (!user) Object.assign(item, { status: 'dependency', reason: `Нужен${by ? ` для ${by}` : ' для работы'} — добавим сами` });
    (user ? out : added).push(item);
    for (const d of v.dependencies) if (d.kind === 'required' && !seen.has(d.key)) queue.push({ ref: { key: d.key, kind: 'mod' }, user: false, by: item.title });
  }
  const ids = [...new Set([...out, ...added].map((p) => p.key.slice(3)))];
  const names = await mr<{ id: string; slug: string; title: string; icon_url?: string | null }[]>(`/projects?ids=${encodeURIComponent(JSON.stringify(ids))}`).catch(() => []);
  for (const p of [...out, ...added]) {
    const n = names.find((x) => `mr:${x.id}` === p.key || `mr:${x.slug}` === p.key);
    if (!p.title) p.title = n?.title ?? p.key.slice(3);
    if (n?.icon_url) p.icon = n.icon_url; // как ядро 28.11: иконка из того же пакетного запроса
  }
  // Как ядро (content_catalog.rs ALTERNATIVES): не подходит — равноценный аналог с версией под цель (владелец 27.11)
  for (const p of out.filter((x) => x.status === 'no' && x.kind === 'mod')) {
    const slug = names.find((x) => `mr:${x.id}` === p.key || `mr:${x.slug}` === p.key)?.slug ?? p.key.slice(3);
    const row = MOCK_ALTS.find((r) => r.includes(slug));
    for (const alt of row?.filter((x) => x !== slug) ?? []) {
      const q = new URLSearchParams({ loaders: JSON.stringify(wanted('mod', t)), game_versions: JSON.stringify([t.minecraft]) });
      const v = best((await mr<MrVersion[]>(`/project/${alt}/version?${q}`).catch(() => [])).map(versionOf), 'mod', t);
      if (!v) continue;
      const title = (await mr<{ title: string }>(`/project/${alt}`).catch(() => null))?.title ?? alt;
      p.alternative = { key: v.project, title, version: v.number };
      break;
    }
  }
  const install = [...added, ...out].filter((p) => p.install).map((p) => ({ key: p.key, kind: p.kind, title: p.title }));
  // OptiFine не на Modrinth: в плане строкой, в установку не идёт — ядро включит его само после шейдеров
  if (needsOptiFine(t) && out.some((p) => p.kind === 'shader' && p.install))
    added.push({ key: 'optifine', title: 'OptiFine', kind: 'mod', status: 'dependency', reason: 'Нужен для шейдеров — включим сами (скачается с optifine.net)', requiredBy: [], version: null, fileName: null, size: 0, source: null, install: true });
  const bad = out.filter((p) => p.status === 'no').length;
  return {
    items: out, added, install, ok: !bad,
    sizeBytes: [...out, ...added].filter((p) => p.install).reduce((s, p) => s + p.size, 0),
    message: bad ? `Не подходит: ${bad}. Убери или замени — остальное соберётся.` : `Всё подходит: ${out.length}${added.length ? ` + ${added.length} добавим сами` : ''}.`,
  };
}

async function sets(t: ContentTarget): Promise<ContentSet[]> {
  if (SERVER.includes(t.loader) || t.loader === 'vanilla') return [];
  const fab = ['fabric', 'quilt'].includes(t.loader);
  const list = Object.entries(SETS).filter(([id]) => id !== 'shaders' || shaderSupport(t));
  return Promise.all(
    list.map(async ([id, s]) => {
      const slugs = fab ? s.fabric : s.forge;
      const items: ItemRef[] = slugs.map((x) => ({ key: `mr:${x}`, kind: x === 'complementary-reimagined' ? 'shader' : (s.kind && x !== 'sodium' ? s.kind : 'mod') }));
      const p = await plan({ target: t, items }).catch(() => null);
      const fitsN = p ? p.items.filter((i) => i.install).length : 0;
      const bad = p ? p.items.filter((i) => i.status === 'no').map((i) => i.title) : [];
      return {
        id, title: s.title, text: s.text, icon: s.icon,
        items: p ? items.map((it, i) => ({ ...it, title: p.items[i]?.title })).filter((_, i) => p.items[i]?.install !== false) : items,
        fits: fitsN, deps: p?.added.length ?? 0, sizeBytes: p?.sizeBytes ?? 0,
        note: !p ? 'Нет связи — проверим позже' : fitsN === 0 ? `Под Minecraft ${t.minecraft} этого набора пока нет` : bad.length ? `Не выйдет для этой версии: ${bad.join(', ')}` : null,
      };
    }),
  );
}

const listeners = new Set<(p: BuildProgress) => void>();
async function build(slug: string, items: ItemRef[]): Promise<string> {
  const jobId = `build-${Date.now()}`;
  const state: BuildProgress = { jobId, slug, done: 0, total: items.length, current: null, finished: false, results: [], error: null };
  void (async () => {
    for (const it of items) {
      state.current = it.title ?? it.key;
      listeners.forEach((l) => l({ ...state }));
      await new Promise((r) => setTimeout(r, 260));
      state.done++;
      // ?build=java — как скриншот владельца 27.11: часть модов отказала по Java, одна — заменена аналогом (ядро: build → alternatives_of)
      const mode = new URLSearchParams(location.search).get('build');
      const n = state.done;
      if (mode === 'java' && n % 3 === 1) state.results.push({ key: it.key, title: it.title ?? it.key, ok: false, message: 'Сборка не изменена: Fabric API требует Java >=25, а в сборке 21. ' + (it.title ?? '') + ' требует Java >=25, а в сборке 21.' });
      else if (mode === 'java' && n === 2) state.results.push({ key: it.key, title: it.title ?? it.key, ok: true, message: 'Заменён на EMI: нет версии для этой игры', replacedBy: 'EMI' });
      else if (mode === 'java' && n === 5) state.results.push({ key: it.key, title: it.title ?? it.key, ok: false, message: 'Нет версии для Minecraft 26.3 · Fabric' });
      else state.results.push({ key: it.key, title: it.title ?? it.key, ok: true, message: 'Добавлен' });
      listeners.forEach((l) => l({ ...state, results: [...state.results] }));
    }
    state.current = null;
    state.finished = true;
    listeners.forEach((l) => l({ ...state, results: [...state.results] }));
  })();
  return jobId;
}

async function serverCores(minecraft?: string | null): Promise<ServerCore[]> {
  const v = ['1.21.4', '1.21.1', '1.20.6', '1.20.4', '1.20.1', '1.19.4', '1.18.2', '1.16.5'];
  const cores: ServerCore[] = [
    { id: 'paper', title: 'Paper', text: 'Плагины, быстрый и стабильный — выбор по умолчанию', versions: v, plugins: true, mods: false, recommended: true },
    { id: 'purpur', title: 'Purpur', text: 'Paper с дополнительными настройками геймплея', versions: v, plugins: true, mods: false, recommended: false },
    { id: 'folia', title: 'Folia', text: 'Многопоточный, для большого онлайна; только плагины с отметкой Folia', versions: ['1.21.4', '1.20.6', '1.20.4', '1.20.1'], plugins: true, mods: false, recommended: false },
    { id: 'velocity', title: 'Velocity', text: 'Прокси: объединяет несколько серверов в сеть', versions: ['3.4.0'], plugins: true, mods: false, recommended: false },
    { id: 'fabric', title: 'Fabric-сервер', text: 'Моды вместо плагинов — серверная часть сборки Fabric', versions: v, plugins: false, mods: true, recommended: false },
  ];
  return minecraft ? cores.map((c) => ({ ...c, versions: c.id === 'velocity' ? c.versions : c.versions.filter((x) => x === minecraft) })) : cores;
}

/**
 * Аддоны к моду (L23) — как в ядре: кандидаты поиском Modrinth («<мод> addon» и «<мод>»), у каждого — версия под цель
 * и обязательная зависимость на базовый мод. Курируемый список ядра (packs/addons.json) здесь не нужен: в превью
 * CurseForge выключен, а Modrinth-аддоны и так находятся поиском.
 */
async function addons(key: string, title: string, t: ContentTarget): Promise<AddonList> {
  const empty = (notice: string): AddonList => ({ base: key, items: [], checked: 0, notice });
  if (!key.startsWith('mr:')) return empty('В превью аддоны ищем только на Modrinth.');
  try {
    const baseId = (await mr<{ id: string }>(`/project/${key.slice(3)}`)).id;
    const q = (text: string) => search({ kind: 'mod', text, target: t, onlyCompatible: true, sort: 'relevance' });
    const pages = await Promise.all([q(`${title} addon`), q(title)]);
    const seen = new Set<string>([key, `mr:${baseId}`]);
    const cands = pages.flatMap((p) => p.items).filter((h) => !seen.has(h.key) && (seen.add(h.key), true)).slice(0, 24);
    const w = wanted('mod', t);
    const qs = new URLSearchParams({ loaders: JSON.stringify(w), game_versions: JSON.stringify([t.minecraft]) });
    const checked = await Promise.all(
      cands.map(async (h): Promise<Addon | null> => {
        const vs = (await mr<MrVersion[]>(`/project/${h.key.slice(3)}/version?${qs}`).catch(() => [] as MrVersion[])).map(versionOf);
        const v = best(vs, 'mod', t);
        if (!v || !v.dependencies.some((d) => d.kind === 'required' && d.key === `mr:${baseId}`)) return null;
        return { key: h.key, title: h.title, summary: h.summaryRu ?? h.summary, icon: h.icon, authors: h.authors, downloads: h.downloads, source: 'modrinth', url: h.sources[0]?.url ?? null, version: v.number, curated: false };
      }),
    );
    const items = checked.filter((a): a is Addon => !!a).sort((a, b) => b.downloads - a.downloads);
    return { base: key, items, checked: cands.length, notice: items.length ? null : `Под Minecraft ${t.minecraft} аддонов к этому моду не нашли.` };
  } catch (e) {
    return empty((e as Error).message);
  }
}

/** Основные моды (как `major_mods` в ядре): Modrinth по списку id, ручные описания из major-mods.json. */
async function featured(t: ContentTarget | null): Promise<Featured> {
  const list = majorList.mods as { mr: string | null; cf: number | null; ru: string }[];
  const fab = !!t && ['fabric', 'quilt'].includes(t.loader);
  const ids = list.map((m) => m.mr).filter((x): x is string => !!x);
  const params = new URLSearchParams({ facets: JSON.stringify([ids.map((i) => `project_id:${i}`)]), limit: '100', index: 'downloads' });
  const r = await mr<{ hits: MrHit[] }>(`/search?${params}`).catch(() => ({ hits: [] as MrHit[] }));
  const major: ContentHit[] = [];
  for (const m of list) {
    if ((m.mr === 'Xbc0uyRg' && !fab) || (m.mr === 'LNytGWDc' && fab)) continue;
    const h = r.hits.find((x) => x.project_id === m.mr);
    if (!h) continue;
    const hit = { ...hitOf(h, 'mod'), summaryRu: m.ru };
    if (t) hit.compat = mockCompat('mod', hit.loaders, hit.gameVersions, t);
    if (!t || hit.compat?.status !== 'no') major.push(hit);
  }
  return { major, addons: [] };
}

export const mockContent: ContentApi = {
  search,
  project,
  sets,
  // Цель — из сборки мок-библиотеки (версия и загрузчик), как это делает ядро по vorda-instance.json.
  target: async (slug) => {
    const { call } = await import('./index');
    const i = (await call('library_list')).find((x) => x.slug === slug);
    if (!i) throw new Error('Сборка не найдена.');
    return { minecraft: i.version, loader: i.loader.toLowerCase(), loaderVersion: i.loaderVersion, connector: false };
  },
  plan,
  build,
  cancel: async () => true,
  onBuild: async (cb) => (listeners.add(cb), () => listeners.delete(cb)),
  serverCores,
  addons,
  featured,
  rename: async () => {},
  onNotes: async () => () => {},
  installModpack: async () => {},
};

/** Встроенные примеры для превью без сети (реальные проекты Modrinth, данные на ноябрь 2026). */
const SAMPLE: ContentHit[] = [
  ['AANobbMI', 'sodium', 'Sodium', 'The fastest and most compatible rendering optimization mod for Minecraft.', 'jellysquid3', 'mod', ['fabric', 'neoforge', 'quilt'], ['optimization'], 95_000_000],
  ['u6dRKJwZ', 'jei', 'Just Enough Items', 'View Items and Recipes', 'mezz', 'mod', ['fabric', 'forge', 'neoforge'], ['library', 'utility'], 40_000_000],
  ['LNytGWDc', 'create', 'Create', 'Aesthetic Technology that empowers the Player', 'simibubi', 'mod', ['forge', 'neoforge'], ['technology'], 20_000_000],
  ['8oi3bsk5', 'terralith', 'Terralith', 'Explore almost 100 new biomes consisting of both realism and light fantasy.', 'Starmute', 'datapack', ['datapack', 'fabric', 'forge', 'neoforge', 'quilt'], ['worldgen'], 15_000_000],
  ['HVnmMxH1', 'complementary-reimagined', 'Complementary Shaders - Reimagined', 'Enhances the visuals of Minecraft while keeping the original feeling.', 'EminGT', 'shader', ['iris', 'optifine'], ['vanilla-like'], 30_000_000],
  ['Vebnzrzj', 'luckperms', 'LuckPerms', 'A permissions plugin for Minecraft servers.', 'Luck', 'plugin', ['paper', 'spigot', 'bukkit', 'velocity', 'bungeecord', 'folia'], ['management'], 2_000_000],
].map(([id, slug, title, summary, author, kind, loaders, cats, dl]) => ({
  key: `mr:${id}`, kind: kind as CatalogKind, title: title as string, summary: summary as string, authors: [author as string], icon: null, downloads: dl as number,
  updated: '2026-10-01T00:00:00Z', categories: cats as string[], loaders: loaders as string[], gameVersions: ['1.20.1', '1.21.1', '1.21.4'],
  sources: [{ source: 'modrinth' as const, id: id as string, slug: slug as string, url: `https://modrinth.com/${kind}/${slug}`, downloads: dl as number }],
  compat: null, clientSide: null, serverSide: null,
}));
