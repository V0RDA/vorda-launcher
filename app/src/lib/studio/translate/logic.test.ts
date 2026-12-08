import { describe, expect, it } from 'vitest';
import { codesProblem, groupSources, lines, minutesText, offerTranslate, percent, pieces, quotaPlan, runText, segments, stoppedByUser, stopText, tokens } from './logic';
import type { Counts, Quota, RunStatus, SourceRow } from './types';

const counts = (o: Partial<Counts>): Counts => ({ total: 0, mod: 0, pack: 0, game: 0, same: 0, cache: 0, ai: 0, manual: 0, none: 0, reviewed: 0, problems: 0, ...o });

describe('коды форматирования — как в ядре и на сайте', () => {
  it('все семейства кодов', () => {
    expect(tokens('§6Mana§r: %s / %1$d %.2f%% {0} {1,number} \\n\n<b>x</b> $(item)y$() {@pagebreak} &a')).toEqual([
      '§6', '§r', '%s', '%1$d', '%.2f', '%%', '{0}', '{1,number}', '\\n', '\n', '<b>', '</b>', '$(item)', '$()', '{@pagebreak}',
    ]);
    expect(tokens('Use &aGreen', 'quest')).toEqual(['&a']);
    expect(tokens('R&D for {player}')).toEqual([]);
    expect(tokens('100% sure')).toEqual(['% s']);
  });
  it('потерянный и лишний код', () => {
    expect(codesProblem('Summons a {0} for {1}', 'Призывает на {1}')).toBe('нет {0}');
    expect(codesProblem('Energy', 'Энергия %s')).toBe('лишний %s');
    expect(codesProblem('A {0} {1}', 'Б {1} {0}')).toBeNull();
    expect(codesProblem('Line\nTwo', 'Строка', 'book')).toBe('нет ↵');
  });
  it('подсветка кодов', () => {
    expect(pieces('Needs %s mana')).toEqual([
      { t: 'Needs ', code: false },
      { t: '%s', code: true },
      { t: ' mana', code: false },
    ]);
  });
});

describe('сводка', () => {
  it('доли и процент', () => {
    const c = counts({ total: 200, mod: 90, game: 10, cache: 40, ai: 20, manual: 10, none: 30 });
    expect(percent(c)).toBe(85);
    const s = segments(c);
    expect(s.map((x) => x.n)).toEqual([100, 40, 20, 10]);
    expect(s[0].pct).toBe(50);
    expect(percent(counts({}))).toBe(100);
  });
  it('склонения и время', () => {
    expect(lines(1)).toBe('1 строка');
    expect(lines(3)).toBe('3 строки');
    expect(lines(11)).toBe('11 строк');
    expect(lines(21540)).toMatch(/^21\s540 строк$/);
    expect(minutesText(1)).toBe('около минуты');
    expect(minutesText(6)).toBe('≈ 6 минут');
    expect(minutesText(90)).toBe('≈ 1,5 ч');
  });
  it('кнопку игрока показываем только при заметной доле английского', () => {
    expect(offerTranslate(null)).toBe(false);
    expect(offerTranslate({ total: 1000, english: 40, percentEnglish: 4, applied: false, minutes: 1 })).toBe(false);
    expect(offerTranslate({ total: 60000, english: 21540, percentEnglish: 36, applied: false, minutes: 9 })).toBe(true);
    expect(offerTranslate({ total: 300, english: 30, percentEnglish: 10, applied: false, minutes: 1 })).toBe(false);
  });
});

describe('лимит и ход перевода', () => {
  const q: Quota = { enabled: true, signedIn: true, plus: false, daily: 30000, used: 25000, remaining: 5000, resetsAt: '', price: { free: true, text: 'Бесплатно' }, plusDaily: 120000 };
  it('что сегодня, что завтра', () => {
    expect(quotaPlan(3000, q)).toMatchObject({ today: 3000, later: 0 });
    const p = quotaPlan(12000, q);
    expect(p).toMatchObject({ today: 5000, later: 7000 });
    expect(p.text).toContain('завтра');
    expect(quotaPlan(10, null)).toMatchObject({ today: 10, later: 0 });
    // лимит неизвестен (сайт без маршрута) — не «лимит 0 в сутки»
    expect(quotaPlan(6756, { ...q, daily: 0, remaining: 0 })).toEqual({ today: 6756, later: 0, text: '' });
  });
  it('текст хода', () => {
    const base: RunStatus = { running: true, phase: 'ai', done: 120, total: 1000, cache: 0, ai: 0, failed: 0, stopped: null, error: null, remaining: null, finishedAt: null };
    expect(runText(base)).toBe('VORDA AI переводит: 120 из 1\u00a0000');
    expect(runText({ ...base, running: false, phase: 'done', cache: 300, ai: 690, failed: 10 })).toContain('10 не прошли проверку');
    expect(runText({ ...base, stopped: 'Лимит' })).toBe('Лимит');
    // общий 404 сайта — понятным текстом, а не «Раздел не найден»
    expect(runText({ ...base, running: false, stopped: 'Раздел не найден.' })).toContain('ещё не включён на сайте');
    expect(stopText('Войди в аккаунт VORDA.')).toBe('Войди в аккаунт VORDA.');
    expect(stoppedByUser('Остановлено. Уже переведённое сохранено.')).toBe(true);
    expect(stoppedByUser('Раздел не найден.')).toBe(false);
    expect(runText({ ...base, running: false, phase: 'done', total: 0 })).toContain('нечего');
  });
});

describe('группы источников', () => {
  const src = (id: string, kind: SourceRow['kind'], total: number, none: number): SourceRow => ({ id, title: id, kind, version: null, note: null, counts: counts({ total, none }) });
  it('моды, квесты, книги — по порядку, с суммами; пустые группы не показываем', () => {
    const g = groupSources([src('book:a', 'book', 3, 1), src('mod:a', 'lang', 10, 4), src('kubejs', 'lang', 2, 2), src('mod:b', 'lang', 5, 0)]);
    expect(g.map((x) => x.kind)).toEqual(['lang', 'book']);
    expect(g[0].sources.map((s) => s.id)).toEqual(['mod:a', 'kubejs', 'mod:b']);
    expect([g[0].total, g[0].none]).toEqual([17, 6]);
    expect([g[1].total, g[1].none]).toEqual([3, 1]);
  });
});
