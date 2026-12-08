import { describe, expect, it } from 'vitest';
import { mergeBooks, mergeTheme } from './duomerge';
import { changeCount } from './logic';
import type { Book, Quest } from './types';

// Сценарий теста двух профилей (docs/handoff/studio-duo.md): у меня несохранённая правка, друг сохранил книгу —
// его правка уже на диске, revs там новые. Раньше панель отказывала («Файл … изменился после открытия Студии»).
const quest = (id: string, title = '', x = 0): Quest => ({
  id, x, y: 0, size: 1, shape: '', title, subtitle: '', description: [], deps: [], icon: null, optional: false, hideLines: false,
  tasks: [{ id: id + 'T', type: 'item', item: { id: 'minecraft:stone', count: 1 }, count: 1, target: '', title: '' }],
  rewards: [{ id: id + 'R', type: 'xp', item: null, count: 10, command: '', table: '', title: '' }],
});
const disk = (rev: string): Book => ({
  format: 'snbt', readOnly: null, version: 13, langMode: 'inline', lang: 'en_us', languages: ['en_us'], itemStyle: 'plain', title: 'Книга', defaultShape: 'circle',
  groups: [{ id: 'G1', title: 'Начало' }],
  chapters: [
    { id: 'C1', filename: 'a', title: 'Старт', subtitle: [], group: 'G1', icon: null, order: 0, defaultShape: '', quests: [quest('A', 'Руда'), quest('B', 'Слиток', 2)] },
    { id: 'C2', filename: 'b', title: 'Механизмы', subtitle: [], group: 'G1', icon: null, order: 1, defaultShape: '', quests: [quest('D', 'Пресс')] },
  ],
  tables: [], revs: { 'chapters/a.snbt': rev, 'chapters/b.snbt': rev }, problems: [],
});
const clone = <T>(v: T): T => JSON.parse(JSON.stringify(v));
const q = (b: Book, id: string) => b.chapters.flatMap((c) => c.quests).find((x) => x.id === id)!;
const three = () => {
  const base = disk('r1');
  return { base, mine: clone(base), theirs: { ...clone(base), revs: { 'chapters/a.snbt': 'r2', 'chapters/b.snbt': 'r1' } } };
};

