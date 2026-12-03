// L26 (OWNER 22.11): VORDA AI в конструкторе «Собрать свою» — «Добавить ещё» к текущей корзине карточками.
// Кандидаты — проверенные правила (оптимизация под загрузчик, карта, инвентарь, рецепты, поддержка шейдеров,
// аддоны к модам корзины), затем ТА ЖЕ проверка, что у корзины (L23): поиск только совместимых под версию и
// загрузчик (`catalog_search` onlyCompatible) и план ядра (`content_plan`) вместе с корзиной — что не встанет или
// уже есть, не показываем. Ввод текста не нужен; «попросить своими словами» — свёрнуто, это обычный поиск.
import type { IconName } from '../icons/icons';
import type { CatalogKind, ContentApi, ContentHit, ContentTarget, PlanItem } from '../bridge/content';
import { ruQueries } from './ruQuery';

export interface Why {
  icon: IconName;
  label: string;
}
export interface Suggestion {
  key: string;
  kind: CatalogKind;
  title: string;
  icon: string | null;
  why: Why[];
}
/** Кандидат по правилам: slug на Modrinth, как называется, зачем. */
export interface Candidate {
  slug: string;
  title: string;
  why: Why[];
  /** Группа: из одной группы — не больше одного (одна карта, один просмотрщик рецептов) */
  group: string;
}
export interface CartLike {
  key: string;
  kind: CatalogKind;
  title: string;
}

const OPT: Why = { icon: 'bolt', label: 'Больше FPS' };
const MEM: Why = { icon: 'memory', label: 'Меньше памяти' };

const has = (cart: CartLike[], re: RegExp) => cart.some((c) => re.test(c.title) || re.test(c.key));
const RENDER = /sodium|embeddium|rubidium|optifine|nvidium|magnesium/i;
const MAP = /xaero|journeymap|voxelmap|map ?atlases|antique atlas|ftb chunks/i;
const RECIPES = /\bjei\b|just enough items|\bemi\b|\brei\b|roughly enough/i;
const INV = /mouse ?tweaks|inventory (profiles|tweaks)|item ?scroller/i;
const SHADER_MOD = /\biris\b|oculus/i;

/** Версия ≥ нужной («1.20.1» ≥ «1.19»). */
function atLeast(mc: string, min: string): boolean {
  const a = mc.split('.').map(Number);
  const b = min.split('.').map(Number);
  for (let i = 0; i < 3; i++) if ((a[i] ?? 0) !== (b[i] ?? 0)) return (a[i] ?? 0) > (b[i] ?? 0);
  return true;
}

