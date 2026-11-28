// @ts-nocheck — тест читает файлы сайта с диска (node:fs), как catalog.test.ts
// Общие модули Genesis — точные копии сайта (site/public/shared/genesis-*.mjs). Правка — на сайте,
// затем `node app/tools/sync-genesis.mjs`.
import { existsSync, readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { renderIcon, SHAPE_IDS } from './art.mjs';
import { buildCreature, TEMPLATES, MODEL_LIMITS, cubeCount, poseAt } from './model.mjs';
import { synth, SOUND_IDS, SOUND_PRESETS } from './sound.mjs';

// Сверка с закрытой частью платформы (сайт/мод) — в открытом репозитории её нет, проверка пропускается.
const SITE = existsSync(new URL('../../../../site/', import.meta.url));
const read = (p: string) => readFileSync(new URL(p, import.meta.url), 'utf8');
describe('Genesis: общие модули', () => {
  for (const n of ['art', 'model', 'sound'])
    it.skipIf(!SITE)(`${n}.mjs совпадает с site/public/shared/genesis-${n}.mjs`, () => {
      expect(read(`./${n}.mjs`)).toBe(read(`../../../../site/public/shared/genesis-${n}.mjs`));
    });
  it('каждый силуэт — непустая иконка 16×16 с контуром', () => {
    for (const s of SHAPE_IDS) {
      const px = renderIcon({ shape: s, tier: 3 });
      let solid = 0;
      for (let i = 3; i < px.rgba.length; i += 4) if (px.rgba[i]) solid++;
      expect(solid, s).toBeGreaterThan(20);
      expect(solid, s).toBeLessThan(256);
    }
  });
  it('каждый шаблон существа укладывается в пределы и анимируется', () => {
    for (const t of TEMPLATES) {
      const r = buildCreature({ template: t, features: ['horns', 'tail', 'wings', 'spikes', 'glow_eyes', 'crown'], boss: true });
      expect(cubeCount(r.geometry), t).toBeLessThanOrEqual(MODEL_LIMITS.cubes);
      expect(r.geometry.bones.length, t).toBeLessThanOrEqual(MODEL_LIMITS.bones);
      for (const b of r.geometry.bones) if (b.parent) expect(r.geometry.bones.some((x) => x.name === b.parent), `${t}:${b.name}`).toBe(true);
      for (const a of ['idle', 'walk', 'attack', 'hurt', 'death', 'roar']) expect(r.animations[a], `${t}:${a}`).toBeTruthy();
      const pose = poseAt(r.animations.walk, 0.37);
      for (const v of Object.values(pose)) expect([...v.rot, ...v.pos].every(Number.isFinite)).toBe(true);
    }
  });
  it('звуки синтезируются без NaN и с нормальной громкостью', () => {
    for (const id of SOUND_IDS) {
      const d = synth(SOUND_PRESETS[id], { rate: 8000 });
      let peak = 0;
      for (const v of d) { expect(Number.isFinite(v)).toBe(true); peak = Math.max(peak, Math.abs(v)); }
      expect(peak, id).toBeGreaterThan(0.2);
      expect(peak, id).toBeLessThanOrEqual(1);
    }
  });
});
