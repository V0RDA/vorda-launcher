import { describe, expect, it } from 'vitest';
import { asksOf, cardsOf, feedOf, friendProfileOf, siteMediaUrl, wallOf } from '../bridge/friends';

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

describe('карточки и профиль друга (06.12): разбор ответа сайта', () => {
  it('карточки: до 4 вещей и 3 значков, битые записи отброшены', () => {
    const c = cardsOf({ data: { items: [{ id: 'u1', level: 14, worn: [{ slot: 'cape', id: 'x', name: 'Плащ', rarity: 'epic' }, { bad: 1 }], badges: [{ id: 'early', rarity: 'legendary' }, { id: 'BAD!' }], fav: { name: 'Immortal', hours: 10 } }, { nope: 1 }] } });
    expect(c).toEqual([{ id: 'u1', level: 14, worn: [{ slot: 'cape', id: 'x', name: 'Плащ', rarity: 'epic' }], badges: [{ id: 'early', rarity: 'legendary' }], fav: { name: 'Immortal', hours: 10 }, skin: null }]);
    expect(cardsOf(null)).toEqual([]);
    // скин: только хеш SHA-256 → адрес текстуры на сайте; Skin+ — как пришёл (сайт уже проверил)
    const h = 'a'.repeat(64);
    expect(cardsOf({ data: { items: [{ id: 'u2', skin: { hash: h, slim: true, skinplus: { v: 1, hair: 'hair-bob' } } }, { id: 'u3', skin: { hash: '../x' } }] } }).map((c) => c.skin)).toEqual([
      { key: h, url: `https://playvorda.ru/api/skins/${h}.png`, slim: true, skinplus: { v: 1, hair: 'hair-bob' } },
      null,
    ]);
  });
  it('профиль: ник Minecraft только валидный, «вместе» и стена', () => {
    const p = friendProfileOf({ data: { self: false, user: { id: 'u1', nickname: 'Lisa', avatar: 'fox', mcName: 'bad name!', since: '2026-01-01T00:00:00Z' }, level: { level: 5, levels: 30, season: 'Зима' }, worn: [], badges: { showcase: ['early'], items: [] }, packs: [{ id: 'imm', name: 'Immortal', hours: 3 }], totalHours: 3, challenges: [{ id: 'one-block', title: 'Один блок', rank: 'time', timeMs: 1000, me: { timeMs: 2000 } }], challengesDone: 1, together: { games: 2, last: '2026-12-05T00:00:00Z', pack: 'Immortal' }, wall: { canWrite: true } } });
    expect(p?.user.mcName).toBeNull();
    expect(p?.level?.level).toBe(5);
    expect(p?.together?.games).toBe(2);
    expect(p?.challenges[0].me?.timeMs).toBe(2000);
    expect(p?.wall.canWrite).toBe(true);
    expect(friendProfileOf({ data: { error: 'нет' } })).toBeNull();
  });
  it('стена: аватар — только сайт или встроенный', () => {
    const w = wallOf({ data: { items: [{ id: 'c1', text: 'ну ты ****', at: '2026-12-06T10:00:00Z', author: 'Rude', avatar: '/avatars/fox.svg', mine: false, canDelete: false }, { id: 'c2', text: 'x', avatar: 'https://evil/x.png' }], total: 2, canWrite: false, why: 'friends' } });
    expect(w.items.map((x) => x.avatar)).toEqual(['/avatars/fox.svg', '/avatars/traveler.svg']);
    expect(w.why).toBe('friends');
    expect(w.items[0].text).toBe('ну ты ****');
  });
});
