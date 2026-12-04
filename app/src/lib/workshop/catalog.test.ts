// @ts-nocheck — тест читает файлы мода и сайта с диска (node:fs), как skinplus.test.ts
// Граффити VORDA Nexus 1.5 в Мастерской: каталог мода → вещи, витрина сайта, вкладка «Граффити».
import { existsSync, readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { buildItems, buildGraffiti, graffitiPos, graffitiRarity, GRAFFITI_COLS, stateOf, SLOT_NAME, TABS, visible, type CatalogFile, type Filter, type GraffitiFile } from './catalog';

// Сверка с закрытой частью платформы (сайт/мод) — в открытом репозитории её нет, проверка пропускается.
const SITE = existsSync(new URL('../../../../site/', import.meta.url));
const read = (p: string) => readFileSync(new URL(p, import.meta.url), 'utf8');
const file = JSON.parse(read('../../../public/graffiti/catalog.json')) as GraffitiFile;
const f = (p: Partial<Filter>): Filter => ({ tab: 'graffiti', sub: null, q: '', sort: 'order', only: 'all', ...p });

describe('граффити: каталог мода', () => {
  it('копия в public совпадает с файлом мода, атлас на месте', () => {
    const mod = new URL('../../../../mod/src/main/resources/assets/vorda_nexus/graffiti/catalog.json', import.meta.url);
    if (existsSync(mod)) expect(JSON.parse(readFileSync(mod, 'utf8'))).toEqual(file);
    expect(existsSync(new URL('../../../public/graffiti/atlas.png', import.meta.url))).toBe(true);
    expect(file.columns).toBe(GRAFFITI_COLS);
    expect(file.size / file.cell).toBe(GRAFFITI_COLS); // атлас квадратный: cols × cols клеток
  });

  it('50 граффити: 18 бесплатных у всех, 32 платных не куплены без витрины', () => {
    const items = buildGraffiti(file, null);
    expect(items).toHaveLength(50);
    expect(new Set(items.map((i) => i.key)).size).toBe(50);
    const free = items.filter((i) => i.source === 'free');
    const paid = items.filter((i) => i.source === 'shop');
    expect(free).toHaveLength(18);
    expect(paid).toHaveLength(32);
    for (const i of free) expect([i.owned, i.price, i.rarity]).toEqual([true, null, 'common']);
    for (const i of paid) expect(i.owned).toBe(false);
    for (const i of items) {
      expect(i.key).toBe('graffiti:' + i.id);
      expect(i.slot).toBe('graffiti');
      expect(typeof i.cell).toBe('number');
    }
    // без ответа сайта — не «скоро», а «витрина закрыта»
    expect(stateOf(paid[0], new Set(), new Set(), false)).toBe('closed');
  });

  it.skipIf(!SITE)('платные — те же ключи, цены и редкости, что на витрине сайта', () => {
    const site = read('../../../../site/public/shared/cosmetics.mjs');
    const rows = [...site.matchAll(/slot: 'graffiti', id: '([^']+)', name: '[^']+', rarity: '(\w+)', sub: '(\w+)', source: 'shop', price: (\d+)/g)].map((m) => ({ id: m[1], rarity: m[2], sub: m[3], price: Number(m[4]) }));
    const paid = buildGraffiti(file, null).filter((i) => i.source === 'shop');
    expect(rows.map((r) => r.id).sort()).toEqual(paid.map((i) => i.id).sort());
    for (const r of rows) {
      const i = paid.find((x) => x.id === r.id)!;
      expect([i.price, i.rarity, i.sub]).toEqual([r.price, r.rarity, r.sub]);
    }
  });

  it('витрина сайта: куплено, цена с сайта, «скоро» для того, чего на сайте нет', () => {
    const showcase = { shop: true, balance: { vords: 50 }, equipped: {}, items: [{ key: 'graffiti:graffiti-baza', price: 12, owned: true }, { key: 'graffiti:graffiti-imba', price: 10, owned: false }] };
    const by = new Map(buildGraffiti(file, showcase).map((i) => [i.key, i]));
    expect(by.get('graffiti:graffiti-baza')).toMatchObject({ owned: true, price: 12, soon: false });
    expect(by.get('graffiti:graffiti-imba')).toMatchObject({ owned: false, price: 10, soon: false });
    expect(by.get('graffiti:graffiti-kun')).toMatchObject({ owned: false, soon: true });
    expect(by.get('graffiti:graffiti-gg')).toMatchObject({ owned: true, source: 'free', soon: false });
    const none = new Set<string>();
    expect(stateOf(by.get('graffiti:graffiti-imba')!, none, none, true)).toBe('buy');
    expect(stateOf(by.get('graffiti:graffiti-baza')!, none, none, true)).toBe('owned');
    expect(stateOf(by.get('graffiti:graffiti-kun')!, none, none, true)).toBe('soon');
  });

  it('редкость по цене и клетка атласа', () => {
    expect([0, 10, 20, 40, 60, 80].map(graffitiRarity)).toEqual(['common', 'uncommon', 'rare', 'epic', 'legendary', 'mythic']);
    expect(graffitiPos(0)).toBe('0% 0%');
    expect(graffitiPos(7)).toBe('100% 0%');
    expect(graffitiPos(9)).toBe('14.2857% 14.2857%');
    expect(graffitiPos(49)).toBe('14.2857% 85.7143%');
  });
});

