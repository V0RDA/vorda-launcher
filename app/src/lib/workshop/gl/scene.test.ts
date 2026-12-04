import { describe, expect, it } from 'vitest';
import { apply, m4, mul, poseBone, rotX, rotY, rotZ, translate } from './mat';
import { Scene, newFrame, type LookInput } from './scene';
import { builders, voxChunk } from './mesh';
import { writeShadow, writeSprites } from './sprites';
import { STRIDE, F_ADD } from '../auraFx';
import { worldOf, type VModel } from '../vox';
import type { Clip } from '../clip';
import { sample } from '../clip';

const look = (over: Partial<LookInput> = {}): LookInput => ({
  slim: false, hideHat: false, parts: [], headBoxes: [], torsoBoxes: [], petBoxes: null, cape: false, pet: null, petVox: [], petFly: false, prop: null, fx: true, lod: 1, ...over,
});
const pt = (S: Scene, bone: number, x: number, y: number, z: number) => apply(S.world.subarray(bone * 16, bone * 16 + 16), x, y, z).map((v) => +v.toFixed(3));
/** Кость первой вершины материала, у которой есть точка (x, y, z) — для проверок, где сидит деталь */
const vertsOf = (S: Scene, mat: 'skin' | 'color' | 'cape') => {
  const B = S.B[mat], out: { p: number[]; bone: number }[] = [];
  for (let i = 0; i < B.n; i++) out.push({ p: [B.f[i * 10], B.f[i * 10 + 1], B.f[i * 10 + 2]], bone: B.f[i * 10 + 9] });
  return out;
};
const worldBox = (S: Scene, mat: 'skin' | 'color' | 'cape') => {
  const lo = [Infinity, Infinity, Infinity], hi = [-Infinity, -Infinity, -Infinity];
  for (const v of vertsOf(S, mat)) {
    const w = pt(S, v.bone, v.p[0], v.p[1], v.p[2]);
    for (let k = 0; k < 3; k++) (lo[k] = Math.min(lo[k], w[k])), (hi[k] = Math.max(hi[k], w[k]));
  }
  return { lo, hi };
};

describe('mat — те же повороты, что CSS и vox.ts', () => {
  it('rotX/Y/Z и порядок умножения совпадают с worldOf (vox.ts)', () => {
    const node = { p: -1, t: [1, 2, 3] as [number, number, number], r: [0.3, -0.7, 1.1] as [number, number, number], s: [1, 1, 1] as [number, number, number] };
    const ref = worldOf({ bone: 'head', nodes: [node], chunks: [] }, 0, 0);
    const m = m4();
    translate(m, 1, 2, 3);
    rotX(m, (0.3 * 180) / Math.PI);
    rotY(m, (-0.7 * 180) / Math.PI);
    rotZ(m, (1.1 * 180) / Math.PI);
    for (let i = 0; i < 16; i++) expect(m[i]).toBeCloseTo(ref[i], 5);
  });
  it('mul без аллокаций и с совпадающим выходом', () => {
    const a = m4(), b = m4();
    translate(a, 1, 0, 0);
    rotY(b, 90);
    mul(a, a, b);
    expect(apply(a, 0, 0, 1).map((v) => +v.toFixed(5))).toEqual([2, 0, 0]);
  });
  it('поза кости как cssOf: рука −90° по X смотрит вперёд (к зрителю, +z)', () => {
    const m = m4();
    poseBone(m, [-90, 0, 0], [0, 0, 0]);
    expect(apply(m, 0, 10, 0).map((v) => +v.toFixed(4))).toEqual([0, 0, 10]);
  });
});

