import { describe, expect, it } from 'vitest';
import type { ContentHit, ContentPage, ContentPlan, ContentQuery, ItemRef, PlanItem } from '../bridge/content';
import { GENRES, baseMods, buildFullPack, clampSize, compose, familyOf, fillerOk, fillerPages, fillerPool, fullPackRequest, packName, perfMods, toggleGenre, type GenreId } from './fullPack';
import { ruQueries } from './ruQuery';

const hit = (slug: string, title: string, categories: string[] = ['mobs'], compat: 'ok' | 'no' = 'ok'): ContentHit => ({
  key: `mr:${slug.toUpperCase()}`, kind: 'mod', title, summary: '', authors: [], icon: null, downloads: 1_500_000, updated: null, categories, loaders: [], gameVersions: [],
  sources: [{ source: 'modrinth', id: slug.toUpperCase(), slug, url: '', downloads: 1 }], compat: { status: compat, reason: '', needs: [] }, clientSide: null, serverSide: null,
});
const page = (items: ContentHit[]): ContentPage => ({ items, total: items.length, page: 0, pages: 1, stale: false, sources: { modrinth: { state: 'ok', message: null }, curseforge: { state: 'off', message: null } }, notice: null, tookMs: 1 });

/**
 * Ядро-заглушка как настоящее: план отвечает ключом проекта (mr:<slug ЗАГЛАВНЫМИ>), отклоняет deny и добавляет
 * библиотеку Architectury к Create; поиск по категории даёт «добор».
 */
function fakeApi(deny: string[] = [], pool: ContentHit[] = []) {
  const plans: ItemRef[][] = [];
  return {
    plans,
    async search(q: ContentQuery) {
      if (q.category || !q.text) return page(pool);
      return page(pool.filter((h) => h.title.toLowerCase().includes(q.text!.toLowerCase())));
    },
    async plan(a: { items: ItemRef[] }): Promise<ContentPlan> {
      plans.push(a.items);
      const item = (r: ItemRef): PlanItem => {
        const slug = r.key.slice(3).toLowerCase();
        const no = deny.includes(slug);
        return { key: `mr:${slug.toUpperCase()}`, title: r.title ?? '', kind: r.kind, status: no ? 'no' : 'ok', reason: no ? 'Нет версии для Minecraft 1.20.1' : 'Подходит', requiredBy: [], version: '1', fileName: 'x.jar', size: 1, source: 'modrinth', install: !no };
      };
      const items = a.items.map(item);
      const added: PlanItem[] = items.some((i) => i.key === 'mr:CREATE') ? [{ ...item({ key: 'mr:architectury-api', kind: 'mod', title: 'Architectury API' }), status: 'dependency' }] : [];
      return { items, added, sizeBytes: 0, ok: items.every((i) => i.status !== 'no'), message: '', install: [...added, ...items].filter((i) => i.install).map(({ key, kind, title }) => ({ key, kind, title })) };
    },
  };
}
const forge = { minecraft: '1.20.1', loader: 'forge' };
const fabric = { minecraft: '1.20.1', loader: 'fabric' };

