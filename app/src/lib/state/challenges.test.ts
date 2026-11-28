import { describe, expect, it } from 'vitest';
import { diffResult, fromRun, mmss } from './challenges.svelte';
import type { ChallengeItem } from '../bridge';

const base: ChallengeItem = { id: 'one-block', kind: 'oneblock', title: 'Один блок', text: '', rank: 'epic', limitMinutes: 10, players: 1, reward: 15, rewardThisWeek: 15, best: null, record: null };

describe('испытания: результат по снимкам до и после игры', () => {
  it('первое прохождение: время, награда', () => {
    const r = diffResult(base, { ...base, best: { timeMs: 245_000 }, rewardThisWeek: 0 }, 3)!;
    expect(r).toMatchObject({ kind: 'improved', timeMs: 245_000, bestBefore: null, place: 3, reward: 15, rewardedBefore: false });
  });
  it('новый личный рекорд без вордов (награда за неделю уже была)', () => {
    const before = { ...base, rewardThisWeek: 0, best: { timeMs: 300_000 } };
    const r = diffResult(before, { ...before, best: { timeMs: 250_000 } }, 2)!;
    expect(r).toMatchObject({ kind: 'improved', reward: 0, rewardedBefore: true, bestBefore: 300_000 });
  });
  it('ничего не поменялось — null (не уложился или медленнее)', () => {
    const before = { ...base, best: { timeMs: 200_000 } };
    expect(diffResult(before, before, 1)).toBeNull();
  });
  it('итог ядра: пройдено медленнее лучшего — время попытки, статус repeat', () => {
    const before = { ...base, rewardThisWeek: 0, best: { timeMs: 200_000 } };
    const r = fromRun(before, { completed: true, timeMs: 260_000, status: 'repeat', reward: 0, place: 4 });
    expect(r).toMatchObject({ kind: 'same', timeMs: 260_000, bestBefore: 200_000, place: 4, reward: 0, rewardedBefore: true, status: 'repeat' });
  });
  it('итог ядра: новый рекорд и ворды; не пройдено — без времени', () => {
    expect(fromRun(base, { completed: true, timeMs: 150_000, status: 'paid', reward: 15, place: 1 })).toMatchObject({ kind: 'improved', reward: 15, place: 1 });
    expect(fromRun(base, { completed: false, status: 'none' })).toMatchObject({ kind: 'same', timeMs: null, reward: 0 });
  });
  it('время: м:сс и ч:мм:сс', () => {
    expect(mmss(252_000)).toBe('4:12');
    expect(mmss(3_845_000)).toBe('1:04:05');
  });
});