describe('Студия вдвоём: правка друга поверх моей несохранённой', () => {
  it('разные квесты: обе правки в книге, revs — с диска, сохранение пройдёт', () => {
    const { base, mine, theirs } = three();
    q(mine, 'A').title = 'Цинковая руда';
    q(theirs, 'B').title = 'Цинковый слиток';
    const r = mergeBooks(base, mine, theirs);
    expect(r.conflicts).toEqual([]);
    expect(q(r.book, 'A').title).toBe('Цинковая руда');
    expect(q(r.book, 'B').title).toBe('Цинковый слиток');
    expect(r.book.revs['chapters/a.snbt']).toBe('r2');
    // после слияния base = книга друга: несохранённой остаётся только моя правка
    expect(changeCount(theirs, r.book)).toBe(1);
  });

  it('один квест, разные поля: оба поля, без вопросов', () => {
    const { base, mine, theirs } = three();
    q(mine, 'A').title = 'Цинковая руда';
    q(mine, 'A').tasks[0].count = 16;
    q(theirs, 'A').subtitle = 'Ищи у воды';
    q(theirs, 'A').x = 4;
    q(theirs, 'A').rewards.push({ id: 'AR2', type: 'item', item: { id: 'minecraft:bread', count: 2 }, count: 2, command: '', table: '', title: '' });
    const r = mergeBooks(base, mine, theirs);
    expect(r.conflicts).toEqual([]);
    expect(q(r.book, 'A')).toMatchObject({ title: 'Цинковая руда', subtitle: 'Ищи у воды', x: 4, y: 0 });
    expect(q(r.book, 'A').tasks[0].count).toBe(16);
    expect(q(r.book, 'A').rewards.map((x) => x.id)).toEqual(['AR', 'AR2']);
  });

  it('одно поле у обоих: пока моё, выбор «Взять у друга» ставит его значение', () => {
    const { base, mine, theirs } = three();
    q(mine, 'A').title = 'Моя руда';
    q(mine, 'A').tasks[0].count = 8;
    q(theirs, 'A').title = 'Руда друга';
    q(theirs, 'A').tasks[0].count = 32;
    const r = mergeBooks(base, mine, theirs);
    expect(q(r.book, 'A').title).toBe('Моя руда');
    expect(r.conflicts.map((c) => [c.where, c.field, c.mine, c.theirs])).toEqual([
      ['Квест «Моя руда»', 'название', 'Моя руда', 'Руда друга'],
      ['Квест «Моя руда» · задача 1', 'количество', '8', '32'],
    ]);
    r.conflicts[0].take(r.book);
    expect(q(r.book, 'A').title).toBe('Руда друга');
    expect(q(r.book, 'A').tasks[0].count).toBe(8); // второй конфликт не тронут — моё
    r.conflicts[1].take(r.book);
    expect(q(r.book, 'A').tasks[0].count).toBe(32);
  });

  it('добавили оба, друг удалил то, что я правил, друг перенёс квест в другую главу', () => {
    const { base, mine, theirs } = three();
    mine.chapters[0].quests.push(quest('new:1', 'Мой новый'));
    theirs.chapters[1].quests.push(quest('E', 'Новый друга'));
    q(mine, 'B').description = ['Плавь в печи'];
    theirs.chapters[0].quests = theirs.chapters[0].quests.filter((x) => x.id !== 'B');
    // друг перенёс D в «Старт», я поменял D название
    theirs.chapters[0].quests.push(...theirs.chapters[1].quests.splice(0, 1));
    q(mine, 'D').title = 'Механический пресс';
    const r = mergeBooks(base, mine, theirs);
    const ids = (i: number) => r.book.chapters[i].quests.map((x) => x.id);
    expect(ids(0)).toEqual(['A', 'B', 'new:1', 'D']); // мой порядок, перенесённый другом — следом
    expect(ids(1)).toEqual(['E']);
    expect(q(r.book, 'D').title).toBe('Механический пресс');
    expect(r.conflicts.map((c) => [c.where, c.field, c.theirs])).toEqual([['Квест «Слиток»', 'квест целиком', 'удалено']]);
    r.conflicts[0].take(r.book);
    expect(r.book.chapters[0].quests.some((x) => x.id === 'B')).toBe(false);
  });

  it('я удалил квест, друг его правил: пока удалён, «Взять у друга» возвращает его в главу', () => {
    const { base, mine, theirs } = three();
    mine.chapters[1].quests = [];
    q(theirs, 'D').subtitle = 'Сердце цеха';
    const r = mergeBooks(base, mine, theirs);
    expect(r.book.chapters[1].quests).toEqual([]);
    expect(r.conflicts).toHaveLength(1);
    r.conflicts[0].take(r.book);
    expect(q(r.book, 'D').subtitle).toBe('Сердце цеха');
  });

  it('друг удалил главу, а я правил квест в ней — глава остаётся со всеми квестами, выбор по главе', () => {
    const { base, mine, theirs } = three();
    theirs.chapters = theirs.chapters.slice(0, 1);
    q(mine, 'D').title = 'Пресс!';
    const r = mergeBooks(base, mine, theirs);
    expect(r.book.chapters.map((c) => c.id)).toEqual(['C1', 'C2']);
    expect(r.conflicts.map((c) => [c.where, c.field])).toEqual([['Глава «Механизмы»', 'глава целиком']]);
    r.conflicts[0].take(r.book);
    expect(r.book.chapters.map((c) => c.id)).toEqual(['C1']);
  });

  it('группы, поля главы и тема — по тем же правилам', () => {
    const { base, mine, theirs } = three();
    mine.groups[0].title = 'Моё начало';
    theirs.groups[0].title = 'Начало друга';
    mine.chapters[0].subtitle = ['Первые шаги'];
    theirs.chapters[0].icon = { id: 'minecraft:stone', count: 1 };
    const r = mergeBooks(base, mine, theirs);
    expect(r.book.chapters[0]).toMatchObject({ subtitle: ['Первые шаги'], icon: { id: 'minecraft:stone', count: 1 } });
    expect(r.conflicts.map((c) => [c.where, c.field])).toEqual([['Группа «Моё начало»', 'название']]);
    expect(mergeTheme({ a: '1', b: '1' }, { a: '2', b: '1' }, { a: '3', b: '3', c: '3' })).toEqual({ a: '2', b: '3', c: '3' });
  });

  it('сценарий двух профилей: сохранение со старыми revs ядро отвергло бы, после слияния — проходит, на диске обе правки', () => {
    // ядро (book.rs apply): revs модели должны совпасть с файлами на диске
    let onDisk = disk('r1');
    const save = (model: Book) => {
      for (const [f, r] of Object.entries(model.revs)) if (onDisk.revs[f] !== r) throw new Error(`Файл ${f} изменился после открытия Студии`);
      onDisk = { ...clone(model), revs: Object.fromEntries(Object.keys(model.revs).map((f) => [f, onDisk.revs[f] + '+'])) };
    };
    // оба открыли книгу
    const myBase = clone(onDisk);
    const mine = clone(onDisk);
    const friend = clone(onDisk);
    q(mine, 'A').title = 'Моя правка'; // не сохранено
    q(friend, 'D').description = ['Правка друга'];
    save(friend); // друг сохранил первым
    expect(() => save(clone(mine))).toThrow('изменился после открытия'); // так было
    const r = mergeBooks(myBase, mine, clone(onDisk));
    expect(r.conflicts).toEqual([]);
    save(r.book);
    expect(q(onDisk, 'A').title).toBe('Моя правка');
    expect(q(onDisk, 'D').description).toEqual(['Правка друга']);
  });

  it('нет моих правок — книга друга как есть, без вопросов', () => {
    const { base, theirs } = three();
    q(theirs, 'A').title = 'Новое';
    const r = mergeBooks(base, clone(base), theirs);
    expect(r.conflicts).toEqual([]);
    expect(changeCount(theirs, r.book)).toBe(0);
    expect(JSON.stringify(r.book)).toBe(JSON.stringify(theirs));
  });
});
