import { describe, expect, it } from 'vitest';
import { daysToReset, questGo, questState, rewardLeft, sortQuests , questRules, questNumbers } from './quests';

const q = (id: string, progress: number, goal: number, claimed = false, reward = 10) => ({ id, title: id, progress, goal, reward, claimed });

describe('задания недели', () => {
  it('состояние и порядок: забрать → почти готово → получено', () => {
    expect(questState(q('a', 3, 3))).toBe('ready');
    expect(questState(q('a', 3, 3, true))).toBe('done');
    expect(sortQuests([q('done', 1, 1, true), q('half', 1, 2), q('ready', 2, 2), q('little', 1, 5)]).map((x) => x.id)).toEqual(['ready', 'half', 'little', 'done']);
  });
  it('куда вести по смыслу задания', () => {
    expect(questGo('Позови друга в мир').to).toBe('friends');
    expect(questGo('Примерь 5 вещей в Мастерской').to).toBe('workshop');
    expect(questGo('Установи новую сборку').to).toBe('packs');
    expect(questGo('Сыграй 3 часа в любой сборке').to).toBe('play');
  });
  it('сколько осталось получить и когда обновятся', () => {
    expect(rewardLeft([q('a', 0, 1, false, 7), q('b', 1, 1, true, 15), q('c', 1, 1, false, 3)])).toBe(10);
    // недельный лимит вордов (solo.left) ограничивает сумму
    const capped = [q('a', 0, 1, false, 7), q('c', 1, 1, false, 3)].map((x) => ({ ...x, solo: { cap: 15, paid: 13, left: 2 } }));
    expect(rewardLeft(capped)).toBe(2);
    expect(daysToReset(new Date('2026-11-16T10:00:00'))).toBe(7); // понедельник
    expect(daysToReset(new Date('2026-11-22T10:00:00'))).toBe(1); // воскресенье
  });
});

describe('правила и числа заданий каталога', () => {
  it('значки правил', () => {
    const base = { id: 'x', title: 'Хардкор: дракон', progress: 0, goal: 1, reward: 100, claimed: false };
    expect(questRules({ ...base, rules: { hardcore: true, maxMinutes: 240, deaths: 0 } }).map((r) => r.label)).toEqual(['Хардкор', '4 ч', 'Без смертей']);
    expect(questRules({ ...base, coop: true, rules: { players: 3 } }).map((r) => r.label)).toEqual(['Вместе · 3']);
    expect(questRules(base)).toEqual([]);
  });
  it('расстояние в км', () => {
    expect(questNumbers({ id: 'k', title: 'Пролети 30 км', progress: 1250000, goal: 3000000, reward: 40, claimed: false, unit: 'км', show: 100000 })).toEqual({ cur: '12,5', goal: '30 км' });
  });
});
