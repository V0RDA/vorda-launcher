import { describe, expect, it } from 'vitest';
import type { ContentHit, ContentPage, ContentPlan, ContentQuery, ItemRef, PlanItem } from '../bridge/content';
import { candidates, suggest, suggestByText, type CartLike } from './aiSuggest';

const hit = (slug: string, title: string, compat: 'ok' | 'no' = 'ok'): ContentHit => ({
  key: `mr:${slug.toUpperCase()}`,
  kind: 'mod',
  title,
  summary: '',
  authors: [],
  icon: null,
  downloads: 1,
  updated: null,
  categories: [],
  loaders: [],
  gameVersions: [],
  sources: [{ source: 'modrinth', id: slug.toUpperCase(), slug, url: '', downloads: 1 }],
  compat: { status: compat, reason: '', needs: [] },
  clientSide: null,
  serverSide: null,
});
const page = (items: ContentHit[]): ContentPage => ({ items, total: items.length, page: 0, pages: 1, stale: false, sources: { modrinth: { state: 'ok', message: null }, curseforge: { state: 'off', message: null } }, notice: null, tookMs: 1 });
const planItem = (r: ItemRef, status: PlanItem['status']): PlanItem => ({ key: r.key, title: r.title ?? '', kind: r.kind, status, reason: '', requiredBy: [], version: null, fileName: null, size: 0, source: 'modrinth', install: status !== 'no' });

/** Ядро-заглушка: поиск по названию из «каталога», план отклоняет то, что в deny. */
function fakeApi(catalog: ContentHit[], deny: string[] = [], seen: { plan?: ItemRef[] } = {}) {
  return {
    async search(q: ContentQuery) {
      return page(catalog.filter((h) => h.title.toLowerCase().includes((q.text ?? '').toLowerCase())));
    },
    async plan(a: { items: ItemRef[] }): Promise<ContentPlan> {
      seen.plan = a.items;
      return { items: a.items.map((r) => planItem(r, deny.includes(r.key) ? 'no' : 'ok')), added: [], sizeBytes: 0, ok: true, message: '', install: [] };
    },
    async addons(key: string, title: string) {
      return title === 'Create' ? { base: key, checked: 1, notice: null, items: [{ key: 'mr:CDP', title: 'Create Dragons Plus', summary: '', icon: null, authors: [], downloads: 1, source: 'modrinth' as const, url: null, version: '1.0', curated: true }] } : { base: key, items: [], checked: 0, notice: null };
    },
  };
}
const t = (loader: string, minecraft = '1.20.1') => ({ minecraft, loader });

describe('L26: подсказки «Добавить ещё» в конструкторе', () => {
  it('правила под загрузчик: Fabric — Sodium и EMI, Forge 1.20.1 — Embeddium и JEI; ванилла — ничего', () => {
    expect(candidates(t('fabric'), []).map((c) => c.slug)).toEqual(['sodium', 'modernfix', 'ferrite-core', 'lithium', 'xaeros-minimap', 'emi', 'mouse-tweaks']);
    expect(candidates(t('forge'), []).map((c) => c.slug)).toEqual(['embeddium', 'modernfix', 'ferrite-core', 'xaeros-minimap', 'jei', 'mouse-tweaks']);
    expect(candidates(t('neoforge', '1.21.1'), []).map((c) => c.slug)[0]).toBe('sodium');
    expect(candidates(t('vanilla'), [])).toEqual([]);
  });

  it('того, что уже в корзине, не советуем; шейдер без Iris/Oculus — первым «нужно для шейдеров»', () => {
    const cart: CartLike[] = [
      { key: 'mr:EMB', kind: 'mod', title: 'Embeddium' },
      { key: 'mr:JM', kind: 'mod', title: 'JourneyMap' },
      { key: 'mr:BSL', kind: 'shader', title: 'BSL Shaders' },
    ];
    const c = candidates(t('forge'), cart);
    expect(c[0]).toMatchObject({ slug: 'oculus', why: [{ label: 'Нужно для шейдеров' }] });
    // Forge 1.12.2: Oculus нет — шейдеры через OptiFine (его включает ядро), с Modrinth не советуем ничего (03.12)
    expect(candidates(t('forge', '1.12.2'), cart).map((x) => x.group)).not.toContain('shaders');
    expect(c.map((x) => x.group)).not.toContain('render');
    expect(c.map((x) => x.group)).not.toContain('map');
  });

  it('только совместимое и то, что пропустил план ядра вместе с корзиной; аддоны к Create', async () => {
    const catalog = [hit('sodium', 'Sodium'), hit('modernfix', 'ModernFix'), hit('ferrite-core', 'FerriteCore', 'no'), hit('lithium', 'Lithium'), hit('xaeros-minimap', "Xaero's Minimap"), hit('emi', 'EMI'), hit('mouse-tweaks', 'Mouse Tweaks')];
    const seen: { plan?: ItemRef[] } = {};
    const cart: CartLike[] = [{ key: 'mr:CREATE', kind: 'mod', title: 'Create' }];
    const r = await suggest(fakeApi(catalog, ['mr:LITHIUM'], seen), { minecraft: '1.20.1', loader: 'fabric' }, cart, 10);
    const titles = r.map((s) => s.title);
    expect(titles).toContain('Sodium');
    expect(titles).not.toContain('FerriteCore'); // несовместимо по поиску
    expect(titles).not.toContain('Lithium'); // план ядра: не встанет с корзиной
    expect(r.find((s) => s.title === 'Create Dragons Plus')?.why[0].label).toBe('Аддон к Create');
    expect(seen.plan?.[0].key).toBe('mr:CREATE'); // проверка — вместе с корзиной
    expect(r.every((s) => s.why.length >= 1 && s.why.length <= 2)).toBe(true);
  });

  it('уже в корзине — не советуется; сеть упала — пусто, без ошибки', async () => {
    const cart: CartLike[] = [{ key: 'mr:SODIUM', kind: 'mod', title: 'Sodium (fabric)' }];
    const r = await suggest(fakeApi([hit('sodium', 'Sodium')]), { minecraft: '1.20.1', loader: 'fabric' }, cart);
    expect(r.map((s) => s.title)).not.toContain('Sodium');
    const broken = { search: () => Promise.reject(new Error('нет сети')), plan: () => Promise.reject(new Error('нет сети')), addons: () => Promise.reject(new Error('нет сети')) };
    expect(await suggest(broken, { minecraft: '1.20.1', loader: 'fabric' }, [])).toEqual([]);
  });

  it('«своими словами» — поиск совместимого и та же проверка планом', async () => {
    const r = await suggestByText(fakeApi([hit('waystones', 'Waystones'), hit('waystones-addon', 'Waystones Addon')], ['mr:WAYSTONES-ADDON']), { minecraft: '1.20.1', loader: 'forge' }, [], 'waystones');
    expect(r.map((s) => s.title)).toEqual(['Waystones']);
    expect(await suggestByText(fakeApi([]), { minecraft: '1.20.1', loader: 'forge' }, [], ' ')).toEqual([]);
  });
});