describe('сцена — скелет как у CSS-манекена', () => {
  it('стойка: голова 0..8, тело 8..20, ноги 20..32, ступни на y = 32', () => {
    const S = new Scene(look());
    S.update(newFrame());
    const f = newFrame();
    f.yaw = 0;
    S.update(f);
    const b = worldBox(S, 'skin');
    // слой поверх раздут (как scale3d у .mq-over), поэтому края чуть шире
    expect(b.lo[1]).toBeLessThan(0.01);
    expect(b.lo[1]).toBeGreaterThan(-1);
    expect(b.hi[1]).toBeGreaterThan(31.9);
    expect(b.hi[1]).toBeLessThan(33);
    expect(Math.abs(b.lo[0] + b.hi[0])).toBeLessThan(0.2); // симметрично
  });
  it('гибкий клип прячет ванильное тело и показывает гибкое — та же высота', () => {
    const S = new Scene(look());
    const f = newFrame();
    f.yaw = 0;
    f.flex = true;
    f.pose = {};
    S.update(f);
    const b = worldBox(S, 'skin'); // ванильные вершины схлопнуты в точку, гибкие — на месте
    expect(b.hi[1]).toBeGreaterThan(31.5);
    expect(b.lo[1]).toBeLessThan(0.5);
  });
  it('клип двигает руку: правая рука вперёд', () => {
    const S = new Scene(look());
    const clip: Clip = { len: 1, loop: true, guard: false, b: { rightArm: { r: [[0, -90, 0, 0, 'linear'], [1, -90, 0, 0, 'linear']] } } };
    const f = newFrame();
    f.yaw = 0;
    f.pose = sample(clip, 0.5);
    S.update(f);
    const b = worldBox(S, 'skin');
    expect(b.hi[2]).toBeGreaterThan(10); // кисть ушла к зрителю на длину руки
  });
  it('плащ — за спиной, развёрнут лицом назад', () => {
    const S = new Scene(look({ cape: true }));
    const f = newFrame();
    f.yaw = 0;
    S.update(f);
    const b = worldBox(S, 'cape');
    expect(b.hi[2]).toBeLessThan(-1.5);
    expect(b.lo[1]).toBeGreaterThan(7.5);
    expect(b.hi[0] - b.lo[0]).toBeGreaterThan(9.9);
  });
  it('поворот yaw вращает фигуру вокруг середины роста; питомец не входит в фигуру', () => {
    const S = new Scene(look({ petBoxes: [{ x: 0, y: -2, z: 0, w: 4, h: 4, d: 4, c: '#ffaa00' }] }));
    const f = newFrame();
    f.yaw = 90;
    S.update(f);
    const pet = worldBox(S, 'color');
    expect(pet.lo[0]).toBeGreaterThan(8); // сбоку справа от фигуры
  });
  it('модель мода на голове: воксели в осях модели (y вверх) над макушкой', () => {
    const m: VModel = { parts: [{ bone: 'head', nodes: [{ p: -1, t: [0, 8, 0], r: [0, 0, 0], s: [1, 1, 1] }], chunks: [{ node: 0, s: 0.5, pal: [[200, 20, 20, 255, 0, 0]], vox: btoa(String.fromCharCode(0, 0, 0, 0, 63)) }] }] };
    const S = new Scene(look({ parts: [{ key: 'hat:x', slot: 'hat', model: m }] }));
    const f = newFrame();
    f.yaw = 0;
    S.update(f);
    const b = worldBox(S, 'color');
    expect(b.hi[1]).toBeLessThanOrEqual(0); // выше макушки (y вниз)
    expect(b.lo[1]).toBeCloseTo(-0.5, 3);
  });
  it('кадр не создаёт новых массивов костей', () => {
    const S = new Scene(look());
    const w1 = S.update(newFrame()), w2 = S.update(newFrame());
    expect(w1).toBe(w2);
  });
});

describe('геометрия и частицы', () => {
  it('HD-воксели: квад на каждую видимую грань, светящиеся — в своём материале, ореолы у кучек', () => {
    const B = builders();
    const b = new Uint8Array([0, 0, 0, 0, 63, 1, 0, 0, 1, 63, 2, 0, 0, 1, 63]);
    voxChunk(B, b, [[100, 100, 100, 255, 0, 0], [255, 200, 0, 255, 1, 0]], 0.5, 3);
    expect(B.color.ni / 6).toBe(6);
    expect(B.glow.ni / 6).toBe(12);
    expect(B.halo.ni).toBeGreaterThan(0);
    expect(B.color.f[9]).toBe(3);
  });
  it('частицы: обычные с начала, со сложением — следом; тень — эллипс на земле', () => {
    const buf = new Float32Array(2 * STRIDE);
    buf.set([0, 10, 0, 0, 0, 0, 2, 1, 0, 3, 0, 0, 1, 1]);
    buf.set([0, 5, 0, 0, 0, 0, 2, 1, 0, 3, 0, F_ADD, 1, 1], STRIDE);
    const m = m4();
    translate(m, 0, 32, 0);
    m[5] = -1;
    const f = new Float32Array(3 * 40), u = new Uint8Array(f.buffer), out = [0, 0];
    writeSprites(buf, 2, m, 0, f, u, 7, out);
    expect(out).toEqual([1, 1]);
    expect(f[1]).toBeCloseTo(32 - 10 - 1, 4); // y вниз: 10 px над ступнями, полуразмер 1
    writeShadow(f, u, 2, 7);
    expect(f[2 * 40 + 1]).toBeCloseTo(32.05, 4);
  });
});

