import { describe, expect, it } from 'vitest';
import { cardState, contractNote, countdown, duoPct, fmtDelta, fmtTime, forecast, levelProgress, skinOf, splitRows, worstSegment } from './logic';
import type { DuoContract } from '../bridge';

const DAY = 864e5;
const NOW = Date.parse('2026-12-04T12:00:00Z');

describe('время испытаний', () => {
  it('минуты, секунды и десятые; часы', () => {
    expect(fmtTime(1_471_700)).toBe('24:31,7');
    expect(fmtTime(761_800)).toBe('12:41,8');
    expect(fmtTime(3_723_400)).toBe('1:02:03,4');
    expect(fmtTime(null)).toBe('—');
    expect(fmtDelta(900)).toBe('+0,9 с');
    expect(fmtDelta(-72_000)).toBe('−1:12,0');
  });
  it('отсчёт не уходит в минус', () => {
    expect(countdown(NOW + DAY + 3_600_000 + 61_000, NOW)).toMatchObject({ d: 1, h: 1, m: 1, s: 1 });
    expect(countdown(NOW - 5, NOW).left).toBe(0);
  });
});

describe('Тропа сезона', () => {
  const base = { level: 14, plusPaid: false, state: 'live' as const, claimed: ['free:1', 'plus:2'] };
  it('забрано / можно / ждёт VORDA+ / закрыто', () => {
    expect(cardState(base, { level: 1 }, 'free')).toBe('claimed');
    expect(cardState(base, { level: 3 }, 'free')).toBe('ready');
    expect(cardState(base, { level: 3 }, 'plus')).toBe('waiting');
    expect(cardState({ ...base, plusPaid: true }, { level: 3 }, 'plus')).toBe('ready');
    expect(cardState(base, { level: 2 }, 'plus')).toBe('claimed');
    expect(cardState(base, { level: 15 }, 'free')).toBe('locked');
    expect(cardState({ ...base, state: 'over' }, { level: 3 }, 'free')).toBe('locked');
  });
  it('прогноз по темпу недели', () => {
    const p = { xp: 14_640, level: 14, levels: 30, xpPerLevel: 1000, season: { id: 'w', title: 'Зима', start: '', end: new Date(NOW + 38 * DAY).toISOString(), claimUntil: '' }, weekXp: 4_700 };
    const f = forecast(p, NOW);
    expect(Math.round(f.perDay)).toBe(671);
    expect(f.onTrack).toBe(true);
    expect(Math.round((f.reach! - NOW) / DAY)).toBe(23);
    expect(f.levelAtEnd).toBe(30);
    const slow = forecast({ ...p, weekXp: 700 }, NOW);
    expect(slow.onTrack).toBe(false);
    expect(slow.levelAtEnd).toBe(18);
    expect(forecast({ ...p, weekXp: 0 }, NOW).reach).toBeNull();
    expect(levelProgress(p)).toMatchObject({ inLevel: 640, toNext: 360 });
    expect(levelProgress({ ...p, level: 30, xp: 31_000 }).pct).toBe(100);
  });
});

describe('Вдвоём', () => {
  const c = (o: Partial<DuoContract>): DuoContract => ({ id: 'home', icon: 'home', title: '', text: '', goal: 150, unit: 'блоков', xp: 150, me: 0, partner: 0, ...o });
  it('одна полоска на двоих', () => {
    expect(duoPct([c({ me: 150, partner: 0 }), c({ done: true })])).toBe(75);
    expect(duoPct([c({ id: 'hour', goal: 60, shared: true, me: 30, partner: 30 })])).toBe(50);
    expect(duoPct([])).toBe(0);
  });
  it('подсказка, что мешает', () => {
    expect(contractNote(c({ me: 150, partner: 40 }), 'Лиса')).toBe('Ждём Лиса');
    expect(contractNote(c({ me: 10, partner: 150 }), 'Лиса')).toBe('Лиса сделал(а) свою часть');
    expect(contractNote(c({ id: 'boss', goal: 1, me: 1, partner: 1 }), 'Лиса')).toBe('Нужно победить в одно время');
    expect(contractNote(c({ done: true }), 'Лиса')).toBe('Готово');
  });
});

describe('отрезки против лидера', () => {
  const segs = [{ id: 'nether', title: 'Незер' }, { id: 'fortress', title: 'Крепость' }, { id: 'end', title: 'Край' }];
  it('разница и где больше всего теряю', () => {
    const rows = splitRows(segs, [{ id: 'nether', ms: 200 }, { id: 'end', ms: 900 }], [{ id: 'nether', ms: 150 }, { id: 'fortress', ms: 300 }, { id: 'end', ms: 500 }]);
    expect(rows.map((r) => r.delta)).toEqual([50, null, 400]);
    expect(worstSegment(rows)).toMatchObject({ title: 'Край', lost: 350 });
    expect(worstSegment(splitRows(segs, [{ id: 'nether', ms: 100 }], [{ id: 'nether', ms: 150 }]))).toBeNull();
  });
  it('голова скина только по настоящему нику', () => {
    expect(skinOf('Lisa_fox')).toBe('https://mc-heads.net/skin/Lisa_fox');
    expect(skinOf('../x')).toBeNull();
    expect(skinOf(null)).toBeNull();
  });
});
