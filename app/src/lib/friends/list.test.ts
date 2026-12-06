import { describe, expect, it } from 'vitest';
import type { Friend } from '../bridge';
import { activityText, buildRows, groupCount, offsets, OFF_FIRST, packOf, sections, sectionAt, seenShort, visibleRange, type ListOptions } from './list';

const fr = (i: number, presence: Friend['presence'], extra: Partial<Friend> = {}): Friend => ({ id: 'f' + i, nick: 'Nick' + String(i).padStart(3, '0'), avatar: 'traveler', presence, activity: null, packId: null, joinable: false, lastSeen: presence === 'offline' ? 1000 + i : null, ...extra });
const many = [...Array.from({ length: 6 }, (_, i) => fr(i, 'playing')), ...Array.from({ length: 14 }, (_, i) => fr(10 + i, i % 4 ? 'online' : 'away')), ...Array.from({ length: 130 }, (_, i) => fr(100 + i, 'offline'))];
const opts = (o: Partial<ListOptions> = {}): ListOptions => ({ q: '', group: 'all', favs: new Set(), groups: [], ...o });

describe('друзья v2: группы и поиск', () => {
  it('делит на «В игре / В сети / Не в сети», избранные — выше, «не в сети» — кто был недавно', () => {
    const s = sections(many, opts({ favs: new Set(['f15']) }));
    expect([s.play.length, s.on.length, s.off.length]).toEqual([6, 14, 130]);
    expect(s.on[0].id).toBe('f15');
    expect(s.off[0].id).toBe('f229');
    expect(s.on.slice(-1)[0].presence).toBe('away');
  });
  it('поиск по нику и по нику Minecraft, без учёта регистра и «ё»', () => {
    const list = [fr(1, 'online', { nick: 'Алёна' }), fr(2, 'offline', { nick: 'steve', playingAs: { kind: 'microsoft', name: 'TheSteve' } }), fr(3, 'online')];
    expect(sections(list, opts({ q: 'алена' })).on.map((f) => f.id)).toEqual(['f1']);
    expect(sections(list, opts({ q: '@thest' })).off.map((f) => f.id)).toEqual(['f2']);
  });
  it('фильтр-группы: избранные и свои группы, числа на чипах', () => {
    const groups = [{ id: 'g1', name: 'Школа', members: ['f1', 'f101', 'nope'] }];
    expect(groupCount(many, 'g1', new Set(), groups)).toBe(2);
    expect(groupCount(many, 'fav', new Set(['f0', 'f2']), groups)).toBe(2);
    const s = sections(many, opts({ group: 'g1', groups }));
    expect([...s.play, ...s.on, ...s.off].map((f) => f.id).sort()).toEqual(['f1', 'f101']);
  });
});