/** Кандидаты по правилам — без сети. Только то, чего в корзине ещё нет и что имеет смысл для загрузчика/версии. */
export function candidates(t: Pick<ContentTarget, 'minecraft' | 'loader'>, cart: CartLike[]): Candidate[] {
  const loader = String(t.loader).toLowerCase();
  if (!['fabric', 'quilt', 'forge', 'neoforge'].includes(loader)) return [];
  const fabricish = loader === 'fabric' || loader === 'quilt';
  const mc = t.minecraft;
  const out: Candidate[] = [];
  if (!has(cart, RENDER)) {
    if (fabricish || (loader === 'neoforge' && atLeast(mc, '1.21'))) out.push({ slug: 'sodium', title: 'Sodium', why: [OPT], group: 'render' });
    else if (atLeast(mc, '1.16.5')) out.push({ slug: 'embeddium', title: 'Embeddium', why: [OPT], group: 'render' });
  }
  if (!has(cart, /modernfix/i) && atLeast(mc, '1.16')) out.push({ slug: 'modernfix', title: 'ModernFix', why: [MEM, { icon: 'clock', label: 'Быстрый запуск' }], group: 'modernfix' });
  if (!has(cart, /ferrite/i) && atLeast(mc, '1.16')) out.push({ slug: 'ferrite-core', title: 'FerriteCore', why: [MEM], group: 'ferrite' });
  if (fabricish && !has(cart, /lithium|canary|radium/i)) out.push({ slug: 'lithium', title: 'Lithium', why: [OPT, { icon: 'server', label: 'Быстрый мир' }], group: 'lithium' });
  if (!has(cart, MAP)) out.push({ slug: 'xaeros-minimap', title: "Xaero's Minimap", why: [{ icon: 'map', label: 'Карта' }], group: 'map' });
  if (!has(cart, RECIPES)) out.push(fabricish ? { slug: 'emi', title: 'EMI', why: [{ icon: 'list', label: 'Рецепты' }], group: 'recipes' } : { slug: 'jei', title: 'Just Enough Items', why: [{ icon: 'list', label: 'Рецепты' }], group: 'recipes' });
  if (!has(cart, INV)) out.push({ slug: 'mouse-tweaks', title: 'Mouse Tweaks', why: [{ icon: 'chest', label: 'Инвентарь' }], group: 'inventory' });
  // Шейдеры в корзине, а мода для них нет — без него они не включатся
  // (как shader_mod ядра: Oculus — только Forge 1.16.5–1.20.1 и NeoForge 1.20.1; где его нет — шейдеры через
  // OptiFine, его план ядра включит сам — с Modrinth предлагать нечего, 03.12)
  if (cart.some((c) => c.kind === 'shader') && !has(cart, SHADER_MOD) && !has(cart, /optifine/i)) {
    const iris = (fabricish && atLeast(mc, '1.16')) || (loader === 'neoforge' && atLeast(mc, '1.21'));
    const oculus = (loader === 'forge' && atLeast(mc, '1.16.5') && !atLeast(mc, '1.20.2')) || (loader === 'neoforge' && mc === '1.20.1');
    if (iris || oculus) out.push({ slug: iris ? 'iris' : 'oculus', title: iris ? 'Iris' : 'Oculus', why: [{ icon: 'sparkles', label: 'Нужно для шейдеров' }], group: 'shaders' });
  }
  // Сначала то, что нужно корзине (шейдеры), потом остальное по порядку правил
  return out.sort((a, b) => (b.group === 'shaders' ? 1 : 0) - (a.group === 'shaders' ? 1 : 0));
}

/** Моды корзины, к которым стоит искать аддоны (большие базы с экосистемой). */
export const ADDON_BASES = /^(create|farmer'?s delight|tinkers'? construct|botania|mekanism|ars nouveau|applied energistics 2|iron'?s spells|alex'?s mobs|cobblemon|supplementaries|immersive engineering)/i;

/** Подходящая карточка поиска под кандидата: slug в источнике Modrinth или совпадение названия. */
export function matchHit(c: Candidate, hits: ContentHit[]): ContentHit | null {
  const norm = (s: string) => s.toLowerCase().replace(/[^a-z0-9]/g, '');
  return hits.find((h) => h.sources.some((s) => s.slug === c.slug)) ?? hits.find((h) => norm(h.title) === norm(c.title)) ?? null;
}

/** Что из кандидатов пропускает план ядра вместе с корзиной: «встанет» и ещё не в сборке. dependency — корзина
 *  и так подтянет его сама, present — уже есть, warning/no — сомнительно или не встанет. */
export function passesPlan(item: PlanItem | undefined): boolean {
  return !!item && (item.status === 'ok' || item.status === 'bridge');
}

type Api = Pick<ContentApi, 'search' | 'plan' | 'addons'>;

/**
 * Подсказки «Добавить ещё»: правила → поиск совместимых → аддоны к базам корзины → план ядра вместе с корзиной.
 * Ошибка сети у одного кандидата не роняет остальные.
 */
