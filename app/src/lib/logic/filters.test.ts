import { describe, expect, it } from 'vitest';
import type { CatalogFilters, PackSummary, SystemInfo } from '../bridge/types';
import { activeCount, cmpVersion, emptyFilters, fitFor, groupVersions, matches, queryCatalog } from './filters';

const pack = (o: Partial<PackSummary>): PackSummary => ({
  id: 'x', name: 'X', phrase: '', genres: ['rpg'], loader: 'Forge', version: '1.20.1', versions: ['1.20.1'],
  modCount: 100, ru: false, cover: null, author: '', downloads: 0, effect: 'none', minRamMb: null, installable: false,
  friendsPlaying: [], ...o,
});
const pc = (ramGb: number, threads = 8): SystemInfo => ({ ramMb: ramGb * 1024, cpuThreads: threads, cpuName: '', gpuName: null, disks: [] });
const q = (o: Partial<CatalogFilters> = {}, text = '') => ({ text, filters: { ...emptyFilters(), ...o }, sort: 'popular' as const, offset: 0, limit: 48 });

describe('fitFor', () => {
  it('зелёный при запасе памяти', () => expect(fitFor(pack({ modCount: 250 }), pc(16))).toBe('good'));
  it('жёлтый впритык', () => expect(fitFor(pack({ modCount: 250 }), pc(10))).toBe('maybe'));
  it('красный при нехватке', () => expect(fitFor(pack({ modCount: 350 }), pc(8))).toBe('bad'));
  it('мало потоков — не зелёный', () => expect(fitFor(pack({ modCount: 20 }), pc(16, 4))).toBe('maybe'));
  it('без данных о ПК — unknown', () => expect(fitFor(pack({}), null)).toBe('unknown'));
  it('оценка ядра важнее своей', () => expect(fitFor(pack({ modCount: 10, fit: 'bad' }), pc(64))).toBe('bad'));
});

describe('matches', () => {
  const sys = pc(8);
  it('темы — ИЛИ', () => {
    expect(matches(pack({ genres: ['cozy'] }), q({ genres: ['rpg', 'cozy'] }), sys)).toBe(true);
    expect(matches(pack({ genres: ['horror'] }), q({ genres: ['rpg', 'cozy'] }), sys)).toBe(false);
  });
  it('версия, загрузчик, друзья', () => {
    expect(matches(pack({ versions: ['1.21.1'] }), q({ version: '1.20.1' }), sys)).toBe(false);
    expect(matches(pack({ loader: 'Fabric' }), q({ loader: 'Forge' }), sys)).toBe(false);
    expect(matches(pack({}), q({ withFriends: true }), sys)).toBe(false);
    expect(matches(pack({ friendsPlaying: [{ id: '1', nick: 'a', avatar: 'fox' }] }), q({ withFriends: true }), sys)).toBe(true);
  });
  it('«Потянет мой ПК» убирает красные', () => {
    expect(matches(pack({ modCount: 400 }), q({ fitsMyPc: true }), sys)).toBe(false);
    expect(matches(pack({ modCount: 10 }), q({ fitsMyPc: true }), sys)).toBe(true);
  });
  it('поиск по словам, ё = е', () => {
    expect(matches(pack({ name: 'Ёлка Craft' }), q({}, 'елка'), sys)).toBe(true);
    expect(matches(pack({ name: 'Create Above' }), q({}, 'create zzz'), sys)).toBe(false);
  });
});

describe('queryCatalog', () => {
  it('страницы по 48 и общий счёт', () => {
    const all = Array.from({ length: 130 }, (_, i) => pack({ id: 'p' + i, name: 'P' + i, downloads: i }));
    const r = queryCatalog(all, { ...q(), offset: 96 }, null);
    expect(r.total).toBe(130);
    expect(r.items.length).toBe(34);
    expect(queryCatalog(all, q(), null).items[0].id).toBe('p129');
  });
  it('счётчик активных фильтров', () => {
    expect(activeCount(emptyFilters())).toBe(0);
    expect(activeCount({ ...emptyFilters(), genres: ['rpg', 'cozy'], withFriends: true })).toBe(3);
  });
});

describe('список версий (L4)', () => {
  it('сравнение по числам, новая нумерация 26.x выше 1.x', () => {
    expect(cmpVersion('1.21.11', '1.21.4')).toBeGreaterThan(0);
    expect(cmpVersion('26.1', '1.21.11')).toBeGreaterThan(0);
    expect(cmpVersion('1.21', '1.21.0')).toBe(0);
  });
  it('популярные отдельно, все — новые сверху, без дублей', () => {
    const g = groupVersions(['1.20.1', '1.12.2', '1.21.1', '26.1.2', '1.7.10', '26.3', '1.21.11', '1.20.1']);
    expect(g[0]).toEqual({ label: 'Популярные', items: ['1.21.1', '1.20.1', '1.12.2', '1.7.10'] });
    expect(g[1].items).toEqual(['26.3', '26.1.2', '1.21.11', '1.21.1', '1.20.1', '1.12.2', '1.7.10']);
  });
  it('без популярных — одна группа, пустой список — без групп', () => {
    expect(groupVersions(['1.21.4']).map((x) => x.label)).toEqual(['Все версии · новые сверху']);
    expect(groupVersions([])).toEqual([]);
  });
  it('фильтра «RU-сборки» больше нет', () => {
    expect(Object.keys(emptyFilters())).not.toContain('ruOnly');
  });
});
