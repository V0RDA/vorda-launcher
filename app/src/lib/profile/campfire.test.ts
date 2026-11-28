// «Костёр»: состояния огня, поленья, неделя по Москве, лестница наград — по правилам сайта (lib/streak.mjs).
import { describe, expect, it } from 'vitest';
import { FIRE_TEXT, fireOf, ladder, mskDay } from './campfire';

// 20.11.2026, 15:00 по Москве
const NOW = Date.UTC(2026, 10, 20, 12);
const S = (o: Partial<{ days: number; best: number; logs: number; lastDay: string | null; today: boolean }>) => ({ days: 0, best: 0, logs: 0, lastDay: null, today: false, ...o });

describe('костёр', () => {
  it('сутки — по Москве', () => {
    expect(mskDay(Date.UTC(2026, 10, 19, 21, 30))).toBe('2026-11-20'); // 00:30 МСК — уже новый день
    expect(mskDay(NOW)).toBe('2026-11-20');
  });
  it('горит, ждёт, тлеет, погас, новый', () => {
    expect(fireOf(S({ days: 5, best: 9, lastDay: '2026-11-20', today: true }), NOW).state).toBe('lit');
    expect(fireOf(S({ days: 5, best: 9, lastDay: '2026-11-19' }), NOW).state).toBe('waiting');
    const sm = fireOf(S({ days: 5, best: 9, logs: 2, lastDay: '2026-11-17' }), NOW);
    expect(sm.state).toBe('smolder');
    expect(sm.missed).toBe(2);
    expect(sm.burn).toBe(2);
    expect(fireOf(S({ days: 0, best: 9, lastDay: '2026-11-10' }), NOW).state).toBe('out');
    expect(fireOf(S({}), NOW).state).toBe('new');
  });
  it('до полуночи по Москве — в часах, текст подсказки с ними', () => {
    const f = fireOf(S({ days: 3, best: 3, lastDay: '2026-11-19' }), NOW);
    expect(f.hoursLeft).toBe(9);
    expect(FIRE_TEXT.waiting.text(f, S({ days: 3 }))).toMatch(/9 ч/);
  });
  it('неделя: засчитанные дни, сегодня, пропуски под поленья', () => {
    const lit = fireOf(S({ days: 3, best: 3, lastDay: '2026-11-20', today: true }), NOW).week.map((d) => d.mark);
    expect(lit).toEqual(['none', 'none', 'none', 'none', 'lit', 'lit', 'lit']);
    const sm = fireOf(S({ days: 2, best: 2, logs: 1, lastDay: '2026-11-18' }), NOW).week.map((d) => d.mark);
    expect(sm.slice(-3)).toEqual(['lit', 'burn', 'today']);
    expect(fireOf(S({}), NOW).week.at(-1)?.label).toBe('Пт');
  });
  it('лестница наград по рекорду', () => {
    const rw = [15, 50, 100].map((d) => ({ days: d, kind: 'cape', id: 'r' + d, title: 'Награда ' + d, text: '' }));
    expect(ladder(20, rw)).toMatchObject({ got: 1, left: 30, next: { days: 50 } });
    expect(ladder(20, rw).progress).toBeCloseTo(5 / 35);
    expect(ladder(150, rw).next).toBeNull();
  });
});
