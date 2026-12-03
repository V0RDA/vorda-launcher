// 29.11: превью «Вот что будет создано» показывает механики — автоматы с шансами, транспорт 3D, HUD, окна, события.
import { describe, expect, it } from 'vitest';
import lab from '../../../../docs/genesis/examples/meme-lab.json';
import { objects, summary } from './describe';
import { diffProjects } from './diff';
import type { Project } from './types';

const p = lab as unknown as Project;

describe('механики в превью Genesis', () => {
  it('карточки автоматов, транспорта, показателей, окон и событий', () => {
    const play = objects(p).filter((o) => o.group === 'play');
    expect(play.map((o) => o.key)).toEqual(['m2:upgrader', 'm2:lucky_box', 'v:coal_rocket', 'v:hoverboard', 'h:energy', 'u:vending', 'e:party', 'e:cookie_rain']);
    const up = play[0];
    expect(up.sub).toContain('Апгрейдер');
    expect(up.chips).toEqual(['Улучшено! 35 %', 'Без изменений 40 %', 'Сгорел 25 %']);
    expect(play[2].chips).toContain('взлёт на 96 бл.');
    expect(play[2].creature?.model.template).toBe('serpent');
  });
  it('итог проекта считает механики', () => {
    expect(summary(p).join(' ')).toMatch(/2 автомата.*2 транспорта.*1 полоска HUD.*1 окно.*2 события/);
  });
  it('правка механики видна в «Что поменялось»', () => {
    const next = structuredClone(p);
    next.machines![0].entries[0].outcomes[2].weight = 15;
    const ch = diffProjects(p, next);
    expect(ch.some((c) => c.key === 'm2:upgrader' && c.kind === 'changed')).toBe(true);
  });
});
