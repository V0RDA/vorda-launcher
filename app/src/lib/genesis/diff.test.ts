import { describe, expect, it } from 'vitest';
import { diffProjects } from './diff';
import type { Project } from './types';

const base = {
  format: 'vorda.genesis/2.0', id: 'cave', name: 'Шёпот пещеры', revision: 4, minecraft: '1.21.1', loader: 'fabric',
  creatures: [{ id: 'whisperer', name: { ru: 'Шептун' }, role: 'hostile', health: 40, damage: 7, speed: 0.32, model: { template: 'stalker', colors: { primary: '#d8d2c8', eyes: '#f4f2ee' }, features: ['long_arms'] } }],
  npcs: [{ id: 'miner', name: { ru: 'Шахтёр' }, dialog: { start: 'n1', nodes: { n1: { text: 'Тише…' } } } }],
} as unknown as Project;

describe('diffProjects — что поменялось после правки', () => {
  it('правка персонажа: глаза, особенности, здоровье — словами', () => {
    const next = structuredClone(base) as unknown as { creatures: { health: number; model: { colors: { eyes: string }; features: string[] } }[] };
    next.creatures[0].health = 60;
    next.creatures[0].model.colors.eyes = '#ff2a3a';
    next.creatures[0].model.features.push('glow_eyes');
    const [c] = diffProjects(base, next as unknown as Project);
    expect(c.key).toBe('c:whisperer');
    expect(c.kind).toBe('changed');
    expect(c.lines).toContain('+ светящиеся глаза');
    expect(c.lines).toContain('здоровье: 40 → 60');
    expect(c.lines).toContain('цвет глаз: #f4f2ee → #ff2a3a');
  });
  it('добавлено и убрано; диалог; без изменений — пусто', () => {
    const next = structuredClone(base) as unknown as Record<string, unknown[]>;
    (next.npcs[0] as { dialog: { nodes: Record<string, unknown> } }).dialog.nodes.n2 = { text: 'Свет!' };
    next.creatures = [{ id: 'crawler', name: { ru: 'Ползун' } }];
    const d = diffProjects(base, next as unknown as Project);
    expect(d.find((x) => x.id === 'crawler')?.kind).toBe('added');
    expect(d.find((x) => x.id === 'whisperer')?.kind).toBe('removed');
    expect(d.find((x) => x.id === 'miner')?.lines).toContain('реплик в диалоге 1 → 2');
    expect(diffProjects(base, structuredClone(base))).toEqual([]);
  });
});
