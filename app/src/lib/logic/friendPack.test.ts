import { describe, expect, it } from 'vitest';
import { friendPacks, pickFriendPack, rememberFriendPack, type PackIdentity } from './friendPack';

const host: PackIdentity = { catalogId: 'local-my-pack', releaseId: 'local', minecraft: '1.20.1', loader: 'forge-47.4.0', fingerprint: 'a'.repeat(64) };
const lib = [{ slug: 'avaloria', minecraft: '1.20.1' }, { slug: 'friend-pack', minecraft: '1.20.1' }, { slug: 'other', minecraft: '1.21.1' }];
const ids: Record<string, PackIdentity> = {
  avaloria: { catalogId: 'cf-1', releaseId: 'cf-2', minecraft: '1.20.1', loader: 'forge-47.4.0', fingerprint: 'b'.repeat(64) },
  'friend-pack': { catalogId: 'local-friend-pack', releaseId: 'local', minecraft: '1.20.1', loader: 'forge-47.4.0', fingerprint: 'c'.repeat(64) },
};
const of = async (s: string) => ids[s] ?? null;

describe('pickFriendPack — в какую сборку гостя заходить к другу', () => {
  it('точная сборка — со строгой проверкой', async () => {
    const want = { ...ids.avaloria };
    expect(await pickFriendPack(want, 'host-folder', lib, of)).toEqual({ slug: 'avaloria', exact: true });
  });
  it('та же сборка каталога с другими клиентскими модами — без строгой проверки', async () => {
    const want = { ...ids.avaloria, fingerprint: 'f'.repeat(64) };
    expect(await pickFriendPack(want, 'host-folder', lib, of)).toEqual({ slug: 'avaloria', exact: false });
  });
  it('своя сборка друга, собранная по его рецепту, — по запомненной связи', async () => {
    expect(await pickFriendPack(host, 'my-pack', lib, of, { 'local-my-pack': 'friend-pack' })).toEqual({ slug: 'friend-pack', exact: false });
  });
  it('нет подходящей — null (интерфейс предложит собрать по рецепту)', async () => {
    expect(await pickFriendPack(host, 'my-pack', lib, of)).toBeNull();
    expect(await pickFriendPack({ ...host, minecraft: '1.19.2' }, 'avaloria', lib, of)).toBeNull();
  });
  it('запомненные связи хранятся и не растут бесконечно', () => {
    const mem = new Map<string, string>();
    const store = { getItem: (k: string) => mem.get(k) ?? null, setItem: (k: string, v: string) => void mem.set(k, v) };
    for (let i = 0; i < 60; i++) rememberFriendPack('local-' + i, 'slug-' + i, store);
    const map = friendPacks(store);
    expect(Object.keys(map).length).toBe(50);
    expect(map['local-59']).toBe('slug-59');
  });
});
