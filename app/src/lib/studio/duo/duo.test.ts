import { describe, expect, it } from 'vitest';
import { mockApi } from './api';
import { onDuoChanged } from './hook';
import { localPair } from './link';
import { colorOf, conflictText, journalRows, marksBy, mergeJournal, objectOf, parseMsg, valueText } from './logic';
import { MockCore, get, parse } from './mockcore';
import { DuoSession } from './session.svelte';
import type { Op } from './types';

const book = () => ({
  title: 'Мельница',
  chapters: [
    {
      id: 'C1',
      title: 'Приезд',
      quests: [
        { id: 'Q1', title: '2× хлеб', x: 0, y: 0, rewards: [{ id: 'R1', item: 'minecraft:bread', count: 6 }] },
        { id: 'Q2', title: 'Мотыга', x: 2, y: 0, rewards: [] },
      ],
    },
  ],
});
const world = () => ({ spawn: [0, 64, 0], rules: { doDaylightCycle: true } });

/** Ждём нужного состояния, а не фиксированное время: под нагрузкой машина подвисает на секунды. */
async function until(ok: () => boolean, ms = 15_000) {
  const t0 = Date.now();
  while (!ok() && Date.now() - t0 < ms) await new Promise((r) => setTimeout(r, 10));
}
const title = (c: MockCore, q: string) => get(c.docs.quests, parse(`chapters[C1].quests[${q}].title`), 'quests');

async function pair() {
  const hostCore = new MockCore({ quests: book(), world: world() });
  const guestCore = new MockCore({ quests: { title: 'старое' } });
  const host = await DuoSession.open('mill', { nick: 'author', avatar: 'fox' }, mockApi(hostCore, 0), 'fabric 1.20.1 · 13');
  const [h, g] = localPair(0);
  host.accept(h);
  const guest = DuoSession.join('mill-copy', { nick: 'Mykola_Bud', avatar: 'knight' }, mockApi(guestCore, 0), 'fabric 1.20.1 · 13', g);
  await until(() => guest.status === 'live' && host.members.length === 2 && guest.members.length === 2);
  return { hostCore, guestCore, host, guest };
}

