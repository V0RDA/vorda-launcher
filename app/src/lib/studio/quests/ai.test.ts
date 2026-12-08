import { describe, expect, it } from 'vitest';
import { applyAi, leftText, makeAi, mockTransport, pack1d, skeletonOf, xpFor, type AiChapter } from './ai';
import { capsOf, parseLine, plainOf } from './text';
import type { Chapter, Quest } from './types';

// черновик по рецептам: плита ← слиток ← руда; пресс ← плита; шестерня ← плита; механизм ← пресс + шестерня
const q = (item: string, deps: string[], x: number): Quest => ({
  id: 'new:d:' + item, x, y: 0, size: 1, shape: '', title: '', subtitle: '', description: [], deps: deps.map((d) => 'new:d:' + d), icon: null, optional: false, hideLines: false,
  tasks: [{ id: 't' + item, type: 'item', item: { id: item, count: 1 }, count: item.endsWith('ore') ? 16 : 1, target: '', title: '' }], rewards: [],
});
const draft: Chapter = {
  id: 'new:draft', filename: '', title: 'Create', subtitle: [], group: '', icon: null, order: 9999, defaultShape: '',
  quests: [q('create:ore', [], 0), q('create:ingot', ['create:ore'], 2), q('create:plate', ['create:ingot'], 4), q('create:press', ['create:plate'], 6), q('create:cog', ['create:plate'], 6), q('create:mechanism', ['create:press', 'create:cog'], 8)],
};
const names = { 'create:ore': 'Цинковая руда', 'create:plate': 'Железный лист', 'create:mechanism': 'Механизм' };
const caps = capsOf('snbt', '1.20.1');

