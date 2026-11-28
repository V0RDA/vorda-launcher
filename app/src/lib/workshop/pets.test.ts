import { describe, expect, it } from 'vitest';
import bundle from '../../../public/nexus/pets/pets.json';
import catalog from './catalog.json';
import { buildRig, faceUvs, parseAnims, poseRig, sampleTrack, type PetsBundle } from './pets';

const B = bundle as unknown as PetsBundle;

describe('питомцы Nexus (Bedrock)', () => {
  it('у каждого питомца каталога есть модель, клипы и текстура', () => {
    const ids = (catalog as { rows: unknown[][] }).rows.filter((r) => r[0] === 'pet').map((r) => r[1] as string);
    expect(ids.length).toBe(45);
    // зимние награды Battle Pass: не бесплатные
    for (const id of ['penguin-snow', 'wolf-ice', 'wisp-frost']) {
      const row = (catalog as { rows: unknown[][] }).rows.find((r) => r[0] === 'pet' && r[1] === id)!;
      expect((row[7] as { src?: string }).src, id).toBe('reward');
    }
    for (const id of ids) {
      const p = B.pets[id];
      expect(p, id).toBeTruthy();
      const sp = B.species[p.species];
      const clips = parseAnims(sp.animation);
      for (const c of ['idle', 'sit', 'happy']) expect(clips[c], `${id}: ${c}`).toBeTruthy();
      expect(clips.walk ?? clips.fly, `${id}: walk/fly`).toBeTruthy();
      expect(buildRig(sp.geo).quads.length, id).toBeGreaterThan(8);
    }
  });

  it('box UV как в Minecraft: перед — справа от бока, верх — над передом', () => {
    const uv = faceUvs({ origin: [0, 0, 0], size: [6, 5, 4], uv: [10, 20] });
    expect(uv.north).toEqual([14, 24, 20, 29]);
    expect(uv.east).toEqual([10, 24, 14, 29]);
    expect(uv.up).toEqual([14, 20, 20, 24]);
    expect(uv.south).toEqual([24, 24, 30, 29]);
  });

  it('позы конечны, петля без шва, моргание выдвигает веки вперёд', () => {
    const sp = B.species.cat;
    const rig = buildRig(sp.geo), clips = parseAnims(sp.animation);
    for (const name of Object.keys(clips)) {
      for (let t = 0; t < clips[name].length; t += 0.05) {
        const m = poseRig(rig, [{ clip: clips[name], t, w: 1 }]);
        expect(m.every(Number.isFinite), `${name} @ ${t}`).toBe(true);
      }
    }
    const tr = clips.idle.bones.head.rotation!;
    const a = sampleTrack(tr, 0, clips.idle.length, [0, 0, 0]), b = sampleTrack(tr, clips.idle.length - 1e-4, clips.idle.length, [0, 0, 0]);
    for (let i = 0; i < 3; i++) expect(Math.abs(a[i] - b[i])).toBeLessThan(0.05);
    const lids = rig.index.lids;
    const z = (t: number) => poseRig(rig, [{ clip: clips.blink, t, w: 1 }])[lids * 16 + 14];
    let shut = false;
    for (let t = 0; t < clips.blink.length; t += 0.02) if (z(t) < z(0) - 0.3) shut = true;
    expect(shut).toBe(true);
  });

  it('смена питомца: буфер поз от маленького вида не ломает большой', () => {
    const small = buildRig(B.species.slime.geo), big = buildRig(B.species.drone.geo);
    const idle = parseAnims(B.species.drone.animation).idle;
    const buf = poseRig(small, []);
    const out = poseRig(big, [{ clip: idle, t: 0.3, w: 1 }], buf);
    expect(out.length).toBeGreaterThanOrEqual(big.bones.length * 16);
    expect(out.every(Number.isFinite)).toBe(true);
  });
});