describe('граффити: вкладка Мастерской', () => {
  const showcase = { shop: true, balance: null, equipped: {}, items: [{ key: 'graffiti:graffiti-crown', price: 20, owned: true }] };
  const items = buildGraffiti(file, showcase);
  const none = new Set<string>();

  it('вкладка есть, с подсказкой про клавишу G и наборами по-русски', () => {
    const tab = TABS.find((t) => t.id === 'graffiti')!;
    expect(tab.slots).toEqual(['graffiti']);
    expect(tab.hint).toContain('клавиша G');
    expect(tab.subs!.map(([id]) => id).sort()).toEqual([...new Set(file.items.map((g) => g.set))].sort());
    expect(SLOT_NAME.graffiti).toBe('Граффити');
  });

  it('фильтры: все 50, набор, поиск, моё', () => {
    expect(visible(items, f({}), none, none)).toHaveLength(50);
    expect(visible(items, f({ sub: 'crown' }), none, none).map((i) => i.id)).toEqual(['graffiti-crown', 'graffiti-king', 'graffiti-queen', 'graffiti-diamond-crown']);
    expect(visible(items, f({ q: 'аниме' }), none, none).map((i) => i.id)).toEqual(['graffiti-anime-eye']);
    expect(visible(items, f({ only: 'locked' }), none, none)).toHaveLength(31);
  });

  it('витрина показывает только платные, «Моё» — купленные', () => {
    const shop = visible(items, f({ tab: 'shop' }), none, none);
    expect(shop.every((i) => i.source === 'shop')).toBe(true);
    expect(shop).toHaveLength(32);
    expect(visible(items, f({ tab: 'mine' }), none, none).map((i) => i.id)).toEqual(['graffiti-crown']);
    // в других разделах граффити нет
    expect(visible(items, f({ tab: 'head' }), none, none)).toHaveLength(0);
  });
});

// 04.12: владелец снял движения с клинком — в Мастерской их нет, но купленное у игрока остаётся (права не трогаем)
describe('снятые движения (retired)', () => {
  const file = JSON.parse(readFileSync(new URL('./catalog.json', import.meta.url), 'utf8')) as CatalogFile;
  it('движения с клинком помечены и скрыты; купленное видно только владельцу', () => {
    const marked = file.rows.filter((r) => (r[7] as { retired?: boolean } | undefined)?.retired).map((r) => r[1]);
    expect(marked).toEqual(expect.arrayContaining(['samurai-draw', 'sword-combo', 'blade-flurry', 'heavy-cleave', 'twin-fangs', 'parry-riposte', 'cis-victory', 'shinobi-dance']));
    const shown = buildItems(file, { shop: true, balance: { vords: 0 }, items: [], equipped: {} }, 0).map((i) => i.id);
    for (const id of marked) expect(shown).not.toContain(id);
    // 05.12: «Бег шиноби» вернулся (без ножен), «Танец теней» — нет
    expect(marked).not.toContain('ninja-run');
    expect(shown).toContain('ninja-run');
    const mine = buildItems(file, { shop: true, balance: { vords: 0 }, items: [{ key: 'emote:blade-flurry', price: null, owned: true }], equipped: {} }, 0);
    expect(mine.find((i) => i.id === 'blade-flurry')?.owned).toBe(true);
    expect(mine.find((i) => i.id === 'sword-dance')).toBeUndefined();
  });
  it('новые трендовые танцы продаются, «Качаем» и «Синхрон» — вдвоём', () => {
    const items = buildItems(file, { shop: true, balance: { vords: 0 }, items: [], equipped: {} }, 0);
    const by = new Map(items.map((i) => [i.id, i]));
    expect(by.get('trend-dancefloor')).toMatchObject({ price: 20, soon: false, duo: false });
    expect(by.get('duo-sync-steps')).toMatchObject({ price: 40, soon: false, duo: true });
    expect(by.get('trend-chest-pump')).toMatchObject({ duo: true });
    expect(by.get('trend-chill')).toMatchObject({ owned: true, source: 'free' });
  });
});
