import { describe, expect, it } from 'vitest';
import { activeRank, listOf, onlineText, pendingKits, pingTone, requestKey, serverOf, shopOf, skyline, wipeText } from './logic';

const anarchy = { id: 'anarchy', name: 'VORDA SPLINT', mode: 'Анархия', state: 'open', ready: true, address: 'mc.playvorda.ru:25577', online: 7, max: 200, up: true, accent: '#e0483a', features: ['a', 1], shop: true, minecraft: '26.3' };

describe('серверы VORDA', () => {
  it('разбирает список: открытые первыми, мусор отброшен', () => {
    const list = listOf({ servers: [{ id: 'sands', name: 'Пески', state: 'soon', ready: false }, anarchy, { id: '../x', state: 'open' }, null, 'x'] });
    expect(list.map((s) => s.id)).toEqual(['anarchy', 'sands']);
    expect(list[0].features).toEqual(['a']);
    expect(list[1].locked).toBe(true);
    expect(listOf(null)).toEqual([]);
  });

  it('у закрытого и «Скоро» нет адреса, цвет — только hex', () => {
    const s = serverOf({ ...anarchy, state: 'soon', accent: 'red;background:url(x)' });
    expect([s.address, s.locked, s.accent]).toEqual([null, true, '#f2a36c']);
    expect(serverOf({ ...anarchy, state: 'weird' }).state).toBe('closed');
  });

  it('онлайн и пинг', () => {
    const s = serverOf(anarchy);
    expect(onlineText(s, null)).toBe('7 из 200 в игре');
    expect(onlineText(s, { online: 9, max: 200, version: null, ms: 30 })).toBe('9 из 200 в игре');
    expect(onlineText(serverOf({ ...anarchy, online: null, up: false }), null)).toBe('Не отвечает');
    expect(onlineText(serverOf({ ...anarchy, state: 'soon' }), null)).toBe('Скоро');
    expect([pingTone(40), pingTone(120), pingTone(400), pingTone(null)]).toEqual(['ok', 'warn', 'bad', 'idle']);
  });

  it('магазин: копейки → ворды, старший действующий ранг, наборы к выдаче', () => {
    const shop = shopOf({
      products: [
        { id: 'rank-spark', kind: 'rank', tier: 1, name: 'Искра', price: 9900, days: 30, perks: ['x'] },
        { id: 'rank-flame', kind: 'rank', tier: 2, name: 'Пламя', price: 24900, days: 30, perks: [] },
        { id: 'kit-traveler', kind: 'kit', name: 'Набор', price: 4900 },
        { id: 'case-splint', kind: 'case', name: 'Ключ', price: 7900 },
        { id: 'core', kind: 'item', name: 'Сердце', price: 14900 },
        { id: 'x', kind: 'god-mode', name: 'Чужое', price: 1 },
      ],
      grants: [
        { id: 'g1', product: 'rank-spark', kind: 'rank', status: 'paid', active: true, expiresAt: '2026-12-26T00:00:00Z' },
        { id: 'g2', product: 'rank-flame', kind: 'rank', status: 'revoked', active: false },
        { id: 'g3', product: 'kit-traveler', kind: 'kit', status: 'paid', active: true },
        { id: 'g4', product: 'case-splint', kind: 'case', status: 'paid', active: true },
        { id: 'g5', product: 'core', kind: 'item', status: 'paid', active: false },
      ],
    });
    expect(shop.products.map((p) => p.price)).toEqual([99, 249, 49, 79, 149, 0]);
    expect(shop.products.map((p) => p.kind)).toEqual(['rank', 'rank', 'kit', 'case', 'item', 'rank']);
    expect(activeRank(shop)?.product.id).toBe('rank-spark');
    expect(pendingKits(shop)).toBe(2);
    expect(activeRank(null)).toBeNull();
  });

  it('вайп: ближний — «через N дней/часов», дальний — датой, прошедший — пусто', () => {
    const now = Date.UTC(2026, 11, 1, 12, 0);
    expect(wipeText(new Date(now + 3 * 864e5).toISOString(), now)).toBe('Вайп через 3 дня');
    expect(wipeText(new Date(now + 5 * 864e5).toISOString(), now)).toBe('Вайп через 5 дней');
    expect(wipeText(new Date(now + 21 * 864e5).toISOString(), now)).toBe('Вайп 22 декабря');
    expect(wipeText(new Date(now + 5 * 3600000).toISOString(), now)).toBe('Вайп через 5 ч');
    expect(wipeText(new Date(now - 1000).toISOString(), now)).toBe('');
    expect(wipeText(null, now)).toBe('');
    expect(serverOf({ id: 'anarchy', state: 'open', wipeAt: 'не дата' }).wipeAt).toBeNull();
  });

  it('ключ покупки разный, рельеф обложки один и тот же для id', () => {
    expect(requestKey()).not.toBe(requestKey());
    expect(requestKey()).toMatch(/^r[0-9a-f]{24}$/);
    expect(skyline('anarchy', 20)).toEqual(skyline('anarchy', 20));
    expect(skyline('anarchy', 20)).not.toEqual(skyline('sands', 20));
    expect(skyline('x', 50).every((v) => v >= 0.12 && v <= 0.95)).toBe(true);
  });
});
