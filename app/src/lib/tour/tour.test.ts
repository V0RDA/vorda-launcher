import { beforeEach, describe, expect, it, vi } from 'vitest';
import { TOUR_STEPS, placeCard, visibleEnough } from './steps';
import { tour } from './state.svelte';

// тесты идут в node: простое хранилище вместо localStorage окна
const store = new Map<string, string>();
vi.stubGlobal('localStorage', { getItem: (k: string) => store.get(k) ?? null, setItem: (k: string, v: string) => void store.set(k, v), clear: () => store.clear() });

const view = { w: 1100, h: 680 };
const card = { w: 380, h: 180 };

describe('обучение: где встаёт карточка', () => {
  it('под элементом, если помещается; над — если нет; по центру — если нигде или элемента нет', () => {
    expect(placeCard({ x: 100, y: 60, w: 200, h: 40 }, card, view)).toMatchObject({ side: 'below', y: 114 });
    expect(placeCard({ x: 100, y: 560, w: 200, h: 40 }, card, view)).toMatchObject({ side: 'above', y: 366 });
    expect(placeCard({ x: 0, y: 0, w: 1100, h: 680 }, card, view).side).toBe('center');
    expect(placeCard(null, card, view)).toEqual({ x: 360, y: 250, side: 'center' });
  });
  it('карточка не уходит за край окна', () => {
    expect(placeCard({ x: 1050, y: 10, w: 40, h: 40 }, card, view).x).toBe(1100 - 380 - 12);
    expect(placeCard({ x: 0, y: 10, w: 20, h: 40 }, card, view).x).toBe(12);
  });
  it('элемент за краем окна (шапка в узком окне) не обводится', () => {
    expect(visibleEnough({ x: 1287, y: 10, w: 44, h: 44 }, { w: 1280, h: 800 })).toBe(false);
    expect(visibleEnough({ x: 1260, y: 10, w: 44, h: 44 }, { w: 1280, h: 800 })).toBe(false);
    expect(visibleEnough({ x: 1200, y: 10, w: 44, h: 44 }, { w: 1280, h: 800 })).toBe(true);
    expect(visibleEnough({ x: 10, y: 10, w: 0, h: 0 }, { w: 1280, h: 800 })).toBe(false);
  });
});

describe('обучение: шаги и вопрос', () => {
  beforeEach(() => {
    localStorage.clear();
    tour.finish('skipped');
    localStorage.clear();
  });
  it('каждый шаг: уникальный id, понятный текст, есть что обвести', () => {
    expect(new Set(TOUR_STEPS.map((s) => s.id)).size).toBe(TOUR_STEPS.length);
    for (const s of TOUR_STEPS) {
      expect(s.targets.length).toBeGreaterThan(0);
      expect(s.title.length).toBeLessThanOrEqual(40);
      expect(s.text.length).toBeLessThanOrEqual(220);
      expect(s.text).not.toMatch(/undefined|TODO|lorem/i);
    }
    // то, о чём просил владелец: настройки, пати, сборки
    const all = TOUR_STEPS.map((s) => s.title + ' ' + s.text).join(' ');
    for (const w of ['Настройки', 'пати', 'сборк']) expect(all).toContain(w);
  });
  it('спрашивает один раз на аккаунт: после «Сам разберусь» или пройденного обучения — больше не спрашивает', () => {
    tour.offer('u1');
    expect(tour.ask).toBe(true);
    tour.finish('skipped');
    tour.offer('u1');
    expect(tour.ask).toBe(false);
    tour.offer('u2');
    expect(tour.ask).toBe(true);
    tour.start('u2');
    expect(tour.step).toBe(0);
    for (let i = 0; i < TOUR_STEPS.length; i++) tour.next();
    expect(tour.step).toBe(null);
    tour.offer('u2');
    expect(tour.ask).toBe(false);
  });
  it('из настроек обучение запускается снова в любой момент; «назад» не уходит ниже первого шага', () => {
    tour.start('u1');
    tour.back();
    expect(tour.step).toBe(0);
    tour.next();
    tour.back();
    expect(tour.step).toBe(0);
    tour.finish('done');
    expect(tour.active).toBe(false);
  });
});
