// Клипы движений мода в превью Мастерской: интерполяция ключей Bedrock, секции «вход → цикл», поза миниатюры.
import { describe, expect, it } from 'vitest';
import moves from '../../../public/nexus/moves.json';
import flexMoves from '../../../public/nexus/flex-moves.json';
import { blendPose, clipTime, cssOf, poseTime, sample, sampleRaw, sampleTrack, turnsOf, unturn, wrapPose, mixPose, type Clip, type Key, type Pose } from './clip';

const clips = moves as unknown as Record<string, Clip>;

describe('клипы Nexus', () => {
  it('собраны из мода: 124 движения, у каждого есть кости и длина', () => {
    expect(Object.keys(clips).length).toBeGreaterThanOrEqual(100);
    for (const c of Object.values(clips)) {
      expect(c.len).toBeGreaterThan(0);
      expect(Object.keys(c.b).length).toBeGreaterThan(0);
    }
    expect(clips['orig-double-snap'].sec?.loop).toEqual([1.07, 5.36]);
  });
  it('интерполяция: линейно, с easing, catmullrom проходит через ключи', () => {
    const lin: Key[] = [[0, 0, 0, 0, 'l'], [1, 10, -10, 4, 'l']];
    expect(sampleTrack(lin, 0.5)).toEqual([5, -5, 2]);
    expect(sampleTrack(lin, -1)).toEqual([0, 0, 0]);
    expect(sampleTrack(lin, 9)).toEqual([10, -10, 4]);
    const eased: Key[] = [[0, 0, 0, 0, 'l'], [1, 10, 0, 0, 'easeInOutSine']];
    expect(sampleTrack(eased, 0.25)[0]).toBeLessThan(2.5);
    const cat: Key[] = [[0, 0, 0, 0, 'c'], [1, 10, 0, 0, 'c'], [2, 0, 0, 0, 'c']];
    expect(sampleTrack(cat, 1)[0]).toBeCloseTo(10);
  });
  it('«Двойной щёлк»: на акценте правая рука поднята вверх-наружу, как в описании мода', () => {
    // Мастерская играет гибкий клип (flex-moves.json важнее сложенной копии в moves.json, см. loadClips)
    const c = (flexMoves as unknown as Record<string, Clip>)['orig-double-snap'];
    // первый щелчок (1,61 с): на гибком риге рука поднята отведением плеча — вверх через сторону, локоть почти прямой
    const pose = sample(c, 1.61);
    expect(pose.rightArm!.r[2]).toBeGreaterThan(120);
    expect(Math.abs(pose.rightForearm!.r[0])).toBeLessThan(45);
    expect(cssOf(pose.rightArm!, 10)).toMatch(/rotateZ\(1[2-5]\d/);
    expect(cssOf({ r: [-90, 10, 20], p: [1, 2, 3] }, 10)).toBe('translate3d(10px,-20px,30px) rotateZ(20deg) rotateY(-10deg) rotateX(90deg)');
  });
  it('вход проигрывается один раз, дальше — по кругу цикл; поза миниатюры — первый акцент', () => {
    const c = clips['orig-double-snap'];
    expect(clipTime(c, 0.5)).toBeCloseTo(0.5);
    const span = 5.36 - 1.07;
    expect(clipTime(c, 1.07 + span + 0.2)).toBeCloseTo(1.27);
    expect(poseTime(c)).toBeCloseTo(1.07);
    const once: Clip = { len: 2, loop: false, b: {} };
    expect(clipTime(once, 2.5)).toBe(2); // эмоция держит последний кадр, потом повтор
  });
});

describe('вход в клип без лишних оборотов (24.11: «голова/фигура бешено крутится в начале»)', () => {
  const all: Record<string, Clip> = { ...(moves as unknown as Record<string, Clip>), ...(flexMoves as unknown as Record<string, Clip>) };
  const ease = (x: number) => x * x * x * (x * (x * 6 - 15) + 10);
  // тот же вход, что в Mannequin: поза без целых оборотов, пока вес < 1 — углы в (−180, 180], умножение на вес
  const entry = (c: Clip, fix: boolean) => {
    const turns = turnsOf(c);
    let prev: Record<string, number[]> = {}, worst = 0, who = '';
    for (let fr = 0; fr < 20; fr++) {
      const el = fr / 60, w = ease(Math.min(1, el / 0.28));
      let pose = sample(c, clipTime(c, el));
      if (fix) pose = w < 1 ? wrapPose(unturn(pose, turns)) : unturn(pose, turns);
      for (const [b, v] of Object.entries(pose)) {
        const a = v!.r.map((x) => x * w);
        if (prev[b]) for (let k = 0; k < 3; k++) { const d = Math.abs(a[k] - prev[b][k]); if (d > worst) (worst = d), (who = b); }
        prev[b] = a;
      }
    }
    return { worst, who };
  };
  it('клипы, начинающие с 360°, раньше давали оборот за 0,28 с — теперь нет', () => {
    const spun = Object.entries(all).filter(([, c]) => entry(c, false).who === 'root' && entry(c, false).worst > 30);
    expect(spun.length).toBeGreaterThan(0); // victory-spin, blade-flurry…
    for (const [id, c] of spun) expect(entry(c, true).worst, id).toBeLessThan(30);
  });
  it('целые обороты снимаются по первому ключу, свёртка — к ближайшему от нуля', () => {
    const c: Clip = { len: 1, loop: true, b: { root: { r: [[0, 0, 720, -360, 'l'], [1, 0, 900, 0, 'l']] } } };
    expect(turnsOf(c).root).toEqual([0, 720, -360]);
    expect(unturn(sample(c, 1), turnsOf(c)).root!.r).toEqual([0, 180, 360]);
    expect(wrapPose({ root: { r: [190, -190, 500], p: [0, 0, 0] } }).root!.r).toEqual([-170, 170, 140]);
  });
});

describe('смена движения без прыжка в стойку', () => {
  it('новая поза входит из показанной кратчайшим путём', () => {
    const from = { head: { r: [-68, 170, 0] as [number, number, number], p: [0, 0, 0] as [number, number, number] } };
    const to = { head: { r: [0, -170, 0] as [number, number, number], p: [0, 2, 0] as [number, number, number] }, rightArm: { r: [-90, 0, 0] as [number, number, number], p: [0, 0, 0] as [number, number, number] } };
    expect(mixPose(from, to, 0).head!.r).toEqual([-68, 170, 0]); // первый кадр — там же, где была голова
    const half = mixPose(from, to, 0.5);
    expect(half.head!.r[0]).toBe(-34);
    expect(Math.abs(half.head!.r[1])).toBe(180); // 170 → −170 через 180, а не через 0
    expect(half.head!.p).toEqual([0, 1, 0]);
    expect(half.rightArm!.r).toEqual([-45, 0, 0]); // кости без прошлой позы — от стойки
    expect((((mixPose(from, to, 1).head!.r[1]) % 360) + 360) % 360).toBe(190); // то же, что −170
  });
  it('без прошлой позы — то же, что вес по стойке', () => {
    const to = { root: { r: [10, -20, 30] as [number, number, number], p: [2, 4, 0] as [number, number, number] } };
    expect(mixPose(null, to, 0.25).root).toEqual({ r: [2.5, -5, 7.5], p: [0.5, 1, 0] });
  });
});

describe('страж рук отключается у клипа (guard: false)', () => {
  it('рука у лица остаётся там, где её поставил клип', () => {
    const b = { rightArm: { r: [[0, -150, 0, 60, 'l']] as Key[] }, head: { r: [[0, 0, 0, 0, 'l']] as Key[] } };
    const on: Clip = { len: 1, loop: true, b }, off: Clip = { len: 1, loop: true, guard: false, b };
    expect(sample(off, 0).rightArm!.r).toEqual([-150, 0, 60]);
    expect(sample(off, 0)).toEqual(sampleRaw(off, 0));
    expect(sample(on, 0).rightArm).toBeDefined();
  });
  it('у дэба и «L на лбу» в выгрузке страж выключен', () => {
    const fm = flexMoves as unknown as Record<string, Clip>;
    for (const id of ['dab', 'l-sign']) if (fm[id]) expect(fm[id].guard, id).toBe(false);
  });
});

describe('смена движения во время проигрывания (28.11: «голова крутится, при смене всё ломается»)', () => {
  const all: Record<string, Clip> = { ...(moves as unknown as Record<string, Clip>), ...(flexMoves as unknown as Record<string, Clip>) };
  const ids = Object.keys(all);
  const ease = (x: number) => x * x * x * (x * (x * 6 - 15) + 10);
  /** Плеер как в Mannequin: вход 0,28 с из показанной позы (blendPose); шаг между кадрами — самый большой поворот кости. */
  function play(seq: [string, number][]) {
    let shown: Pose | null = null, prev: Pose | null = null;
    const steps: { d: number; afterSwitch: boolean }[] = [];
    for (const [id, dur] of seq) {
      const c = all[id], turns = turnsOf(c), entry = shown;
      for (let f = 0; f * (1 / 60) < dur; f++) {
        const el = f / 60, w = ease(Math.min(1, el / 0.28));
        const b = blendPose(entry, unturn(sample(c, clipTime(c, el)), turns), w);
        const pose = b.shown; // сравниваем свёрнутые углы: целые обороты на экране не видны
        if (prev) {
          let d = 0;
          for (const k of new Set([...Object.keys(prev), ...Object.keys(pose)]) as Set<keyof Pose>)
            for (let a = 0; a < 3; a++) {
              const x = prev[k]?.r[a] ?? 0, y = pose[k]?.r[a] ?? 0;
              d = Math.max(d, Math.abs(y - x - 360 * Math.round((y - x) / 360)));
            }
          steps.push({ d, afterSwitch: f < 3 });
        }
        prev = pose;
        shown = b.shown;
      }
    }
    return steps;
  }
  it('на стыке движений нет прыжка: первые кадры нового — не резче самого быстрого кадра внутри движений', () => {
    let seed = 7;
    const rnd = () => ((seed = (seed * 1103515245 + 12345) & 0x7fffffff) / 0x7fffffff);
    for (let run = 0; run < 25; run++) {
      // подряд 6 случайных движений, переключение через 0,05–1,6 с — и посреди входа, и посреди цикла
      const seq = Array.from({ length: 6 }, () => [ids[Math.floor(rnd() * ids.length)], 0.05 + rnd() * 1.55] as [string, number]);
      const steps = play(seq);
      const inside = Math.max(...steps.filter((s) => !s.afterSwitch).map((s) => s.d));
      const atSwitch = Math.max(...steps.filter((s) => s.afterSwitch).map((s) => s.d));
      expect(atSwitch, seq.map(([id, d]) => `${id}@${d.toFixed(2)}`).join(' → ')).toBeLessThanOrEqual(Math.max(inside, 25) + 15);
    }
  });
  it('гибкий танец ↔ обычная эмоция: вход из позы, а не из стойки', () => {
    const flexId = ids.find((id) => all[id].flex || all[id].b.rightForearm)!, stdId = ids.find((id) => !all[id].flex && !all[id].b.rightForearm && all[id].b.rightArm)!;
    const steps = play([[flexId, 1.2], [stdId, 0.5], [flexId, 0.5]]);
    expect(Math.max(...steps.filter((s) => s.afterSwitch).map((s) => s.d))).toBeLessThan(40);
  });
});
