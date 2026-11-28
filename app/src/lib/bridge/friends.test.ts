// Друзья с сайта: разбор GET friends ({items} со статусами) и «в сети / играет».
import { describe, expect, it } from 'vitest';
import { friendItems, presenceOf } from './friends';

describe('друзья с сайта', () => {
  it('{items} сайта, массив и старое {friends} — один список; мусор отбрасывается', () => {
    const items = [{ id: 'a', status: 'accepted' }, { id: 'b', status: 'pending' }];
    expect(friendItems({ status: 200, data: { items } })).toEqual(items);
    expect(friendItems({ data: items })).toEqual(items);
    expect(friendItems({ data: { friends: [items[0], null, 5] } })).toEqual([items[0]]);
    expect(friendItems({ data: { error: 'x' } })).toEqual([]);
    expect(friendItems(null)).toEqual([]);
  });
  it('играет — свежая активность; в сети — лаунчер отвечал недавно; иначе не в сети', () => {
    const now = Date.parse('2026-11-27T12:00:00Z');
    const ago = (min: number) => new Date(now - min * 60_000).toISOString();
    expect(presenceOf({ activity: 'Играет в Immortal', activityAt: ago(1), lastSeen: ago(1) }, now)).toBe('playing');
    expect(presenceOf({ activity: 'Играет в Immortal', activityAt: ago(30), lastSeen: ago(1) }, now)).toBe('online');
    expect(presenceOf({ lastSeen: ago(10) }, now)).toBe('offline');
    expect(presenceOf({ presence: 'away' }, now)).toBe('away');
    expect(presenceOf({ status: 'accepted' }, now)).toBe('offline');
  });
});