describe('ИИ-агент квестов', () => {
  it('скелет: ключи по порядку, ступени по связям, «нужен для» из обратных связей, имена из сборки', () => {
    const sk = skeletonOf(draft, 'create', 'Create', names);
    expect(sk.quests.map((x) => x.depth)).toEqual([0, 1, 2, 3, 3, 4]);
    expect(sk.quests[5].deps).toEqual([3, 4]);
    expect(sk.quests[2].uses).toEqual(['press', 'cog']);
    expect(sk.quests[0].name).toBe('Цинковая руда');
  });

  it('сборка: выброшенный квест не рвёт ветку, вводная галочка перед корнями, стили строк — пресетами, предметы только из скелета', () => {
    const sk = skeletonOf(draft, 'create', 'Create', names);
    const res: AiChapter = {
      key: 'create', title: 'Шестерёнки', subtitle: 'Первая механика',
      intro: { title: 'Мастерская', desc: [{ s: 'lore', t: 'Здесь всё крутится.' }] },
      quests: [
        { k: 0, keep: true, optional: false, milestone: false, title: 'Руда & камень', subtitle: '', desc: [{ s: 'tip', t: 'Ищи у воды.' }] },
        { k: 1, keep: false, optional: false, milestone: false, title: 'лишний', subtitle: '', desc: [] },
        { k: 2, keep: true, optional: false, milestone: false, title: 'Лист', subtitle: '', desc: [{ s: 'danger', t: 'Горячо!' }] },
        { k: 3, keep: true, optional: false, milestone: true, title: 'Пресс', subtitle: 'Сердце цеха', desc: [] },
        { k: 4, keep: true, optional: true, milestone: false, title: 'Шестерня', subtitle: '', desc: [] },
        { k: 5, keep: true, optional: false, milestone: true, title: 'Механизм', subtitle: '', desc: [{ s: 'important', t: 'Главное в главе.' }] },
      ],
    };
    const ch = applyAi(draft, sk, res, { caps, rewards: 1, theme: 'vanilla', tag: 't1' });
    const by = (k: number | string) => ch.quests.find((x) => x.id === `new:ai:t1:create:${k}`)!;
    expect(ch.quests.length).toBe(6); // 5 оставшихся + вводный
    expect(by(2).deps).toEqual([by(0).id]); // слиток выброшен — лист сразу после руды
    expect(by(0).deps).toEqual([by('intro').id]);
    expect(by('intro').tasks[0].type).toBe('checkmark');
    expect(by(0).tasks[0].count).toBe(16); // количество из черновика
    expect(plainOf(by(0).title)).toBe('Руда & камень');
    expect(parseLine(by(0).description[0])[0]).toMatchObject({ color: 'b', italic: true });
    expect(parseLine(by(2).description[0])[0]).toMatchObject({ color: 'c', bold: true, underline: true });
    expect(by(3)).toMatchObject({ shape: 'hexagon', size: 1.5 });
    expect(by(4).optional).toBe(true);
    const items = new Set(draft.quests.map((x) => x.tasks[0].item!.id));
    for (const x of ch.quests) {
      for (const t of x.tasks) if (t.item) expect(items.has(t.item.id)).toBe(true);
      for (const r of x.rewards) if (r.item) expect(items.has(r.item.id)).toBe(true);
      expect(x.x).toBeGreaterThanOrEqual(0);
    }
    // ступени слева направо
    expect(by(5).x).toBeGreaterThan(by(3).x);
    expect(by(3).x).toBeGreaterThan(by(2).x);
    expect(parseLine(ch.title)[0].color).toBe('f');
  });

  it('план порядка: стартовый квест встаёт после указанного, колонна у предшественников без наложений', () => {
    const d2: Chapter = { ...draft, quests: [...draft.quests, q('create:belt', [], 0), q('create:shaft', [], 0)] };
    const sk = skeletonOf(d2, 'create', 'Create', names);
    const res: AiChapter = { key: 'create', title: 'Цех', subtitle: '', intro: null, quests: sk.quests.map((x) => ({ k: x.k, keep: true, optional: false, milestone: false, after: x.item === 'create:shaft' ? 6 : null, title: 'Т' + x.k, subtitle: '', desc: [] })) };
    const ch = applyAi(d2, sk, res, { caps, rewards: 2, theme: '', tag: 't2' });
    const id = (k: number) => `new:ai:t2:create:${k}`;
    const shaft = ch.quests.find((x) => x.id === id(7))!, belt = ch.quests.find((x) => x.id === id(6))!;
    expect(shaft.deps).toEqual([id(6)]);
    expect(shaft.x).toBeGreaterThan(belt.x);
    // «щедрые»: предмет-заготовка у квестов со связями
    expect(ch.quests.find((x) => x.id === id(2))!.rewards.some((r) => r.type === 'item' && r.item?.id === 'create:ingot')).toBe(true);
    const ys = pack1d([0, 0, 0, 5], 1.5);
    expect(ys[1] - ys[0]).toBeGreaterThanOrEqual(1.5);
    expect(ys[2] - ys[1]).toBeGreaterThanOrEqual(1.5);
    expect(Math.abs(ys[3] - 5)).toBeLessThan(1.5);
  });

  it('награды: опыт растёт со ступенью, ключевым больше, побочным меньше, «щедрые» — больше', () => {
    expect(xpFor(0, { level: 1 })).toBeLessThan(xpFor(3, { level: 1 }));
    expect(xpFor(3, { level: 1, milestone: true })).toBeGreaterThan(xpFor(3, { level: 1 }));
    expect(xpFor(3, { level: 1, optional: true })).toBeLessThan(xpFor(3, { level: 1 }));
    expect(xpFor(3, { level: 2 })).toBeGreaterThan(xpFor(3, { level: 1 }));
    expect(xpFor(40, { level: 1, milestone: true }) % 5).toBe(0);
  });

  it('мок сайта: 5 в сутки, потом ошибка с текстом про VORDA+; счётчик «осталось сегодня»', async () => {
    const a = makeAi(mockTransport());
    const st = await a.status();
    expect(st && st !== 'login' && leftText(st)).toEqual({ left: 'осталось сегодня: 5 из 5', plus: 'с VORDA+ — 10 в день' });
    const sk = skeletonOf(draft, 'create', 'Create', names);
    const req = { prompt: '', voice: 'guide', pack: { name: 'x', mc: '1.20.1', loader: 'forge', mods: [] }, chapters: [sk] };
    for (let i = 0; i < 5; i++) await a.generate(req);
    await expect(a.generate(req)).rejects.toMatchObject({ code: 'limit_day', status: 429 });
    expect(leftText({ plus: true, limits: { day: { used: 1, limit: 10, left: 9, resetsAt: '' }, plusDay: 10, device: null } }).plus).toBeNull();
  }, 15000);
});
