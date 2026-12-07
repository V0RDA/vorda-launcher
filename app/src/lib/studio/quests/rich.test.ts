import { describe, expect, it } from 'vitest';
import { hasFlag, insert, patch, read, remove, textOf, wordEdge, write } from './rich';
import { capsOf } from './text';

const C = capsOf('snbt', '1.20.1');

describe('правка текста с оформлением', () => {
  it('набор продолжает стиль слева, Enter делит строку', () => {
    let lines = read(['&6Золото и']);
    let r = insert(lines, { l: 0, c: 6 }, '!');
    expect(write(r.lines, [], C)).toEqual(['&6Золото! и']);
    r = insert(r.lines, { l: 0, c: 7 }, '\n');
    expect(r.at).toEqual({ l: 1, c: 0 });
    expect(write(r.lines, [], C)).toEqual(['&6Золото!', '&6 и']);
    lines = r.lines;
    expect(textOf(lines, { l: 0, c: 3 }, { l: 1, c: 2 })).toBe('ото!\n и');
  });

  it('удаление через строки склеивает их', () => {
    const lines = read(['Один', '&lДва', 'Три']);
    const r = remove(lines, { l: 2, c: 1 }, { l: 0, c: 2 });
    expect(r.at).toEqual({ l: 0, c: 2 });
    expect(write(r.lines, [], C)).toEqual(['Одри']);
  });

  it('подстановка неделима и сохраняется', () => {
    const src = ['Смотри {image:ftbquests:x.png width:20} тут'];
    const lines = read(src);
    // выделение задевает подстановку частично — она остаётся
    const r = remove(lines, { l: 0, c: 3 }, { l: 0, c: 10 });
    expect(write(r.lines, [], C)[0]).toBe('Смо{image:ftbquests:x.png width:20} тут');
    // целиком — удаляется
    expect(write(remove(lines, { l: 0, c: 7 }, { l: 0, c: 39 }).lines, [], C)[0]).toBe('Смотри  тут');
    // нетронутые строки пишутся как были (JSON не переписывается в другом порядке ключей)
    const j = ['{"text":"a","color":"gold"}'];
    expect(write(read(j), j, C)).toEqual(j);
  });

  it('стиль на выделение через две строки', () => {
    const lines = read(['абв', 'где']);
    const b = patch(lines, { l: 0, c: 1 }, { l: 1, c: 2 }, { bold: true });
    expect(write(b, [], C)).toEqual(['а&lбв', '&lгд&rе']);
    expect(hasFlag(b, { l: 0, c: 1 }, { l: 1, c: 2 }, 'bold')).toBe(true);
    expect(hasFlag(b, { l: 0, c: 0 }, { l: 1, c: 2 }, 'bold')).toBe(false);
  });

  it('границы слова', () => {
    const sp = read(['Привет, мир дом'])[0];
    expect(wordEdge(sp, 11, -1)).toBe(8);
    expect(wordEdge(sp, 6, 1)).toBe(11);
  });
});
