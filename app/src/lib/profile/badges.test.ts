// @ts-nocheck — тест проверяет наличие файлов закрытых частей через node:fs; типов node в app нет (svelte-check), vitest их не требует.
// Значки профиля (badges.ts) и геометрия обрезки баннера (banner.ts).
import { existsSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
// Сверка с закрытой частью платформы (сайт/мод) — в открытом репозитории её нет, проверка пропускается.
const SITE_ART = new URL('../../../../site/public/shared/badge-art.mjs', import.meta.url);
import { ART, BADGES, HOURS_FRAME, badgeList, badgePixels, badgeView, showcaseOf } from './badges';
import { BANNER, clampRect, cropBanner, minScaleRect, zoomRect } from './banner';

describe('значки', () => {
  it('у каждого значка сетка 10×10 и цвета для всех букв', () => {
    for (const b of BADGES) {
      expect(b.art.glyph).toHaveLength(10);
      for (const row of b.art.glyph) {
        expect(row).toHaveLength(10);
        for (const ch of row) if (ch !== '.') expect(b.art.ink[ch as 'a']).toMatch(/^#[0-9a-f]{3,6}$/i);
      }
    }
    expect(new Set(BADGES.map((b) => b.id)).size).toBe(BADGES.length);
  });
  it('медаль 16×16: восьмиугольник со срезанными углами, значок внутри', () => {
    const px = badgePixels(BADGES[0].art);
    expect(px.every(([x, y]) => x >= 0 && y >= 0 && x < 16 && y < 16)).toBe(true);
    expect(px.some(([x, y]) => x === 0 && y === 0)).toBe(false);
    expect(px.some(([x, y]) => x === 0 && y === 8)).toBe(true);
  });
  it('свой профиль — полученные первыми (по редкости), потом остальные с прогрессом; друг — только полученные', () => {
    const p = { badges: [{ id: 'telegram', rarity: 'common' }, { id: 'early', rarity: 'legendary' }, { id: 'nonsense' }], progress: [{ id: 'hours', have: 3, need: 10 }] };
    const mine = badgeList(p, true);
    expect(mine.slice(0, 2).map((r) => r.def.id)).toEqual(['early', 'telegram']);
    expect(mine.find((r) => r.def.id === 'hours')).toMatchObject({ have: 3, need: 10 });
    expect(mine.some((r) => r.def.id === 'winter2026')).toBe(false);
    expect(mine.find((r) => r.def.id === 'discord')?.soon).toBe(true);
    expect(badgeList(p, false).map((r) => r.def.id)).toEqual(['early', 'telegram']);
  });
  it('витрина: выбранные по порядку, без выбора — 3 самых редких', () => {
    const badges = [{ id: 'first', rarity: 'common' }, { id: 'plus', rarity: 'epic' }, { id: 'early', rarity: 'legendary' }, { id: 'telegram', rarity: 'common' }];
    expect(showcaseOf({ badges, showcase: ['telegram', 'plus'] }).map((r) => r.def.id)).toEqual(['telegram', 'plus']);
    expect(showcaseOf({ badges }).map((r) => r.def.id)).toEqual(['early', 'plus', 'telegram']);
  });
  it.skipIf(!existsSync(SITE_ART))('рисунок совпадает с сайтом (site/public/shared/badge-art.mjs)', async () => {
    const site = await import(/* @vite-ignore */ SITE_ART.href);
    expect(site.ART).toEqual(ART);
    expect(site.HOURS_FRAME).toEqual(HOURS_FRAME);
  });
  it('часы: ступень меняет название и рамку', () => {
    const def = BADGES.find((b) => b.id === 'hours')!;
    const gold = badgeView(def, { id: 'hours', tier: 100 });
    expect(gold.title).toBe('100 часов');
    expect(gold.art.frame).not.toEqual(badgeView(def, { id: 'hours', tier: 10 }).art.frame);
  });
});

describe('обрезка баннера 4:1', () => {
  const BW = 640, BH = 160;
  it('картинка всегда закрывает окно: масштаб не меньше минимального, сдвиг в пределах', () => {
    const v = clampRect({ scale: 0, x: 999, y: -999 }, 1920, 1080, BW, BH);
    expect(v.scale).toBeCloseTo(minScaleRect(1920, 1080, BW, BH));
    const r = cropBanner(v, 1920, 1080, BW, BH);
    expect(r.sx).toBeGreaterThanOrEqual(-1e-6);
    expect(r.sx + r.sw).toBeLessThanOrEqual(1920 + 1e-6);
    expect(r.sy).toBeGreaterThanOrEqual(-1e-6);
    expect(r.sw / r.sh).toBeCloseTo(BANNER.ratio);
  });
  it('узкая высокая картинка: масштаб по ширине', () => {
    expect(minScaleRect(400, 1200, BW, BH)).toBeCloseTo(BW / 400);
  });
  it('приближение колесом держит точку под курсором', () => {
    const v0 = clampRect({ scale: 0, x: 0, y: 0 }, 2000, 1000, BW, BH);
    const v1 = zoomRect(v0, 2, 100, 20, 2000, 1000, BW, BH);
    const before = cropBanner(v0, 2000, 1000, BW, BH), after = cropBanner(v1, 2000, 1000, BW, BH);
    const pt = (r: typeof before) => [r.sx + (r.sw * (BW / 2 + 100)) / BW, r.sy + (r.sh * (BH / 2 + 20)) / BH];
    expect(pt(after)[0]).toBeCloseTo(pt(before)[0], 3);
    expect(pt(after)[1]).toBeCloseTo(pt(before)[1], 3);
  });
});