describe('studio duo', { timeout: 20_000 }, () => {
  it('guest joins and gets the host book', async () => {
    const { guestCore, host, guest } = await pair();
    expect(guest.status).toBe('live');
    expect(title(guestCore, 'Q1')).toBe('2× хлеб');
    expect(host.members.map((m) => m.nick)).toEqual(['author', 'Mykola_Bud']);
    expect(guest.members.map((m) => m.nick)).toEqual(['author', 'Mykola_Bud']);
  });

  it('edit on one side shows up on the other, with journal and reload signal', async () => {
    const { hostCore, guestCore, host, guest } = await pair();
    const reloads: string[] = [];
    const off = onDuoChanged('mill', 'quests', () => reloads.push('host'));
    guestCore.edit('quests', 'chapters[C1].quests[Q1].title', 'Хлеб для мельника');
    await guest.saved('quests');
    await until(() => title(hostCore, 'Q1') === 'Хлеб для мельника' && guest.journal.length === 1);
    expect(title(hostCore, 'Q1')).toBe('Хлеб для мельника');
    expect(reloads).toEqual(['host']);
    expect(host.journal[0].label).toBe('Квест «2× хлеб»: название «2× хлеб» → «Хлеб для мельника»');
    expect(guest.journal).toHaveLength(1);
    // и обратно: хозяин двигает квест — у гостя на месте
    hostCore.edit('quests', 'chapters[C1].quests[Q2].x', 5);
    await host.saved('quests');
    await until(() => get(guestCore.docs.quests, parse('chapters[C1].quests[Q2].x'), 'quests') === 5 && guest.recent.length > 0);
    expect(get(guestCore.docs.quests, parse('chapters[C1].quests[Q2].x'), 'quests')).toBe(5);
    expect(guest.recent[0].by).toBe('author');
    off();
  });

  it('same reward changed by both — clear choice, nothing lost silently', async () => {
    const { hostCore, guestCore, host, guest } = await pair();
    hostCore.edit('quests', 'chapters[C1].quests[Q1].rewards[R1].count', 4);
    await host.saved('quests');
    guestCore.edit('quests', 'chapters[C1].quests[Q1].rewards[R1].count', 10);
    await guest.saved('quests');
    await until(() => guest.conflicts.length > 0);
    // правка хозяина успела раньше: у гостя — конфликт, у хозяина значение не тронуто
    expect(get(hostCore.docs.quests, parse('chapters[C1].quests[Q1].rewards[R1].count'), 'quests')).toBe(4);
    expect(guest.conflicts).toHaveLength(1);
    const t = conflictText(guest.conflicts[0]);
    expect(t.who).toBe('author');
    expect(t.mine).toBe('10');
    expect(t.theirs).toBe('4');
    await guest.resolve(guest.conflicts[0], true);
    await until(() => get(hostCore.docs.quests, parse('chapters[C1].quests[Q1].rewards[R1].count'), 'quests') === 10);
    expect(get(hostCore.docs.quests, parse('chapters[C1].quests[Q1].rewards[R1].count'), 'quests')).toBe(10);
    expect(guest.conflicts).toHaveLength(0);
  });

  it('take theirs puts the host value into the guest copy', async () => {
    const { hostCore, guestCore, host, guest } = await pair();
    hostCore.edit('world', 'spawn', [5, 70, 5]);
    await host.saved('world');
    guestCore.edit('world', 'spawn', [9, 9, 9]);
    await guest.saved('world');
    await until(() => guest.conflicts.length > 0);
    await guest.resolve(guest.conflicts[0], false);
    expect(guestCore.docs.world!.spawn).toEqual([5, 70, 5]);
    expect(guestCore.local('world', 'x')).toEqual([]);
  });

  it('anyone can undo someone else’s edit', async () => {
    const { hostCore, guestCore, host, guest } = await pair();
    guestCore.edit('world', 'rules.doDaylightCycle', false);
    await guest.saved('world');
    await until(() => host.journal.length > 0);
    expect(hostCore.docs.world!.rules).toEqual({ doDaylightCycle: false });
    const seq = host.journal[0].seq;
    await host.undo(seq);
    await until(() => (guestCore.docs.world!.rules as { doDaylightCycle: boolean }).doDaylightCycle === true && host.journal.length === 2 && guest.journal.length === 2);
    expect(hostCore.docs.world!.rules).toEqual({ doDaylightCycle: true });
    expect(guestCore.docs.world!.rules).toEqual({ doDaylightCycle: true });
    const rows = journalRows(host.journal);
    expect(rows[0].op.label.startsWith('Отмена: ')).toBe(true);
    expect(rows.find((r) => r.op.seq === seq)?.undone).toBe(true);
    expect(rows.find((r) => r.op.seq === seq)?.canUndo).toBe(false);
  });

  it('presence: cursor and what the friend is editing', async () => {
    const { host, guest } = await pair();
    guest.here({ m: 'quests', scope: 'chapter:C1', sel: 'Q2', cur: [3, 1], doing: 'правит главу «Приезд»' });
    await until(() => !!host.members.find((m) => m.nick === 'Mykola_Bud')?.cur);
    const g = host.members.find((m) => m.nick === 'Mykola_Bud')!;
    expect(g.cur).toEqual([3, 1]);
    expect([...marksBy(host.members, 'author', 'quests', 'chapter:C1').keys()]).toEqual(['Q2']);
  });

  it('another pack is refused, kick closes the guest', async () => {
    const hostCore = new MockCore({ quests: book() });
    const host = await DuoSession.open('mill', { nick: 'author', avatar: 'fox' }, mockApi(hostCore, 0), 'A');
    const [h, g] = localPair(0);
    host.accept(h);
    const guest = DuoSession.join('x', { nick: 'other', avatar: 'mage' }, mockApi(new MockCore({}), 0), 'B', g);
    await until(() => guest.status === 'closed');
    expect(guest.status).toBe('closed');
    expect(guest.note).toContain('другая сборка');

    const p = await pair();
    p.host.kick('Mykola_Bud');
    await until(() => p.guest.status === 'closed' && p.host.members.length === 1);
    expect(p.guest.status).toBe('closed');
    expect(p.host.members.map((m) => m.nick)).toEqual(['author']);
  });

  it('messages from the wire are checked', () => {
    expect(parseMsg('{"t":"ops","batch":[]}')).toBeNull();
    expect(parseMsg('not json')).toBeNull();
    expect(parseMsg(JSON.stringify({ t: 'here', nick: 'x', here: { cur: [1e9, 0] } }))).toBeNull();
    expect(parseMsg(JSON.stringify({ t: 'file', m: 'quests', name: '../evil.png', data: '' }))).toBeNull();
    expect(parseMsg(JSON.stringify({ t: 'hello', v: 1, nick: '<script>', avatar: 'fox', slug: 's', pack: 'p' }))).toBeNull();
    const op: Op = { v: 1, id: 'a1', by: 'x', at: 1, seq: 0, m: 'quests', k: 'set', path: 'title', before: 1, after: 2, label: '' };
    expect(parseMsg(JSON.stringify({ t: 'ops', batch: [op] }))).not.toBeNull();
    expect(parseMsg(JSON.stringify({ t: 'ops', batch: [{ ...op, m: 'evil' }] }))).toBeNull();
    expect(parseMsg(JSON.stringify({ t: 'applied', ops: [op] })), 'подтверждение без номера').toBeNull();
  });

  it('small helpers', () => {
    expect(colorOf('Mykola_Bud')).toBe(colorOf('mykola_bud'));
    expect(valueText(null)).toBe('нет (удалено)');
    expect(valueText([1, 2, 3])).toBe('1, 2, 3');
    expect(valueText({ title: 'Хлеб' })).toBe('«Хлеб»');
    const a = { v: 1, id: 'a', by: 'x', at: 1, seq: 1, m: 'quests', k: 'set', path: 'p', before: 1, after: 2, label: '' } as Op;
    expect(mergeJournal([a], [a, { ...a, seq: 2 }]).map((o) => o.seq)).toEqual([1, 2]);
    // двоеточие внутри названия — часть объекта (тест на двух профилях, 08.12)
    expect(objectOf('Квест «Бастион: штурм»: название «а» → «б»')).toBe('Квест «Бастион: штурм»');
    expect(objectOf('Награда: предмет')).toBe('Награда');
  });
});

