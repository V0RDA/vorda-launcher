import { describe, expect, it } from 'vitest';
import type { Quest } from '../bridge';
import { isWorldQuest, runBusy } from './questRun.svelte';

const q = (x: Partial<Quest>): Quest => ({ id: '1', title: 'T', progress: 0, goal: 1, reward: 3, claimed: false, ...x });

describe('«Играть задание» идёт через мир задания (docs/QUESTS-PLAN.md, 24.11)', () => {
  it('мир на ПК — только у задания мира со слотом; совместные и социальные — как раньше', () => {
    expect(isWorldQuest(q({ kind: 'world', slot: 2 }))).toBe(true);
    expect(isWorldQuest(q({ kind: 'world', slot: null }))).toBe(false);
    expect(isWorldQuest(q({ kind: 'world', slot: 3, coop: true }))).toBe(false);
    expect(isWorldQuest(q({ kind: 'social', slot: 6 }))).toBe(false);
    expect(isWorldQuest(q({}))).toBe(false);
  });
  it('ход занят, пока не закончился и не упал', () => {
    const r = { slot: 1, title: 'T', mode: 'light', step: '' };
    expect(runBusy(null)).toBe(false);
    for (const phase of ['preparing', 'server', 'playing']) expect(runBusy({ ...r, phase })).toBe(true);
    for (const phase of ['finished', 'failed']) expect(runBusy({ ...r, phase })).toBe(false);
  });
});
