// Друзья с сайта: разбор GET friends ({items} со статусами) и «в сети / играет».
import { describe, expect, it } from 'vitest';
import { activityLabel, friendItems, presenceOf } from './friends';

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
  it('экран лаунчера — «в сети» и по-русски, а не library/catalog/playing (08.12)', () => {
    const now = Date.parse('2026-12-08T12:00:00Z');
    const ago = (min: number) => new Date(now - min * 60_000).toISOString();
    expect(presenceOf({ activity: 'library', activityAt: ago(1), lastSeen: ago(1) }, now)).toBe('online');
    expect(presenceOf({ activity: 'playing', activityAt: ago(1), lastSeen: ago(1) }, now)).toBe('playing');
    expect(activityLabel('library')).toBe('В библиотеке');
    expect(activityLabel('catalog')).toBe('Выбирает сборку');
    expect(activityLabel('playing')).toBeNull();
    expect(activityLabel('Играет в Immortal')).toBe('Играет в Immortal');
    expect(activityLabel('somethingnew')).toBe('В лаунчере');
    expect(activityLabel(null)).toBeNull();
  });
});

describe('лобби «Поиска пати» с сайта', () => {
  it('ответ сайта приводится к форме экрана: ведущий, сборка, места', async () => {
    const { lobbyOf } = await import('./friends');
    const l = lobbyOf({
      id: 'L1', ownerId: 'u2', title: 'Боссы', pack: { name: 'Prominence', projectId: '466901' }, size: 5, voice: true, note: '',
      members: [{ id: 'u1', nickname: 'Аня', avatar: 'fox' }, { id: 'u2', nickname: 'Миша', avatar: 'zzz' }],
    });
    expect(l).toEqual({
      id: 'L1', title: 'Боссы', packId: '466901', packName: 'Prominence', host: { id: 'u2', nick: 'Миша', avatar: 'traveler' },
      slots: 5, members: 2, lang: 'any', voice: true, note: '',
    });
  });
  it('пустое лобби и мусор не роняют экран', async () => {
    const { lobbyOf } = await import('./friends');
    expect(lobbyOf({ id: 'L2' })?.host.nick).toBe('Игрок');
    expect(lobbyOf({} as Record<string, unknown>)).toBeNull();
  });
});

describe('входящие приглашения с сайта', () => {
  it('живые pending — в карточку; истёкшие, чужие статусы и мусор — нет', async () => {
    const { invitesOf } = await import('./friends');
    const now = Date.parse('2026-11-29T10:00:00Z');
    const data = {
      incoming: [
        { id: 'i1', status: 'pending', fromUser: 'u7', fromName: 'Миша', fromAvatar: 'fox', packName: 'Epoch', packIdentity: { catalogId: 'epoch' }, address: 'playvorda.ru:25688', expiresAt: '2026-11-29T10:00:20Z' },
        { id: 'i2', status: 'pending', fromName: 'Аня', expiresAt: '2026-11-29T09:59:50Z' },
        { id: 'i3', status: 'declined', expiresAt: '2026-11-29T10:00:20Z' },
        null,
      ],
    };
    expect(invitesOf({ data }, now)).toEqual([
      { id: 'i1', from: { id: 'u7', nick: 'Миша', avatar: 'fox' }, packId: 'epoch', packName: 'Epoch', world: null, expiresAt: Date.parse('2026-11-29T10:00:20Z'), identity: { catalogId: 'epoch' }, recipe: null, address: 'playvorda.ru:25688' },
    ]);
    expect(invitesOf(null, now)).toEqual([]);
  });

  it('06.12: часы ПК спешат или отстают — живое приглашение сайта (с ttl) не теряется и живёт ~22 с с момента прихода', async () => {
    const { invitesOf } = await import('./friends');
    const site = { ttl: 30_000, incoming: [{ id: 'skew1', status: 'pending', fromName: 'Миша', expiresAt: '2026-11-29T10:00:20Z' }] };
    // часы ПК спешат на минуту: по ним приглашение «истекло» 40 с назад
    const ahead = Date.parse('2026-11-29T10:01:00Z');
    const [a] = invitesOf({ data: site }, ahead);
    expect(a?.id).toBe('skew1');
    expect(a.expiresAt).toBe(ahead + 22_000);
    // следующий опрос через 8 с — срок тот же, от первого прихода
    expect(invitesOf({ data: site }, ahead + 8_000)[0].expiresAt).toBe(ahead + 22_000);
    // часы отстают на 5 минут: по ним осталось 5 мин 20 с — больше срока жизни, тоже считаем от прихода
    const behind = Date.parse('2026-11-29T09:55:00Z');
    const [b] = invitesOf({ data: { ...site, incoming: [{ ...site.incoming[0], id: 'skew2' }] } }, behind);
    expect(b.expiresAt).toBe(behind + 22_000);
    // часы верные — срок сайта как есть
    const ok = Date.parse('2026-11-29T10:00:05Z');
    expect(invitesOf({ data: { ...site, incoming: [{ ...site.incoming[0], id: 'ok1' }] } }, ok)[0].expiresAt).toBe(Date.parse('2026-11-29T10:00:20Z'));
  });
});