describe('Skin+, SVG-крылья, служебные клипы, след предмета (cosmetics-hd, WebGL2 2-й круг)', async () => {
  const { WALK, SIT, builtinClip, ClipTable, PoseBuf } = await import('./pose');
  const { Trail } = await import('./sprites');
  const catalog = (await import('../../../../public/skinplus/catalog.json')).default as unknown as import('../../skins/skinplus').Catalog;
  it('Skin+: причёска и аксессуары вокселями, форма тела — квадами скина, лицо — три кадра', () => {
    const L = catalog.looks['look-ranger'];
    const sel = { v: 1 as const, body: L.body, hair: L.hair ?? null, face: L.face ?? null, expr: L.expr ?? 'neutral', acc: L.acc ?? [], colors: {} };
    const S = new Scene(look({ skinplus: { cat: catalog, sel, colors: {}, tex: 'x.png', slim: true, skinTone: null, moving: false, seed: 1 }, hideHat: true }));
    expect(S.B.color.n + S.B.glass.n + S.B.glow.n).toBeGreaterThan(100);
    expect(S.B.face.ni / 6).toBe(3);
    const f = newFrame();
    f.yaw = 0;
    f.blink = 2;
    S.update(f);
    // виден только третий кадр лица (низ картинки, v от 2/3 до 1): у двух других вершины схлопнуты
    const F = S.B.face, seen = new Set<number>();
    for (let i = 0; i < F.n; i++) {
      const b = F.f[i * 10 + 9], w = pt(S, b, F.f[i * 10], F.f[i * 10 + 1], F.f[i * 10 + 2]);
      if (Math.abs(w[0]) > 0.01) seen.add(b);
    }
    expect(seen.size).toBe(1);
    for (let i = 0; i < F.n; i++) if (seen.has(F.f[i * 10 + 9])) expect(F.f[i * 10 + 7]).toBeGreaterThan(0.66);
  });
  it('SVG-крылья: два крыла за спиной, у редких — второй слой', () => {
    const S = new Scene(look({ svgWings: { shape: 'membrane', small: false, rank: 4 } }));
    expect(S.B.wing.ni / 6).toBe(4);
    const f = newFrame();
    f.yaw = 0;
    f.live = false;
    S.update(f);
    // корни крыльев — за спиной (z −2,6), кончики разведены в стороны (как .mq-wings у CSS-манекена: rotateY ∓28°)
    for (let i = 0; i < S.B.wing.n; i++) {
      const x = S.B.wing.f[i * 10], w = pt(S, S.B.wing.f[i * 10 + 9], x, S.B.wing.f[i * 10 + 1], S.B.wing.f[i * 10 + 2]);
      if (Math.abs(x) < 1) expect(w[2]).toBeLessThan(-2);
      else expect(Math.abs(w[0])).toBeGreaterThan(4);
    }
  });
  it('«Шаг» и «Сидит» — клипы вместо CSS: ноги в противофазе, сидя ноги вперёд', () => {
    expect(builtinClip('walk')).toBe(WALK);
    expect(builtinClip('dab')).toBeNull();
    const T = new ClipTable(WALK), p = new PoseBuf();
    T.at(0, p);
    expect(p.pose.rightLeg.r[0]).toBeCloseTo(-30, 5);
    expect(p.pose.leftLeg.r[0]).toBeCloseTo(30, 5);
    new ClipTable(SIT).at(0.5, p);
    expect(p.pose.rightLeg.r[0]).toBeCloseTo(-86, 5);
    expect(p.pose.root.p[1]).toBeCloseTo(-10, 5);
  });
  it('след предмета: лента между точками истории, гаснет со временем', () => {
    const tr = new Trail(), f = new Float32Array(20 * 40), u = new Uint8Array(f.buffer);
    for (let k = 0; k < 5; k++) (tr.push([k, 0, 0], [k, 10, 0]), tr.tick(0.02));
    const end = tr.write(f, u, 3, 0, 0.2, 0xff0000, 1);
    expect(end).toBe(4);
    expect(u[(0 * 4 + 1) * 40 + 32]).toBe(255); // красный
    tr.tick(1);
    expect(tr.write(f, u, 3, 0, 0.2, 0xff0000, 1)).toBe(0);
  });
});
