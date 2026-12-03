import { describe, expect, it } from 'vitest';
import { lobbyBody, lobbyNewcomers } from './party.svelte';
import type { LobbyRoom, Party } from '../bridge';

const party: Party = {
  id: 'p1',
  target: { kind: 'world', slug: 'avaloria', name: 'Avaloria', worldId: 'w', worldName: 'Наш мир' },
  members: [
    { id: 'me', nick: 'Host', avatar: 'traveler', state: 'host' },
    { id: 'f1', nick: 'Friend', avatar: 'fox', state: 'invited' },
    { id: 'f2', nick: 'Gone', avatar: 'fox', state: 'declined' },
  ],
  state: 'gathering',
};
const room = (members: string[]): LobbyRoom => ({
  id: 'l1', title: 'Avaloria', ownerId: 'me', mine: true, joined: true,
  pack: { name: 'Avaloria', minecraft: '1.20.1', loader: 'forge', logo: '', source: 'curseforge', projectId: '1', mods: 1 },
  mode: 'gather', size: 6, tags: [], note: '', voice: true,
  members: members.map((id) => ({ id, nick: 'N' + id, avatar: 'traveler', friend: false })), messages: [],
});

describe('пати → лобби «Поиска пати» (01.12)', () => {
  it('тело POST lobbies: сборка из библиотеки, источник каталога, места за вычетом позванных друзей', () => {
    const b = lobbyBody(party, { packId: 'cf-12345', version: '1.20.1', loader: 'Forge', modCount: 214, cover: 'https://media.forgecdn.net/x.png' });
    expect(b).toMatchObject({ title: 'Avaloria · Наш мир', mode: 'gather', size: 6, voice: true });
    expect(b.pack).toEqual({ name: 'Avaloria', minecraft: '1.20.1', loader: 'forge', source: 'curseforge', projectId: '12345', mods: 214, logo: 'https://media.forgecdn.net/x.png' });
  });
  it('своя сборка (local-) и нет в библиотеке — custom без id проекта', () => {
    expect(lobbyBody(party, { packId: 'local-abc', version: '1.21.1', loader: 'Fabric', modCount: null, cover: 'blob:x' }).pack).toMatchObject({ source: 'custom', projectId: '', mods: 0, logo: '' });
    expect(lobbyBody({ ...party, target: { kind: 'pack', slug: 's', name: 'S' } }, null)).toMatchObject({ title: 'S', pack: { source: 'custom', minecraft: '' } });
  });
  it('из пульса берём только новых: не себя, не хоста лобби и не тех, кто уже в пати', () => {
    expect(lobbyNewcomers(room(['me', 'f1', 'u9', 'f2']), party, 'me').map((m) => m.id)).toEqual(['u9']);
    expect(lobbyNewcomers(room(['me']), party, 'me')).toEqual([]);
  });
});
