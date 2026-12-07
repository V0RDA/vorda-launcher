import { describe, expect, it } from 'vitest';
import { mockApi } from './api';
import { onDuoChanged } from './hook';
import { localPair } from './link';
import { colorOf, conflictText, journalRows, marksBy, mergeJournal, parseMsg, valueText } from './logic';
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

const wait = (ms = 200) => new Promise((r) => setTimeout(r, ms));
const title = (c: MockCore, q: string) => get(c.docs.quests, parse(`chapters[C1].quests[${q}].title`), 'quests');

async function pair() {
  const hostCore = new MockCore({ quests: book(), world: world() });
  const guestCore = new MockCore({ quests: { title: 'старое' } });
  const host = await DuoSession.open('mill', { nick: 'author', avatar: 'fox' }, mockApi(hostCore), 'fabric 1.20.1 · 13');
  const [h, g] = localPair(5);
  host.accept(h);
  const guest = DuoSession.join('mill-copy', { nick: 'Mykola_Bud', avatar: 'knight' }, mockApi(guestCore), 'fabric 1.20.1 · 13', g);
  await wait();
  return { hostCore, guestCore, host, guest };
}

describe('studio duo', () => {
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
    await wait();
    expect(title(hostCore, 'Q1')).toBe('Хлеб для мельника');
    expect(reloads).toEqual(['host']);
    expect(host.journal[0].label).toBe('Квест «2× хлеб»: название «2× хлеб» → «Хлеб для мельника»');
    expect(guest.journal).toHaveLength(1);
    // и обратно: хозяин двигает квест — у гостя на месте
    hostCore.edit('quests', 'chapters[C1].quests[Q2].x', 5);
    await host.saved('quests');
    await wait();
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
    await wait();
    // правка хозяина успела раньше: у гостя — конфликт, у хозяина значение не тронуто
    expect(get(hostCore.docs.quests, parse('chapters[C1].quests[Q1].rewards[R1].count'), 'quests')).toBe(4);
    expect(guest.conflicts).toHaveLength(1);
    const t = conflictText(guest.conflicts[0]);
    expect(t.who).toBe('author');
    expect(t.mine).toBe('10');
    expect(t.theirs).toBe('4');
    await guest.resolve(guest.conflicts[0], true);
    await wait();
    expect(get(hostCore.docs.quests, parse('chapters[C1].quests[Q1].rewards[R1].count'), 'quests')).toBe(10);
    expect(guest.conflicts).toHaveLength(0);
  });

  it('take theirs puts the host value into the guest copy', async () => {
    const { hostCore, guestCore, host, guest } = await pair();
    hostCore.edit('world', 'spawn', [5, 70, 5]);
    await host.saved('world');
    guestCore.edit('world', 'spawn', [9, 9, 9]);
    await guest.saved('world');
    await wait();
    await guest.resolve(guest.conflicts[0], false);
    expect(guestCore.docs.world!.spawn).toEqual([5, 70, 5]);
    expect(guestCore.local('world', 'x')).toEqual([]);
  });

  it('anyone can undo someone else’s edit', async () => {
    const { hostCore, guestCore, host, guest } = await pair();
    guestCore.edit('world', 'rules.doDaylightCycle', false);
    await guest.saved('world');
    await wait();
    expect(hostCore.docs.world!.rules).toEqual({ doDaylightCycle: false });
    const seq = host.journal[0].seq;
    await host.undo(seq);
    await wait();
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
    await wait();
    const g = host.members.find((m) => m.nick === 'Mykola_Bud')!;
    expect(g.cur).toEqual([3, 1]);
    expect([...marksBy(host.members, 'author', 'quests', 'chapter:C1').keys()]).toEqual(['Q2']);
  });

  it('another pack is refused, kick closes the guest', async () => {
    const hostCore = new MockCore({ quests: book() });
    const host = await DuoSession.open('mill', { nick: 'author', avatar: 'fox' }, mockApi(hostCore), 'A');
    const [h, g] = localPair(5);
    host.accept(h);
    const guest = DuoSession.join('x', { nick: 'other', avatar: 'mage' }, mockApi(new MockCore({})), 'B', g);
    await wait();
    expect(guest.status).toBe('closed');
    expect(guest.note).toContain('другая сборка');

    const p = await pair();
    p.host.kick('Mykola_Bud');
    await wait();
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
  });
});
