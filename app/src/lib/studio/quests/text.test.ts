import { describe, expect, it } from 'vitest';
import { capsOf, contrast, hasAll, parseLine, patchRange, restyleWhole, writeLine } from './text';

const C120 = capsOf('snbt', '1.20.1');
const C112 = capsOf('legacy112', '1.12.2');

describe('текст FTB: чтение', () => {
  it('&-коды: цвет не сбрасывает жирность, &r сбрасывает, HEX, экранирование', () => {
    const s = parseLine('&lЖир&cКрасный&rПросто &#FF8800ор \\&amp');
    expect(s).toEqual([
      { bold: true, text: 'Жир' },
      { bold: true, color: 'c', text: 'Красный' },
      { text: 'Просто ' },
      { color: '#FF8800', text: 'ор &amp' },
    ]);
  });

  it('подстановки и непонятный JSON — «как есть»', () => {
    expect(parseLine('Смотри {image:ftbquests:x.png width:20} тут')[1]).toMatchObject({ raw: '{image:ftbquests:x.png width:20}' });
    const j = '{"text":"x","hoverEvent":{"action":"show_text","contents":"y"}}';
    expect(parseLine(j)).toEqual([{ text: j, raw: j }]);
  });

  it('JSON-строка: массив, наследование, шрифт и ссылка на квест', () => {
    const s = parseLine('["",{"text":"Глава ","color":"gold","bold":true},{"text":"тут","font":"minecraft:alt","clickEvent":{"action":"change_page","value":"1a2b"}}]');
    expect(s).toEqual([
      { color: '6', bold: true, text: 'Глава ' },
      { font: 'minecraft:alt', link: '0000000000001A2B', text: 'тут' },
    ]);
  });
});

describe('текст FTB: запись', () => {
  it('без шрифта — &-коды; смена цвета при жирном — через &r', () => {
    const line = writeLine(
      [
        { text: 'Жир', bold: true },
        { text: 'Красный', bold: true, color: 'c' },
        { text: ' и {скобка} & ', color: 'c' },
      ],
      C120,
    );
    expect(line).toBe('&lЖир&r&c&lКрасный&r&c и \\{скобка} \\& ');
    expect(parseLine(line).map((s) => s.text).join('')).toBe('ЖирКрасный и {скобка} & ');
  });

  it('шрифт или ссылка — JSON-строка, которую FTB узнаёт по `["`', () => {
    const line = writeLine([{ text: 'Руны', font: 'minecraft:alt', color: '#88CCFF' }, { text: ' квест', link: '00000000000000AB', underline: true }], C120);
    expect(line.startsWith('["",')).toBe(true);
    expect(parseLine(line)).toEqual([
      { text: 'Руны', font: 'minecraft:alt', color: '#88CCFF' },
      { text: ' квест', link: '00000000000000AB', underline: true },
    ]);
  });

  it('1.12: HEX → ближайший ванильный, шрифт и ссылка снимаются', () => {
    expect(writeLine([{ text: 'a', color: '#FFAA10', font: 'minecraft:alt' }], C112)).toBe('&6a');
    expect(capsOf('snbt', '1.21.5').links).toBe(false);
    expect(capsOf('json5', '26.1').json).toBe(true);
  });

  it('туда-обратно без потерь для строк книги', () => {
    for (const s of ['&6&lЗолото', 'Обычный текст', '&9Ссылка {open_url:https://x.ru text:Сайт} дальше', '{@pagebreak}', '&#12AB34Хекс']) {
      expect(writeLine(parseLine(s), C120)).toBe(s);
    }
  });
});

describe('правка выделения', () => {
  it('жирный на части слова, переключатель, сброс', () => {
    const s = parseLine('Привет мир');
    const b = patchRange(s, 0, 6, { bold: true });
    expect(writeLine(b, C120)).toBe('&lПривет&r мир');
    expect(hasAll(b, 0, 6, 'bold')).toBe(true);
    expect(hasAll(b, 0, 8, 'bold')).toBe(false);
    expect(writeLine(patchRange(b, 0, 10, 'reset'), C120)).toBe('Привет мир');
  });

  it('тема книги перекрашивает название целиком, ключ перевода не трогает', () => {
    expect(restyleWhole('&cСтарое', { color: '#FFE08A' }, C120)).toBe('&#FFE08AСтарое');
    expect(restyleWhole('{ftbquests.chapter.x}', { color: '6' }, C120)).toBe('{ftbquests.chapter.x}');
  });

  it('контраст: тёмно-синий на тёмном фоне плохо читается', () => {
    expect(contrast(0x0000aa, 0x101020)).toBeLessThan(3);
    expect(contrast(0xffff55, 0x101020)).toBeGreaterThan(7);
  });
});
