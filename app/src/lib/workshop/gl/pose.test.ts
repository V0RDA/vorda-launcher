import { describe, expect, it } from 'vitest';
import moves from '../../../../public/nexus/moves.json';
import flexMoves from '../../../../public/nexus/flex-moves.json';
import bundle from '../../../../public/nexus/pets/pets.json';
import { BONES, ClipTable, PoseBuf, RATE, blendInto } from './pose';
import { blendPose, sample, turnsOf, unturn, type Clip, type Pose } from '../clip';
import { poseRig, buildRig, parseAnims, type PetsBundle, type Layer } from '../pets';

const clips = { ...(moves as unknown as Record<string, Clip>), ...(flexMoves as unknown as Record<string, Clip>) };
const ids = Object.keys(clips).filter((_, i) => i % 9 === 0).slice(0, 24);
const val = (p: Pose, b: string, k: 'r' | 'p', i: number) => p[b as keyof Pose]?.[k][i] ?? 0;

describe('поза клипа без аллокаций = clip.ts', () => {
  it('в кадрах таблицы (60 в секунду) — ровно как unturn(sample()) и blendPose', () => {
    const raw = new PoseBuf(), pose = new PoseBuf(), shown = new PoseBuf(), tmp = new PoseBuf();
    for (const id of ids) {
      const c = clips[id], T = new ClipTable(c), turns = turnsOf(c);
      for (const f of [0, 7, Math.floor(c.len * RATE * 0.5), Math.floor(c.len * RATE) - 1]) {
        const t = f / RATE;
        T.at(t, raw);
        const ref = unturn(sample(c, t), turns);
        for (const b of BONES) for (let i = 0; i < 3; i++) {
          expect(raw.pose[b].r[i]).toBeCloseTo(val(ref, b, 'r', i), 6);
          expect(raw.pose[b].p[i]).toBeCloseTo(val(ref, b, 'p', i), 6);
        }
        for (const w of [0.3, 1]) {
          blendInto(null, raw, w, pose, shown, tmp);
          const want = blendPose(null, ref, w);
          for (const b of BONES) for (let i = 0; i < 3; i++) {
            expect(pose.pose[b].r[i]).toBeCloseTo(val(want.pose, b, 'r', i), 6);
            expect(shown.pose[b].r[i]).toBeCloseTo(val(want.shown, b, 'r', i), 6);
          }
        }
      }
    }
  });
  it('между кадрами таблицы — линейно между соседними кадрами; почти везде совпадает с sample() до 3°', () => {
    const raw = new PoseBuf(), A = new PoseBuf(), B = new PoseBuf();
    let far = 0, total = 0;
    for (const id of ids) {
      const c = clips[id], T = new ClipTable(c), turns = turnsOf(c);
      for (let k = 0; k < 20; k++) {
        const t = ((k + 0.37) / 20) * c.len, f0 = Math.floor(t * RATE);
        T.at(t, raw);
        T.at(f0 / RATE, A);
        T.at((f0 + 1) / RATE, B);
        const ref = unturn(sample(c, t), turns);
        for (const bn of BONES) for (let i = 0; i < 3; i++) {
          const v = raw.pose[bn].r[i], lo = Math.min(A.pose[bn].r[i], B.pose[bn].r[i]), hi = Math.max(A.pose[bn].r[i], B.pose[bn].r[i]);
          expect(v).toBeGreaterThanOrEqual(lo - 1e-6);
          expect(v).toBeLessThanOrEqual(hi + 1e-6);
          total++;
          // скачки клипа (ступенчатые ключи, рывок стража рук) внутри 1/60 с — единственные места расхождения
          if (Math.abs(v - val(ref, bn, 'r', i)) > 3) far++;
        }
      }
    }
    expect(far / total).toBeLessThan(0.002);
  });
});

describe('поза питомца без аллокаций', () => {
  it('poseRig пишет в тот же буфер и даёт конечные матрицы', () => {
    const b = bundle as unknown as PetsBundle;
    const sp = Object.values(b.species)[0];
    const rig = buildRig(sp.geo), anims = parseAnims(sp.animation);
    const idle = anims.idle ?? Object.values(anims)[0];
    const layers: Layer[] = [{ clip: idle, t: 0.4, w: 1 }];
    const out = poseRig(rig, layers);
    const again = poseRig(rig, layers, out);
    expect(again).toBe(out);
    expect([...out].every(Number.isFinite)).toBe(true);
  });
});