describe('OWNER 23.11: VORDA AI собирает полную сборку по жанрам', () => {
  it('10 жанров с иконками (и «Боссы»), до 9 сразу (владелец 24.11: 7–9); своё число модов 10–150; название по жанрам', () => {
    expect(GENRES.map((g) => g.id)).toEqual(['tech', 'magic', 'adventure', 'bosses', 'survival', 'horror', 'building', 'rpg', 'space', 'cozy']);
    expect(GENRES.every((g) => g.mods.length >= 6 && g.icon && g.categories.length)).toBe(true);
    expect(toggleGenre(toggleGenre(['tech'], 'magic'), 'tech')).toEqual(['magic']);
    const nine: GenreId[] = ['tech', 'magic', 'adventure', 'bosses', 'survival', 'horror', 'building', 'rpg'];
    expect(toggleGenre(nine, 'space')).toHaveLength(9);
    expect(toggleGenre([...nine, 'space'], 'cozy')).toEqual([...nine.slice(1), 'space', 'cozy']);
    expect([clampSize(7), clampSize(73.4), clampSize(500), clampSize(NaN)]).toEqual([10, 73, 150, 50]);
    expect(packName(['tech', 'horror'])).toBe('Технологии и Хоррор');
    expect(packName(nine)).toBe('Технологии, Магия и ещё 6');
  });

  it('FPS-набор по загрузчику: один движок рендера — Sodium на Fabric и NeoForge 1.21, Embeddium на Forge', () => {
    const slugs = (t: { minecraft: string; loader: string }) => perfMods(t).map((m) => m.slug);
    expect(slugs(fabric)).toEqual(expect.arrayContaining(['sodium', 'ferrite-core', 'modernfix', 'entityculling', 'lithium']));
    expect(slugs(forge)).toEqual(expect.arrayContaining(['embeddium', 'ferrite-core', 'modernfix', 'entityculling', 'canary']));
    expect(slugs(forge)).not.toContain('sodium');
    expect(slugs({ minecraft: '1.21.1', loader: 'neoforge' })[0]).toBe('sodium');
    for (const t of [fabric, forge]) expect(perfMods(t).filter((m) => familyOf(m.slug) === 'render')).toHaveLength(1);
    expect(baseMods(fabric)[0].slug).toBe('emi');
    expect(baseMods(forge)[0].slug).toBe('jei');
  });

  it('состав: размер соблюдён, жанры по кругу, моды не своего загрузчика и аддоны без базы — мимо', () => {
    const { picks } = compose(forge, { genres: ['tech', 'horror'], size: 20 }, []);
    expect(picks.length).toBe(20);
    expect(picks.slice(0, 4).map((p) => p.group)).toEqual(['fps', 'fps', 'fps', 'fps']);
    const genre = picks.filter((p) => p.group === 'genre');
    expect(genre[0].genre).toBe('tech');
    expect(genre[1].genre).toBe('horror'); // по кругу, а не все техно подряд
    expect(picks.map((p) => p.slug)).not.toContain('create-fabric');
    expect(picks.map((p) => p.slug)).not.toContain('the-graveyard-fabric');
    const fab = compose(fabric, { genres: ['magic'], size: 50 }, []).picks.map((p) => p.slug);
    expect(fab).not.toContain('irons-spells-n-spellbooks');
    expect(fab).not.toContain('ars-creo'); // аддон к Ars Nouveau, а его на Fabric нет
    expect(fab).toContain('spectrum');
  });

  it('уже в корзине — не повторяем; из семейства один: корзина с OptiFine и JourneyMap — без Embeddium и Xaero', () => {
    const cart = [{ key: 'cf:1', kind: 'mod' as const, title: 'OptiFine' }, { key: 'mr:JM', kind: 'mod' as const, title: 'JourneyMap' }, { key: 'mr:CREATE', kind: 'mod' as const, title: 'Create' }];
    const picks = compose(forge, { genres: ['tech'], size: 50 }, cart).picks;
    const slugs = picks.map((p) => p.slug);
    expect(slugs).not.toContain('embeddium');
    expect(slugs).not.toContain('xaeros-minimap');
    expect(slugs).not.toContain('xaeros-world-map'); // аддон к мини-карте Xaero, которой нет
    expect(slugs).not.toContain('create');
    expect(slugs).toContain('createaddition'); // база Create — в корзине
  });

  it('добор: без библиотек, оптимизации, несовместимого и второго из семейства', () => {
    const fam = new Set(['minimap']);
    expect(fillerOk(hit('cool', 'Cool Mobs'), new Set(), fam)).toBe(true);
    expect(fillerOk(hit('lib', 'Moonlight Lib', ['library']), new Set(), fam)).toBe(false);
    expect(fillerOk(hit('fast', 'Fast Thing', ['optimization']), new Set(), fam)).toBe(false);
    expect(fillerOk(hit('no', 'Old Mod', ['mobs'], 'no'), new Set(), fam)).toBe(false);
    expect(fillerOk(hit('journeymap', 'JourneyMap', ['utility']), new Set(), fam)).toBe(false);
    expect(fillerOk(hit('epic-fight', 'Epic Fight', ['equipment']), new Set(), new Set(['combat']))).toBe(false);
  });

  it('целиком: план вместе с корзиной, не вставшее — с причиной и заменой, библиотеки — сами, находки ИИ', async () => {
    const pool = Array.from({ length: 40 }, (_, i) => hit(`extra-${i}`, `Extra Mod ${i}`));
    const api = fakeApi(['mekanism', 'extra-0'], [hit('the-best-find', 'The Best Find'), ...pool]);
    const stages: string[] = [];
    const r = await buildFullPack(api, forge, { genres: ['tech', 'horror'], size: 50 }, [], {
      ai: async (have) => {
        expect(have).toContain('Embeddium');
        return [{ name: 'The Best Find', slug: 'the-best-find', why: 'Необычная находка' }];
      },
      onStage: (s) => stages.push(s),
    });
    expect(r.picks).toHaveLength(50);
    expect(r.picks.map((p) => p.title)).not.toContain('Mekanism');
    expect(r.picks.map((p) => p.slug)).not.toContain('mekanism-generators'); // аддон без базы
    expect(r.dropped.map((d) => d.title)).toEqual(expect.arrayContaining(['Mekanism', 'Mekanism Generators']));
    expect(r.dropped.find((d) => d.title === 'Mekanism')?.reason).toMatch(/1\.20\.1/);
    expect(r.picks.find((p) => p.group === 'ai')).toMatchObject({ title: 'The Best Find', why: 'Необычная находка' });
    expect(r.aiUsed).toBe(true);
    expect(r.deps.map((d) => d.title)).toEqual(['Architectury API']);
    expect(r.message).toBe('50 модов + 1 библиотека добавим сами');
    expect(r.picks.every((p) => p.key === p.key.replace(/^mr:.*/, (k) => k.toUpperCase().replace('MR:', 'mr:')))).toBe(true); // ключи — как у ядра
    expect(new Set(r.picks.map((p) => p.key)).size).toBe(50);
    expect(r.plan?.ok).toBe(true); // итоговый план — уже без выкинутого
    expect(stages).toContain('Проверяю совместимость каждого мода');
  });

  it('ИИ упал или молчит — сборка без него; корзина + сборка не больше 150 позиций (лимит плана ядра)', async () => {
    const pool = Array.from({ length: 200 }, (_, i) => hit(`extra-${i}`, `Extra Mod ${i}`));
    const api = fakeApi([], pool);
    const cart = Array.from({ length: 10 }, (_, i) => ({ key: `mr:C${i}`, kind: 'mod' as const, title: `Cart ${i}` }));
    const r = await buildFullPack(api, fabric, { genres: ['adventure'], size: 150 }, cart, { ai: () => Promise.reject(new Error('timeout')) });
    expect(r.aiUsed).toBe(false);
    expect(r.picks.length).toBe(140);
    expect(Math.max(...api.plans.map((p) => p.length))).toBeLessThanOrEqual(150);
    expect(api.plans[0].slice(0, 10).map((p) => p.key)).toEqual(cart.map((c) => c.key)); // проверка — вместе с корзиной
  });

  it('запрос к VORDA AI: блок <pick full> с версией, жанрами и списком «уже есть», не длиннее лимита сайта', () => {
    const q = fullPackRequest(forge, { genres: ['tech', 'horror'], size: 100 }, Array.from({ length: 150 }, (_, i) => `Very Long Mod Name Number ${i} With Extras`));
    expect(q.length).toBeLessThan(4000);
    const pick = JSON.parse(/<pick>(.*)<\/pick>/s.exec(q)![1]);
    expect(pick).toMatchObject({ full: true, play: ['tech', 'horror'], count: 100, target: { minecraft: '1.20.1', loader: 'forge' } });
    expect(pick.have.length).toBeGreaterThan(20);
  });
});

