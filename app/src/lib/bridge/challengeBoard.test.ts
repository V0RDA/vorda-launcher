import { describe, expect, it } from 'vitest';
import { challengeBoard } from './challengeBoard';

// Ответ сайта как на проде 28.11 (site/lib/challenges.mjs list): третье испытание уже пройдено на этой неделе.
const site = {
  ok: true,
  enabled: true,
  server: 'mc.playvorda.ru:25564',
  week: '2026-11-23',
  items: [
    { id: 'one-block', kind: 'one_block', title: 'Один блок', text: 'x', rank: 'time', limitMinutes: 10, players: 1, reward: 15, minMs: 90000, rewardThisWeek: null, best: null, record: null },
    { id: 'puzzle-door', kind: 'puzzle', title: 'Головоломка', text: 'y', rank: 'time', limitMinutes: 20, players: 1, reward: 7, minMs: 30000, rewardThisWeek: { status: 'paid', vords: 7 }, best: 36000, record: { place: 1, nickname: 'Player2', timeMs: 36000 } },
    { id: 'score-x', kind: 'arena', title: 'Очки', text: 'z', rank: 'score', limitMinutes: 5, players: 2, reward: 40, rewardThisWeek: { status: 'review', vords: 40 }, best: 1200, record: { nickname: 'a', score: 1500 } },
  ],
  caps: { cap: 60, paid: 7, left: 53 },
};

describe('challengeBoard', () => {
  it('переводит запись о выплате в «сколько ещё дадут»: никакого [object Object]', () => {
    const b = challengeBoard(site);
    expect(b.items.map((c) => c.rewardThisWeek)).toEqual([15, 0, 0]);
    for (const c of b.items) expect(`+${c.rewardThisWeek || c.reward}`).toMatch(/^\+\d+$/);
  });

  it('лучший результат и рекорд — в формате интерфейса', () => {
    const [a, p, s] = challengeBoard(site).items;
    expect(a.best).toBeNull();
    expect(p.best).toEqual({ timeMs: 36000 });
    expect(p.record).toEqual({ timeMs: 36000, nickname: 'Player2' });
    expect(s.best).toEqual({ score: 1200 });
    expect(s.players).toBe(2);
  });

  it('лимит недели и пустые/битые ответы', () => {
    expect(challengeBoard(site).caps).toEqual({ weekly: 60, left: 53 });
    expect(challengeBoard({})).toEqual({ enabled: false, server: null, week: '', items: [], caps: null });
    expect(challengeBoard({ items: [null, 1, { title: 'без id' }] }).items).toEqual([]);
  });

  it('формат мока (уже число) не ломается', () => {
    const b = challengeBoard({ enabled: true, items: [{ id: 'm', title: 'M', reward: 7, rewardThisWeek: 0, best: { timeMs: 5 }, record: null }], caps: { weekly: 30, left: 30 } });
    expect(b.items[0].rewardThisWeek).toBe(0);
    expect(b.items[0].best).toEqual({ timeMs: 5 });
    expect(b.caps).toEqual({ weekly: 30, left: 30 });
  });
});
