// N10: руки не проходят сквозь голову и корпус — ни на главной, ни в Мастерской, ни в клипах мода.
import { describe, expect, it } from 'vitest';
import homeCss from './character/Character.svelte?raw';
import workshopCss from './workshop/dances.css?raw';
import { depth, modelRot, mul, T, vanillaHits, worst } from './collide';
import { HOME_RIG, WORKSHOP_RIG, scanClips, scanCss } from './collideScan';
import moves from '../../public/nexus/moves.json';
import workshopMoves from '../../public/nexus/workshop-moves.json';
import flexMoves from '../../public/nexus/flex-moves.json';
import type { Clip } from './workshop/clip';


describe('геометрия', () => {
  it('стоящий персонаж ничего не пересекает', () => expect(worst(vanillaHits({})).depth).toBe(0));
  it('рука, заведённая в голову, ловится', () => {
    const h = worst(vanillaHits({ rightArm: [-165, 0, 25] }));
    expect(h.b).toBe('head');
    expect(h.depth).toBeGreaterThan(1);
  });
  it('глубина двух коробок', () => {
    const a = { m: T(0, 0, 0), min: [0, 0, 0] as [number, number, number], max: [2, 2, 2] as [number, number, number] };
    expect(depth(a, { ...a, m: T(1.5, 0, 0) })).toBeCloseTo(0.5, 5);
    expect(depth(a, { ...a, m: mul(T(3, 0, 0), modelRot(0, 45, 0)) })).toBe(0);
  });
});

describe('главная: эмоции персонажа (Character.svelte)', () => {
  it('ни одна эмоция не заводит руки в голову или корпус', () => {
    const fails = scanCss(homeCss, 'e-', 'a-', HOME_RIG, 'главная');
    expect(fails).toEqual([]);
  });
});

describe('Мастерская: семейства превью (dances.css)', () => {
  it('ни одно семейство не заводит руки в голову или корпус', () => {
    const fails = scanCss(workshopCss, 'd-', 'mq-', WORKSHOP_RIG, 'Мастерская');
    expect(fails).toEqual([]);
  });
});

describe('клипы мода в Мастерской и в игре (public/nexus)', () => {
  const all: Record<string, Clip> = Object.assign({}, moves as unknown as Record<string, Clip>, workshopMoves as unknown as Record<string, Clip>, flexMoves as unknown as Record<string, Clip>);
  // guard: false — касание головы рукой задумано (дэб, «L на лбу»), страж в игре для них выключен (27.11)
  const checked = Object.fromEntries(Object.entries(all).filter(([, c]) => c.guard !== false));
  it(`все ${Object.keys(checked).length} клипов в том виде, как их видит игрок, без пересечений рук с головой и корпусом`, { timeout: 300000 }, () => {
    expect(scanClips(checked)).toEqual([]);
  });
  it('без стража — только движения, где рука задуманно касается головы', () => {
    const off = Object.entries(all).filter(([, c]) => c.guard === false).map(([id]) => id);
    // список ведёт nexus-anim (поле guard в выгрузке); здесь — только что таких единицы, а не половина каталога
    expect(off).toContain('dab');
    expect(off.length).toBeLessThanOrEqual(10);
  });
});
