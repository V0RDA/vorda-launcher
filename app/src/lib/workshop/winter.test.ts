import { describe, expect, it } from 'vitest';
import catalog from './catalog.json';
import { buildItems, visible, type CatalogFile, type Filter } from './catalog';
import { WINTER_KEYS, WINTER_SUB } from './winter';

const items = buildItems(catalog as unknown as CatalogFile, null, 0);
const keys = new Set(items.map((i) => i.key));
const f = (p: Partial<Filter>): Filter => ({ tab: 'shop', sub: null, q: '', sort: 'order', only: 'all', ...p });

describe('зимняя коллекция Мастерской', () => {
  it('все вещи подборки есть в каталоге мода (после пересборки catalog.json ничего не пропало)', () => {
    expect(WINTER_KEYS.filter((k) => !keys.has(k))).toEqual([]);
    expect(new Set(WINTER_KEYS).size).toBe(WINTER_KEYS.length);
  });
  it('на витрине — вся подборка, включая бесплатные вещи (фоны — нет: раздел «Фон» убран 27.11)', () => {
    const list = visible(items, f({ sub: WINTER_SUB }), new Set(), new Set());
    expect(list.length).toBe(WINTER_KEYS.filter((k) => !k.startsWith('scene:')).length);
    expect(list.some((i) => i.slot === 'scene')).toBe(false);
    expect(list.some((i) => i.source === 'free')).toBe(true);
  });
  it('во вкладке раздела — только зимнее из этого раздела', () => {
    const list = visible(items, f({ tab: 'wings', sub: WINTER_SUB }), new Set(), new Set());
    expect(list.length).toBeGreaterThan(3);
    expect(list.every((i) => i.slot === 'wings' && WINTER_KEYS.includes(i.key))).toBe(true);
  });
});
