import { describe, expect, it } from 'vitest';
import catalog from '../workshop/catalog.json';
import { SCENE_LIST, SCENE_BY_ID, HOME_SCENES, sceneForWorkshop } from './scenes';
import { parseChoice, checkFile, sizeHint, downscale, clampCrop, kindOf, LIMITS } from './homeBg.svelte';
import { hash, rng, fbm1, mix, shade } from './util';
import { SCENES3D } from './vox3d/scenes';
import { BAKED, weatherOf } from './baked';

// готовые кадры в public/ — список имён через Vite, без модулей Node
const bakedFiles = new Set(Object.keys(import.meta.glob('../../../public/backgrounds/baked/*.webp', { query: '?url', import: 'default' })).map((p) => p.split('/').pop()));

describe('сцены', () => {
  it('id уникальны и в латинице', () => {
    const ids = SCENE_LIST.map((s) => s.id);
    expect(new Set(ids).size).toBe(ids.length);
    for (const id of ids) expect(id).toMatch(/^[a-z0-9-]+$/);
  });
  it('на главной 8–12 готовых фонов', () => {
    expect(HOME_SCENES.length).toBeGreaterThanOrEqual(8);
    expect(HOME_SCENES.length).toBeLessThanOrEqual(12);
  });
  it('у каждой вещи «Фон» в Мастерской есть своя сцена (не запасная студия)', () => {
    const rows = (catalog as { rows: unknown[][] }).rows.filter((r) => r[0] === 'scene');
    expect(rows.length).toBeGreaterThanOrEqual(20);
    for (const r of rows) {
      const m = String(r[5]);
      const s = sceneForWorkshop(m);
      if (m !== 'studio') expect(s.id, `фон ${r[1]} (m=${m})`).not.toBe('studio');
    }
  });
  it('сцены ссылаются на существующие слои и разумные доли кадра', () => {
    for (const s of SCENE_LIST) {
      expect(s.layers.length).toBeGreaterThan(0);
      expect(s.sky.length).toBeGreaterThanOrEqual(2);
      if (s.sun) {
        expect(s.sun.x).toBeGreaterThanOrEqual(0);
        expect(s.sun.x).toBeLessThanOrEqual(1);
      }
      for (const l of s.layers) expect(l.depth).toBeGreaterThan(0);
    }
    expect(SCENE_BY_ID.studio).toBeTruthy();
  });
});

describe('кинематографичные 3D-сцены', () => {
  it('у каждого готового фона главной есть 3D-версия', () => {
    const ids = new Set(SCENES3D.map((s) => s.id));
    for (const s of HOME_SCENES) expect(ids.has(s.id), s.id).toBe(true);
  });
  it('3D-сцены ссылаются на существующие 2D-сцены (запасной вид)', () => {
    for (const s of SCENES3D) expect(SCENE_BY_ID[s.id], s.id).toBeTruthy();
  });
});

describe('запечённые кадры', () => {
  it('у каждого фона главной есть готовый кадр и миниатюра в public/backgrounds/baked', () => {
    for (const s of HOME_SCENES) {
      expect(BAKED.has(s.id), s.id).toBe(true);
      for (const f of [s.id + '.webp', s.id + '-1920.webp', s.id + '-3840.webp', s.id + '-thumb.webp']) expect(bakedFiles.has(f), f).toBe(true);
    }
  });
  it('погода частиц известна или «нет»', () => {
    expect(weatherOf('neon').kind).toBe('rain');
    expect(weatherOf('night').kind).toBe('none');
  });
});

describe('выбор фона', () => {
  it('битое или чужое значение — «Сборки»', () => {
    expect(parseChoice(null)).toEqual({ kind: 'packs', dim: 1 });
    expect(parseChoice('{oops')).toEqual({ kind: 'packs', dim: 1 });
    expect(parseChoice(JSON.stringify({ kind: 'scene', id: '../../x' }))).toEqual({ kind: 'packs', dim: 1 });
    expect(parseChoice(JSON.stringify({ kind: 'evil', dim: 9 }))).toEqual({ kind: 'packs', dim: 1 });
  });
  it('сцена и свой фон сохраняются', () => {
    expect(parseChoice(JSON.stringify({ kind: 'scene', id: 'aurora', dim: 2 }))).toEqual({ kind: 'scene', id: 'aurora', dim: 2 });
    expect(parseChoice(JSON.stringify({ kind: 'custom', dim: 0 }))).toEqual({ kind: 'custom', dim: 0 });
    // живой 3D — только если явно включён
    expect(parseChoice(JSON.stringify({ kind: 'scene', id: 'neon', dim: 1, live: true }))).toEqual({ kind: 'scene', id: 'neon', dim: 1, live: true });
    expect(parseChoice(JSON.stringify({ kind: 'scene', id: 'neon', dim: 1, live: 'yes' }))).toEqual({ kind: 'scene', id: 'neon', dim: 1 });
  });
});

describe('свой файл', () => {
  it('типы', () => {
    expect(kindOf('image/png', 'a.png')).toBe('image');
    expect(kindOf('', 'Фон.JPG')).toBe('image');
    expect(kindOf('image/gif', 'x')).toBe('gif');
    expect(kindOf('video/webm', 'x.webm')).toBe('video');
    expect(kindOf('application/x-msdownload', 'x.exe')).toBeNull();
    expect(kindOf('image/svg+xml', 'x.svg')).toBeNull();
  });
  it('лимиты размера', () => {
    expect(checkFile('image/png', 'a.png', 1000)).toEqual({ ok: true, kind: 'image' });
    expect(checkFile('image/png', 'a.png', LIMITS.image + 1).ok).toBe(false);
    expect(checkFile('video/mp4', 'a.mp4', LIMITS.video).ok).toBe(true);
    expect(checkFile('video/mp4', 'a.mp4', 0).ok).toBe(false);
  });
  it('подсказка о маленькой картинке и уменьшение огромной до 4K', () => {
    expect(sizeHint(800, 600)).toMatch(/Маловато/);
    expect(sizeHint(1920, 1080)).toBeNull();
    expect(downscale(1920, 1080)).toBe(1);
    const k = downscale(7680, 4320);
    expect(7680 * k).toBeCloseTo(3840);
    // узкая высокая картинка: покрыть 4K по высоте
    expect(4000 * 8000 * downscale(4000, 8000) ** 2).toBeLessThan(4000 * 8000);
    expect(8000 * downscale(4000, 8000)).toBeGreaterThanOrEqual(2160);
  });
  it('кадр в пределах', () => {
    expect(clampCrop({ x: -1, y: 2, z: 9 })).toEqual({ x: 0, y: 1, z: 3 });
    expect(clampCrop({ x: NaN })).toEqual({ x: 0.5, y: 0.5, z: 1 });
  });
});

describe('шум и цвета', () => {
  it('детерминированы', () => {
    expect(hash(3, 4, 5)).toBe(hash(3, 4, 5));
    const a = rng(42);
    const b = rng(42);
    expect([a(), a(), a()]).toEqual([b(), b(), b()]);
    const v = fbm1(12.3, 7);
    expect(v).toBeGreaterThanOrEqual(0);
    expect(v).toBeLessThan(1);
  });
  it('смешение и тени', () => {
    expect(mix('#000000', '#ffffff', 0.5)).toBe('#808080');
    expect(shade('#808080', 0.5)).toBe('#404040');
    expect(shade('#000000', 2)).toBe('#ffffff');
  });
});