describe('друзья v2: виртуальный список', () => {
  it('«не в сети» — сетка голов по колонкам, первые 40 и «Показать ещё»', () => {
    const rows = buildRows(sections(many, opts()), { closed: {}, offCols: 10, offAll: false, searching: false });
    const heads = rows.filter((r) => r.kind === 'heads');
    expect(heads.length).toBe(OFF_FIRST / 10);
    expect(rows.at(-1)).toMatchObject({ kind: 'more', left: 130 - OFF_FIRST });
    const all = buildRows(sections(many, opts()), { closed: {}, offCols: 9, offAll: true, searching: false });
    expect(all.filter((r) => r.kind === 'heads').length).toBe(Math.ceil(130 / 9));
  });
  it('свёрнутая группа — только заголовок; при поиске раскрывается', () => {
    const s = sections(many, opts());
    expect(buildRows(s, { closed: { on: true }, offCols: 10, offAll: false, searching: false }).filter((r) => r.kind === 'friend').length).toBe(6);
    expect(buildRows(s, { closed: { on: true }, offCols: 10, offAll: false, searching: true }).filter((r) => r.kind === 'friend').length).toBe(20);
  });
  it('окно видимых строк — двоичным поиском, с запасом, без выхода за края', () => {
    const rows = buildRows(sections(many, opts()), { closed: {}, offCols: 4, offAll: true, searching: false });
    const off = offsets(rows);
    expect(off.length).toBe(rows.length + 1);
    const [a, b] = visibleRange(off, 0, 600, 0);
    expect(a).toBe(0);
    expect(off[b - 1]).toBeLessThan(600);
    const mid = off[Math.floor(rows.length / 2)];
    const [c, d] = visibleRange(off, mid, 500, 100);
    expect(off[c]).toBeLessThanOrEqual(mid - 100);
    expect(off[c + 1]).toBeGreaterThan(mid - 100);
    expect(d - c).toBeLessThan(20); // рисуем десяток строк, а не все 60+
    expect(visibleRange(off, off.at(-1)! + 1000, 500)).toEqual([rows.length - 1, rows.length]);
    expect(visibleRange([0], 0, 100)).toEqual([0, 0]);
    expect(sectionAt(rows, rows.length - 1)?.section).toBe('off');
  });
  it('1000 друзей: строки и окно считаются быстро', () => {
    const big = Array.from({ length: 1000 }, (_, i) => fr(i, i < 50 ? 'playing' : i < 200 ? 'online' : 'offline'));
    const t = performance.now();
    for (let k = 0; k < 50; k++) {
      const rows = buildRows(sections(big, opts({ q: k % 2 ? 'nick1' : '' })), { closed: {}, offCols: 10, offAll: true, searching: false });
      visibleRange(offsets(rows), k * 300, 700);
    }
    expect(performance.now() - t).toBeLessThan(500);
  });
});

describe('друзья v2: подписи', () => {
  it('служебный экран — по-русски, игра — название сборки', () => {
    expect(activityText({ presence: 'online', activity: 'settings' })).toBe('В настройках');
    expect(activityText({ presence: 'online', activity: 'what_is_it' })).toBe('В лаунчере');
    expect(activityText({ presence: 'offline', activity: 'Играет' })).toBe('Не в сети');
    expect(packOf({ activity: 'Играет в Immortal' })).toBe('Immortal');
    expect(seenShort(Date.now() - 3 * 3600_000)).toBe('3 ч');
    expect(seenShort(null)).toBe('давно');
  });
});

import { buildGridRows, colsFor, gridOffsets, CARD_H, CARD_GAP } from './list';
describe('друзья 06.12: сетка карточек', () => {
  it('колонки от ширины, «не в сети» — компактнее, мало друзей — крупные', () => {
    expect(colsFor(1000, 'card')).toBe(4);
    expect(colsFor(150, 'card')).toBe(1);
    const rows = buildGridRows(sections(many, opts()), { closed: {}, width: 1000, few: false, searching: false });
    const off = rows.filter((r) => r.kind === 'cards' && r.size === 'mini');
    expect(off.length).toBe(Math.ceil(130 / colsFor(1000, 'mini')));
    expect(rows.filter((r) => r.kind === 'cards' && r.size === 'card').flatMap((r) => (r.kind === 'cards' ? r.list : [])).length).toBe(20);
    const few = buildGridRows(sections(many.slice(-2), opts()), { closed: {}, width: 1000, few: true, searching: false });
    expect(few.map((r) => r.kind === 'cards' && r.size)).toEqual([false, 'big']);
    expect(gridOffsets(few).at(-1)).toBe(44 + CARD_H.big + CARD_GAP);
  });
  it('окно рядов: при 150 друзьях рисуется несколько рядов, а не все', () => {
    const rows = buildGridRows(sections(many, opts()), { closed: {}, width: 900, few: false, searching: false });
    const off = gridOffsets(rows);
    const [a, b] = visibleRange(off, 800, 600, 200);
    expect(b - a).toBeLessThan(8);
    expect(rows.length).toBeGreaterThan(20);
  });
});
