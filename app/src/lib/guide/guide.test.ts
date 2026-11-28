import { describe, expect, it } from 'vitest';
import demo from './demo-guide.json';
import { itemName, nextSteps, stageState, type Guide } from './guide';

const g = demo as Guide;
const none = { advancements: [], quests: [], items: [] };

describe('путеводитель: «что дальше» (то же правило, что site/lib/pack-guide.mjs)', () => {
  it('новичок: ты здесь — верстак, дальше — две доступные цели', () => {
    const n = nextSteps(g, none);
    expect(n.here?.id).toBe('c:vanilla:wood');
    expect(n.stage?.id).toBe('early');
    expect(n.progress.done).toBe(0);
    expect(n.line.startsWith('Дальше: Сделай верстак')).toBe(true);
  });

  it('пройдена поздняя цель — пройдены и все её зависимости (правило 1)', () => {
    const n = nextSteps(g, { ...none, advancements: ['minecraft:story/smelt_iron'] });
    expect(n.doneIds.has('c:vanilla:wood')).toBe(true);
    expect(n.doneIds.has('c:vanilla:stone')).toBe(true);
    // лексикон Ботании зависит только от верстака — он ещё доступен и идёт первым по порядку этапа
    expect(n.here?.id).toBe('c:botania:lexicon');
  });

  it('предмет засчитывает цель, ранняя игра пройдена — этап свёрнут, ты на материалах', () => {
    const n = nextSteps(g, { advancements: ['minecraft:story/smelt_iron'], quests: [], items: ['botania:lexicon'] });
    expect(n.stage?.id).toBe('materials');
    expect(stageState(g.stages[0], n)).toBe('done');
    expect(stageState(g.stages[1], n)).toBe('here');
    expect(stageState(g.stages[4], n)).toBe('ahead');
    expect(n.next).toHaveLength(2);
  });

  it('всё пройдено — here пусто, строка для игры', () => {
    const last = g.stages.flatMap((s) => s.goals).flatMap((x) => x.done);
    const n = nextSteps(g, {
      advancements: last.flatMap((c) => ('advancement' in c ? [c.advancement] : [])),
      quests: [],
      items: last.flatMap((c) => ('item' in c ? [c.item] : [])),
    });
    expect(n.here).toBeNull();
    expect(n.line).toBe('Всё пройдено — сборка твоя.');
    expect(n.progress.done).toBe(n.progress.total);
  });

  it('строка «дальше» не длиннее 140 знаков, имя предмета — из ключа', () => {
    for (const s of g.stages) for (const x of s.goals) expect(nextSteps({ ...g, stages: [{ ...s, goals: [{ ...x, requires: [] }] }] }, none).line.length).toBeLessThanOrEqual(140);
    expect(itemName('minecraft:iron_ingot')).toBe('iron ingot');
  });
});