export async function suggest(api: Api, t: ContentTarget, cart: CartLike[], limit = 8): Promise<Suggestion[]> {
  const inCart = new Set(cart.map((c) => c.key));
  const list = candidates(t, cart);
  const found = await Promise.all(
    list.map(async (c) => {
      const page = await api.search({ kind: 'mod', text: c.title, target: t, onlyCompatible: true, sort: 'relevance' }).catch(() => null);
      const hit = page ? matchHit(c, page.items) : null;
      return hit && !inCart.has(hit.key) && hit.compat?.status !== 'no' ? ({ key: hit.key, kind: 'mod', title: hit.title, icon: hit.icon, why: c.why } as Suggestion) : null;
    }),
  );
  const out: Suggestion[] = found.filter((x): x is Suggestion => !!x);
  // Аддоны к двум базам корзины — уже проверены ядром «точно встанет» (L23)
  for (const base of cart.filter((c) => c.kind === 'mod' && ADDON_BASES.test(c.title)).slice(0, 2)) {
    const r = await api.addons(base.key, base.title, t).catch(() => null);
    for (const a of (r?.items ?? []).filter((x) => !inCart.has(x.key)).slice(0, 2)) out.push({ key: a.key, kind: 'mod', title: a.title, icon: a.icon, why: [{ icon: 'puzzle', label: `Аддон к ${base.title}` }] });
  }
  const uniq = out.filter((s, i) => out.findIndex((x) => x.key === s.key) === i).slice(0, limit + 4);
  if (!uniq.length) return [];
  // Та же проверка, что у корзины: план ядра вместе с ней
  const plan = await api.plan({ target: t, items: [...cart.map(({ key, kind, title }) => ({ key, kind, title })), ...uniq.map(({ key, kind, title }) => ({ key, kind, title }))], slug: null }).catch(() => null);
  if (!plan) return [];
  return uniq.filter((s) => passesPlan(plan.items.find((p) => p.key === s.key))).slice(0, limit);
}

/**
 * «Попросить своими словами»: просьба → английские запросы (ruQuery.ts: «рюкзаки, пещеры» → backpack, caves — раньше
 * уходила одной русской строкой, и Modrinth не находил ничего), поиск совместимого по каждому, по кругу, + план.
 */
export async function suggestByText(api: Api, t: ContentTarget, cart: CartLike[], text: string, limit = 6): Promise<Suggestion[]> {
  const q = text.trim();
  if (q.length < 2) return [];
  const queries = ruQueries(q);
  if (!queries.length) return [];
  const inCart = new Set(cart.map((c) => c.key));
  const pages = await Promise.all(queries.map((text) => api.search({ kind: 'mod', text, target: t, onlyCompatible: true, sort: 'relevance' }).catch(() => null)));
  if (pages.every((p) => !p)) throw new Error('Нет связи с каталогом.');
  const mixed: { hit: ContentHit; query: string }[] = [];
  for (let i = 0; i < 10; i++) pages.forEach((p, n) => p?.items[i] && mixed.push({ hit: p.items[i], query: queries[n] }));
  const seen = new Set<string>();
  const found = mixed.filter(({ hit: h }) => !inCart.has(h.key) && h.compat?.status !== 'no' && !h.categories.includes('library') && !seen.has(h.key) && (seen.add(h.key), true));
  const hits = found.map((f) => f.hit).slice(0, limit + 2);
  if (!hits.length) return [];
  const plan = await api.plan({ target: t, items: [...cart.map(({ key, kind, title }) => ({ key, kind, title })), ...hits.map((h) => ({ key: h.key, kind: h.kind, title: h.title }))], slug: null }).catch(() => null);
  return hits
    .filter((h) => !plan || passesPlan(plan.items.find((p) => p.key === h.key)))
    .slice(0, limit)
    .map((h) => ({ key: h.key, kind: h.kind, title: h.title, icon: h.icon, why: [{ icon: 'search' as IconName, label: queries.length > 1 ? `По запросу: ${found.find((f) => f.hit.key === h.key)?.query}` : 'По запросу' }] }));
}
