import { describe, expect, it } from 'vitest';
import { asksOf, feedOf, siteMediaUrl } from '../bridge/friends';

describe('лента друзей: разбор ответа сайта', () => {
  it('берёт известные виды, битые записи отбрасывает, курсор передаёт как есть', () => {
    const p = feedOf({
      data: {
        next: '2026-12-04T10:00:00.000Z|clip:x',
        items: [
          { id: 'clip:a', kind: 'clip', at: '2026-12-04T11:00:00Z', user: { id: 'u1', nickname: 'Lisa', avatar: 'fox' }, reactions: { fire: 3, bad: 9 }, mine: ['fire', 'x'], clip: { id: 'a', title: 'Лава', durationMs: 24000, views: 10, url: '/api/museum/media/AAAAAAAAAAAAAAAAAAAAAA/file?e=1&s=2', poster: 'https://evil.example/p.jpg' } },
          { id: 'world:u2:t', kind: 'world', at: '2026-12-04T10:30:00Z', user: { id: 'u2', nickname: 'Max' }, world: { pack: 'Хутор', minecraft: '1.20.1', guests: 'licensed', server: 'playvorda.ru:25611' } },
          { id: 'x', kind: 'hack', at: '2026-12-04T10:00:00Z', user: { id: 'u3' } },
          { id: 'item:u1:k', kind: 'item', at: 'не дата', user: { id: 'u1' }, item: {} },
          null,
        ],
      },
    });
    expect(p.items.map((i) => i.id)).toEqual(['clip:a', 'world:u2:t']);
    expect(p.items[0].reactions).toEqual({ fire: 3 });
    expect(p.items[0].mine).toEqual(['fire']);
    expect(p.items[0].clip?.url).toBe('https://playvorda.ru/api/museum/media/AAAAAAAAAAAAAAAAAAAAAA/file?e=1&s=2');
    expect(p.items[0].clip?.poster).toBeNull();
    expect(p.items[1].world).toEqual({ pack: 'Хутор', minecraft: '1.20.1', loader: '', guests: 'licensed' });
    expect(JSON.stringify(p.items[1])).not.toContain('25611');
    expect(p.next).toBe('2026-12-04T10:00:00.000Z|clip:x');
    expect(feedOf(null)).toEqual({ items: [], next: null });
  });
  it('ссылки медиа — только подписанные пути Музея', () => {
    expect(siteMediaUrl('/api/museum/media/AAAAAAAAAAAAAAAAAAAAAA/poster?e=1&s=abc')).toMatch(/^https:\/\/playvorda\.ru\/api\//);
    expect(siteMediaUrl('//evil/api/museum/media/x')).toBeNull();
    expect(siteMediaUrl('/api/museum/media/short/file?e=1')).toBeNull();
  });
  it('просьбы позвать: только живые', () => {
    const now = Date.parse('2026-12-04T12:00:00Z');
    const a = asksOf({ data: { asks: [
      { fromUser: 'u1', fromName: 'Meeky', fromAvatar: 'knight', createdAt: '2026-12-04T11:58:00Z', expiresAt: '2026-12-04T12:08:00Z' },
      { fromUser: 'u2', fromName: 'Old', createdAt: '2026-12-04T11:00:00Z', expiresAt: '2026-12-04T11:10:00Z' },
      { fromName: 'NoId', createdAt: '2026-12-04T11:58:00Z', expiresAt: '2026-12-04T12:08:00Z' },
    ] } }, now);
    expect(a.map((x) => [x.from.id, x.from.nick, x.from.avatar])).toEqual([['u1', 'Meeky', 'knight']]);
  });
});
