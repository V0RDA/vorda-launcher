import { describe, expect, it } from 'vitest';
import { readSaved } from './catalog.svelte';

describe('каталог: выбор фильтров сохраняется (L3)', () => {
  it('читает своё и отбрасывает чужое', () => {
    const raw = JSON.stringify({ filters: { genres: ['rpg', 'zzz', 'cozy'], version: '1.20.1', loader: 'Fabric', fitsMyPc: true, withFriends: 'да', ruOnly: true }, sort: 'fit' });
    expect(readSaved(raw)).toEqual({ filters: { genres: ['rpg', 'cozy'], version: '1.20.1', loader: 'Fabric', fitsMyPc: true, withFriends: false }, sort: 'fit' });
  });
  it('старый «RU-сборки» не возвращается', () => {
    expect(readSaved(JSON.stringify({ filters: { ruOnly: true } }))?.filters).not.toHaveProperty('ruOnly');
  });
  it('мусор и пусто — null, неизвестная сортировка — «Популярные»', () => {
    expect(readSaved(null)).toBeNull();
    expect(readSaved('{oops')).toBeNull();
    expect(readSaved(JSON.stringify({ filters: { loader: 'Liteloader' }, sort: 'random' }))).toMatchObject({ filters: { loader: null }, sort: 'popular' });
  });
});
