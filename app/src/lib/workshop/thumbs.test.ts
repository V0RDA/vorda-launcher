// Миниатюры витрины на canvas: оси CSS, перевод костей клипа и геометрия манекена (без DOM).
import { describe, expect, it } from 'vitest';
import { RX, RY, RZ, ap, boneM, boxPolys, mannequinQuads, rigOfClip, tone } from './thumbs';
import { cssOf } from './clip';

const close = (a: number[], b: number[]) => a.forEach((v, i) => expect(v).toBeCloseTo(b[i], 5));

describe('миниатюры Мастерской', () => {
  it('повороты как в CSS: rotateX(+) несёт низ к зрителю (+z), rotateY(+) — +x к −z, rotateZ(+) — +x к +y', () => {
    close(ap(RX(90), [0, 1, 0]), [0, 0, 1]);
    close(ap(RY(90), [1, 0, 0]), [0, 0, -1]);
    close(ap(RZ(90), [1, 0, 0]), [0, 1, 0]);
  });

  it('кость клипа −90° по X (в игре — рука вперёд) — кисть перед телом, к зрителю, как у cssOf', () => {
    const arm = { r: [-90, 0, 0] as [number, number, number], p: [0, 0, 0] as [number, number, number] };
    close(ap(boneM(arm), [0, 12, 0]), [0, 0, 12]);
    expect(cssOf(arm, 1)).toBe('rotateZ(0deg) rotateY(0deg) rotateX(90deg)');
  });

  it('манекен в покое: анфас — только перед (12 граней), в повороте видны и бока; от макушки до ступней', () => {
    expect(mannequinQuads({}, false, 0).length).toBe(12);
    const q = mannequinQuads({}, false, -20);
    expect(q.length).toBeGreaterThan(20);
    const ys = q.flatMap((f) => [f.o[1], f.v[1]]);
    expect(Math.min(...ys)).toBeLessThan(0.5); // макушка
    expect(Math.max(...ys)).toBeGreaterThan(31.5); // ступни
  });

  it('рука вперёд в клипе выходит к зрителю, а не за спину', () => {
    const rest = mannequinQuads({}, false, 0);
    const fwd = mannequinQuads(rigOfClip({ rightArm: { r: [-90, 0, 0], p: [0, 0, 0] } }), false, 0);
    const maxZ = (qs: typeof rest) => Math.max(...qs.map((f) => f.z));
    expect(maxZ(rest)).toBeCloseTo(4.5, 1); // перед головы со слоем поверх
    expect(maxZ(fwd)).toBeGreaterThan(9); // кисть на длине руки перед грудью
    const back = mannequinQuads(rigOfClip({ rightArm: { r: [90, 0, 0], p: [0, 0, 0] } }), false, 0);
    expect(maxZ(back)).toBeCloseTo(maxZ(rest), 1); // рука назад — за спиной, ближе головы ничего нет
  });

  it('кубики вещей: видимые грани отсортированы от дальних к ближним, свет сверху', () => {
    const p = boxPolys([{ x: 0, y: 0, z: 0, w: 4, h: 4, d: 4, c: '#808080' }]);
    expect(p.length).toBe(3); // перед/бок/верх в ракурсе сверху-сбоку
    for (let i = 1; i < p.length; i++) expect(p[i].z).toBeGreaterThanOrEqual(p[i - 1].z);
    expect(tone('#808080', 0.5)).toBe('rgb(192,192,192)');
    expect(tone('#fff', -0.5)).toBe('rgb(128,128,128)');
  });
});
