import { describe, expect, it } from 'vitest';
import { activityFor, shouldSend } from './presence';

describe('статус для друзей', () => {
  it('раздел → занятие, игра важнее раздела', () => {
    expect(activityFor({ name: 'home' }, false)).toBe('discover');
    expect(activityFor({ name: 'pack' }, false)).toBe('catalog');
    expect(activityFor({ name: 'instance' }, false)).toBe('library');
    expect(activityFor({ name: 'friends', tab: 'party' }, false)).toBe('party');
    expect(activityFor({ name: 'workshop' }, false)).toBe('wardrobe');
    expect(activityFor({ name: 'settings' }, true)).toBe('playing');
  });
  it('шлём при изменении и раз в 2 минуты', () => {
    const prev = { body: { activity: 'catalog' as const, linkGuests: null }, at: 0 };
    expect(shouldSend(null, { activity: 'catalog' }, 0)).toBe(true);
    expect(shouldSend(prev, { activity: 'catalog', linkGuests: null }, 60_000)).toBe(false);
    expect(shouldSend(prev, { activity: 'playing' }, 1000)).toBe(true);
    expect(shouldSend(prev, { activity: 'catalog', linkGuests: 'licensed' }, 1000)).toBe(true);
    expect(shouldSend(prev, { activity: 'catalog' }, 120_000)).toBe(true);
    // открыли мир — шлём сразу; закрыли — тоже
    expect(shouldSend(prev, { activity: 'catalog', world: { server: 'playvorda.ru:25612', slug: 'immortal' } }, 1000)).toBe(true);
    const open = { body: { activity: 'playing' as const, world: { server: 'playvorda.ru:25612', slug: 'immortal' } }, at: 0 };
    expect(shouldSend(open, { activity: 'playing', world: null }, 1000)).toBe(true);
  });
});
