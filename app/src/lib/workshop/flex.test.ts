import { describe, expect, it } from 'vitest';
import { BONES, PIVOT, isFlexClip, pieceView, pieces, poseCss, seam } from './flex';

describe('гибкий манекен (риг мода Nexus)', () => {
  it('нулевая поза — ванильная модель: плечо в y 2, кисть в y 10, стопа в y 22', () => {
    const at = (chain: (keyof typeof PIVOT)[]) => chain.reduce((p, b) => p.map((v, i) => v + PIVOT[b][i]) as [number, number, number], [0, 0, 0] as [number, number, number]);
    expect(at(['belly', 'chest', 'rightArm'])).toEqual([-5, 2, 0]);
    expect(at(['belly', 'chest', 'rightArm', 'rightForearm', 'rightHand'])).toEqual([-6, 10, 0]);
    expect(at(['leftLeg', 'leftShin', 'leftFoot'])).toEqual([1.9, 22, 0]);
    expect(at(['belly', 'chest', 'head'])).toEqual([0, 0, 0]);
  });

  it('скин режется по строкам 6 + 4 + 2, сегменты заходят в родителя', () => {
    const [up] = pieces('rightArm', false), [fore] = pieces('rightForearm', false), [foot] = pieces('rightFoot', false);
    expect([up.r0, up.r1]).toEqual([0, 6]);
    expect([fore.r0, fore.r1, fore.box[1]]).toEqual([5.4, 10, -0.6]);
    expect([foot.r0, foot.box[1]]).toEqual([9.5, -0.5]);
  });

  it('кисть — цельный блок без пальцев (27.11), заходит в предплечье без щели', () => {
    for (const b of ['leftHand', 'rightHand'] as const)
      for (const slim of [false, true]) {
        const h = pieces(b, slim);
        expect(h).toHaveLength(1);
        expect(h[0].fb).toBeUndefined();
        expect(h[0].box[1]).toBeLessThan(0); // нахлёст в предплечье
        expect([h[0].r1, h[0].cutBottom]).toEqual([12, false]); // низ кисти — из развёртки, как у ванильной руки
        // размеры — как FlexRig.hand мода при сжатии 0,3: полуширина 1,56 (узкая 1,36), длина 2,9, полуглубина 2,24
        const [x0, , z0, x1, y1, z1] = h[0].box;
        expect(x1 - x0).toBeCloseTo(slim ? 2.72 : 3.12);
        expect(y1).toBeCloseTo(2.9);
        expect(z1 - z0).toBeCloseTo(4.48);
        expect((x0 + x1) / 2).toBeCloseTo(0);
      }
  });

  it('вес 0 — поза покоя, у всех костей и пальцев есть трансформ', () => {
    const pose = { rightShin: { r: [100, 0, 0] as [number, number, number], p: [0, 0, 0] as [number, number, number] } };
    expect(poseCss(pose, 10, false, 0).rightShin).toBe(poseCss({}, 10, false).rightShin);
    expect(poseCss(pose, 10, false).rightShin).toContain('rotateX(-100deg)');
    const keys = Object.keys(poseCss({}, 10, false));
    for (const b of BONES) expect(keys).toContain(b);
    expect(keys).toContain('root');
    expect(keys.some((k) => /Finger|Thumb/.test(k))).toBe(false);
  });

  it('грани берут нужные строки развёртки', () => {
    const v = pieceView(pieces('rightForearm', false)[0], 10);
    const front = v.faces.find((f) => f.name === 'front')!;
    // 4 px шириной, 4,6 строки высотой; строки 5,4…10 руки (v 16 + 4 + 5,4 = 25,4)
    expect(front.style).toContain('width:40px;height:46px');
    expect(front.style).toContain('background-position:-440px -254px');
  });

  it('гибкий клип узнаётся по флагу или по костям локтей и коленей', () => {
    expect(isFlexClip({ b: { rightForearm: {} } })).toBe(true);
    expect(isFlexClip({ flex: true, b: {} })).toBe(true);
    expect(isFlexClip({ b: { rightArm: {} } })).toBe(false);
  });
});

describe('стыки граней без щелей (26.11: «чёрные полоски на манекене»)', () => {
  it('грань растягивается от центра на 0,4 px с каждого края', () => {
    const m = seam(40, 20).match(/scale\(([\d.]+),([\d.]+)\)/)!;
    expect(Number(m[1]) * 40).toBeCloseTo(40.8, 2);
    expect(Number(m[2]) * 20).toBeCloseTo(20.8, 2);
    expect(seam(0, 10)).toBe('');
  });
  it('у всех граней гибкого тела есть нахлёст', () => {
    for (const b of BONES) for (const pc of pieces(b, false)) for (const f of pieceView(pc, 10).faces) expect(f.style).toMatch(/scale\(/);
  });
});
