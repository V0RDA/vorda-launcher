import { describe, expect, it } from 'vitest';
import { compact, hasSlop, PHRASE_MAX, playTime, plural, relTime, shortPhrase } from './text';

describe('shortPhrase', () => {
  it('убирает «Название:» и оборот «для тех, кому»', () => {
    const p = shortPhrase('RLCraft: приключенческое прохождение для тех, кому хочется развивать героя. Второе.', 'RLCraft');
    expect(p).toBe('Приключенческое прохождение');
    expect(hasSlop(p)).toBe(false);
  });
  it('не длиннее 90 знаков и не обрывается на союзе', () => {
    const long = 'Строишь заводы и поезда и автоматизируешь всё вокруг и летаешь на дирижаблях и копаешь шахты и снова строишь и';
    const p = shortPhrase(long);
    expect(p.length).toBeLessThanOrEqual(PHRASE_MAX);
    expect(p.endsWith(' и')).toBe(false);
  });
  it('оставляет короткое предложение как есть', () => {
    expect(shortPhrase('Строишь заводы и поезда.')).toBe('Строишь заводы и поезда');
  });
});

describe('hasSlop', () => {
  it('ловит штампы', () => {
    expect(hasSlop('Погрузитесь в невероятный мир')).toBe(true);
    expect(hasSlop('Эпичное приключение')).toBe(true);
    expect(hasSlop('Строишь заводы и поезда, 180 модов')).toBe(false);
  });
});

describe('plural и форматирование', () => {
  it('склоняет', () => {
    expect(plural(1, ['мод', 'мода', 'модов'])).toBe('мод');
    expect(plural(3, ['мод', 'мода', 'модов'])).toBe('мода');
    expect(plural(11, ['мод', 'мода', 'модов'])).toBe('модов');
    expect(plural(21, ['мод', 'мода', 'модов'])).toBe('мод');
    expect(plural(242, ['мод', 'мода', 'модов'])).toBe('мода');
  });
  it('время в игре', () => {
    expect(playTime(0)).toBe('ещё не играл');
    expect(playTime(45)).toBe('45 мин');
    expect(playTime(130)).toBe('2 ч 10 мин');
    expect(playTime(3000)).toBe('50 ч');
  });
  it('относительное время', () => {
    const now = 1_000_000_000_000;
    expect(relTime(null, now)).toBe('ещё не запускалась');
    expect(relTime(now - 30_000, now)).toBe('только что');
    expect(relTime(now - 5 * 60_000, now)).toBe('5 мин назад');
    expect(relTime(now - 3 * 86_400_000, now)).toBe('3 дня назад');
  });
  it('compact', () => {
    expect(compact(30_508_709)).toBe('30,5 млн');
    expect(compact(12_400)).toBe('12 тыс.');
  });
});
