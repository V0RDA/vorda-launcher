import { describe, expect, it } from 'vitest';
import { faces, faceTransform, headPitch, headYaw, PARTS } from './skin';

describe('UV-развёртка скина 64×64', () => {
  it('голова: лицо в (8,8), макушка в (8,0), затылок в (24,8)', () => {
    const f = Object.fromEntries(faces(PARTS.head.base).map((x) => [x.name, x]));
    expect([f.front.tu, f.front.tv, f.front.fw, f.front.fh]).toEqual([8, 8, 8, 8]);
    expect([f.top.tu, f.top.tv]).toEqual([8, 0]);
    expect([f.back.tu, f.back.tv]).toEqual([24, 8]);
  });
  it('тело 8×12×4: перед в (20,20)', () => {
    const f = faces(PARTS.body.base).find((x) => x.name === 'front')!;
    expect([f.tu, f.tv, f.fw, f.fh]).toEqual([20, 20, 8, 12]);
  });
  it('левая рука и нога — из нижней половины скина 64×64', () => {
    expect(faces(PARTS.armL.base).find((x) => x.name === 'front')).toMatchObject({ tu: 36, tv: 52 });
    expect(faces(PARTS.legL.base).find((x) => x.name === 'front')).toMatchObject({ tu: 20, tv: 52 });
  });
  it('все грани в пределах текстуры', () => {
    for (const p of Object.values(PARTS))
      for (const c of [p.base, p.over])
        for (const f of faces(c)) {
          expect(f.tu + f.fw).toBeLessThanOrEqual(64);
          expect(f.tv + f.fh).toBeLessThanOrEqual(64);
        }
  });
  it('грань отодвигается на половину размера кубоида', () => {
    expect(faceTransform('front', PARTS.body.base, 10)).toBe('translateZ(20px)');
    expect(faceTransform('left', PARTS.body.base, 10)).toBe('rotateY(90deg) translateZ(40px)');
  });
});

describe('взгляд за курсором', () => {
  it('не больше ±45° по горизонтали и ±20° по вертикали', () => {
    expect(headYaw(1)).toBe(45);
    expect(headYaw(-3)).toBe(-45);
    expect(headPitch(2)).toBe(20);
    expect(headYaw(0)).toBe(0);
  });
});