describe('studio duo wire', () => {
  it('splits big messages and puts them back, junk is dropped', async () => {
    const { Assembler, split } = await import('./wire');
    const raw = 'я'.repeat(150_000);
    const frames = split(raw, 7, 60_000);
    expect(frames).toHaveLength(3);
    const a = new Assembler();
    expect(a.push(frames[2])).toBeNull();
    expect(a.push(frames[2])).toBeNull(); // повтор куска
    expect(a.push(frames[0])).toBeNull();
    expect(a.push(frames[1])).toBe(raw);
    expect(a.push('мусор')).toBeNull();
    expect(a.push('1|5|3|x')).toBeNull(); // номер за пределами
    expect(new Assembler(100).push(split('x'.repeat(200), 1, 60)[0])).toBeNull(); // больше предела
    expect(a.push(split('{"t":"x"}', 9)[0])).toBe('{"t":"x"}');
  });

  it('relay frames are sealed: the other side opens, the site and the sender cannot', async () => {
    const { newKeys, sharedKey, seal, open, keyCheck } = await import('./wire');
    const h = await newKeys();
    const g = await newKeys();
    const kh = await sharedKey(h, g.pub, 'sess1');
    const kg = await sharedKey(g, h.pub, 'sess1');
    const box = await seal(kh, '{"t":"ops"}', 'h2g');
    expect(await open(kg, box, 'h2g')).toBe('{"t":"ops"}');
    expect(await open(kg, box, 'g2h')).toBeNull(); // вернуть отправителю нельзя
    const other = await sharedKey(g, h.pub, 'sess2');
    expect(await open(other, box, 'h2g')).toBeNull(); // ключ другого сеанса
    const evil = await newKeys();
    expect(await open(await sharedKey(evil, h.pub, 'sess1'), box, 'h2g')).toBeNull(); // сайт подменил ключ — не прочтёт
    expect(await open(kg, box.slice(0, -2) + 'AA', 'h2g')).toBeNull(); // испорчено в пути
    expect(await keyCheck(h.pub, g.pub)).toBe(await keyCheck(g.pub, h.pub));
    await expect(sharedKey(h, 'короткий', 's')).rejects.toThrow('Ключ друга');
  });
});