describe('OWNER 23.11: «Попросить своими словами» понимает русский', () => {
  it('просьба → английские запросы: части через запятую и «и», основы слов, латиница как есть', () => {
    expect(ruQueries('рюкзаки, пещеры, порталы')).toEqual(['backpack', 'caves', 'portals']);
    expect(ruQueries('магия и драконы')).toEqual(['magic', 'dragons']);
    expect(ruQueries('хочу мебель для дома')).toEqual(['furniture']);
    expect(ruQueries('сумеречный лес')).toEqual(['Twilight Forest']);
    expect(ruQueries('мини-карта')).toEqual(['minimap']);
    expect(ruQueries('Waystones')).toEqual(['waystones']);
    expect(ruQueries('еда')).toEqual(['cooking']);
    expect(ruQueries('едет')).toEqual([]); // короткая основа «ед» — только целым словом
    expect(ruQueries('абырвалг')).toEqual([]);
    // 24.11: основной поиск каталога — частые запросы, на которые было «Ничего не нашлось»
    expect(ruQueries('зомби')).toEqual(['zombies']);
    expect(ruQueries('боссы и подземелья')).toEqual(['bosses', 'dungeons']);
    expect(ruQueries('медная руда')).toEqual(['ores']);
    expect(ruQueries('мини игры')).toEqual(['minigames']);
    expect(ruQueries('карта мира')).toEqual(['map']);
  });
});

describe('28.11: подбор быстрее и с иконками', () => {
  it('добор: страниц столько, сколько нужно, одинаковые категории разных жанров — один запрос', async () => {
    expect(fillerPages(0, 3)).toBe(0);
    expect(fillerPages(90, 9)).toBe(1);
    expect(fillerPages(135, 1)).toBe(3);
    expect(fillerPages(30, 2)).toBe(2);
    const asked: string[] = [];
    const api = { ...fakeApi(), async search(q: ContentQuery) { asked.push(`${q.category ?? q.text}:${q.page ?? 0}`); return page([]); } };
    // «Приключения» и «Боссы» делят категорию adventure, «Боссы» и «Хоррор» — mobs
    await fillerPool(api, { ...forge, kind: 'instance' } as never, ['adventure', 'bosses', 'horror'], 1);
    expect(asked.length).toBe(new Set(asked).size);
    expect(asked.filter((a) => a === 'adventure:0')).toHaveLength(1);
  });

  it('иконка из плана ядра достаётся модам из списка VORDA, у которых её не было', async () => {
    const api = fakeApi();
    const withIcons = { ...api, async plan(a: { items: ItemRef[] }) { const p = await api.plan(a); return { ...p, items: p.items.map((i) => ({ ...i, icon: `https://cdn.modrinth.com/data/${i.key.slice(3)}/icon.png` })) }; } };
    const r = await buildFullPack(withIcons, { ...forge, kind: 'instance' } as never, { genres: ['tech'], size: 20 }, []);
    expect(r.picks.length).toBeGreaterThan(5);
    expect(r.picks.every((p) => p.icon?.startsWith('https://cdn.modrinth.com/'))).toBe(true);
  });
});
