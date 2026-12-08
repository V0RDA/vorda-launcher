// @ts-nocheck — читает public с диска (node:fs)
// Вещи головы поверх причёски Skin+ (правки владельца 06.12 и 08.12): все причёски × все вещи головы — по правилу
// headFit.ts, и сцена WebGL2 его выполняет: обруч и шляпа, что стоит сверху, подняты на волосы; шапка на голове прячет
// только то, что под ней (без «колпака» второго слоя скина); причёска Мастерской — вместо Skin+.
import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { buildItems } from './catalog';
import { clippable, clipUnderHat, FIT_K_MAX, hairFit, hatCovers, hatShape, hatWraps, headRule, NO_RULE, rimAt, SIDE_MIN } from './headFit';
import { bytes } from './vox';
import { lookOf } from './gl/look';
import { Scene, newFrame } from './gl/scene';
import { apply } from './gl/mat';

/** Те же числа в core/HeadFitTest.java мода */
const PARITY = { beanie: [36, 460, 6.25], wavesBeanie: 718, frostHood: 42 };
const read = (p: string) => JSON.parse(readFileSync(new URL(p, import.meta.url), 'utf8'));
const items = buildItems(read('./catalog.json'), null, 0);
const models = read('../../../public/nexus/models.json');
const sp = read('../../../public/skinplus/catalog.json');
const byKey = new Map(items.map((i) => [i.key, i]));
const hats = items.filter((i) => i.slot === 'hat' && models[i.key]);
const headItems = items.filter((i) => ['hat', 'ears', 'face', 'hair'].includes(i.slot) && models[i.key]);
const i8 = (b: number) => (b > 127 ? b - 256 : b);
/** Воксели детали Skin+ в осях модели (как clipUnderHat и сцена): [x, y, z, маска] */
function voxOf(p, b = bytes(p.chunk.vox)) {
  const s = p.chunk.s, pv = p.pivot ?? [0, 0, 0], mx = p.mirror ? -1 : 1, out = [];
  for (let i = 0; i + 4 < b.length; i += 5) out.push({ v: [i8(b[i]), i8(b[i + 1]), i8(b[i + 2])], x: pv[0] + mx * (i8(b[i]) + 0.5) * s, y: -(pv[1] + (i8(b[i + 1]) + 0.5) * s), z: -(pv[2] + (i8(b[i + 2]) + 0.5) * s), mask: b[i + 4] });
  return out;
}
const view = (hair: string) => ({ cat: sp, sel: { v: 1, look: null, body: null, hair, face: null, expr: 'neutral', acc: [], colors: {} }, colors: {}, tex: '', slim: false, skinTone: null, moving: false, seed: 7 });

/** Верх вершин сцены в пространстве головы (y вниз, макушка −8) по материалам вещей (без скина и Skin+) */
function topOf(look) {
  const s = new Scene(look);
  const f = newFrame();
  (f.yaw = 0), (f.pitch = 0), (f.live = false);
  const W = s.update(f), p = [0, 0, 0];
  let top = Infinity, n = 0;
  for (const name of ['color', 'glow', 'glass']) {
    const B = s.B[name];
    for (let i = 0; i < B.n; i++) {
      const o = i * 10, bone = B.f[o + 9];
      apply(W.subarray(bone * 16, bone * 16 + 16), B.f[o], B.f[o + 1], B.f[o + 2], p);
      top = Math.min(top, p[1] - 8);
      n++;
    }
  }
  return { top, n, spskin: s.B.color.n };
}

describe('вещи головы поверх причёски Skin+', () => {
  it('шляпы: на голову (шапки, шлемы, капюшоны) и на волосы (обручи, короны с донцем, цилиндры, ковбойские)', () => {
    const band = hats.filter((h) => !hatCovers(models[h.key])).map((h) => h.id);
    for (const id of ['tiara-amethyst', 'tiara-gold', 'crown', 'halo', 'flowers-sakura', 'laurel-gold', 'dark-crown-void', 'flame-crown']) expect(band).toContain(id);
    expect(hats.length - band.length).toBeGreaterThan(60);
    const wraps = hats.filter((h) => hatWraps(models[h.key])).map((h) => h.id);
    // 08.12: «Ледяная корона» и «Королевская корона» — донце сверху закрывает макушку, но корона стоит НА голове
    for (const id of ['vd26-frost-brow', 'royal', 'tophat', 'cowboy', 'wizard', 'fedora-black', 'party-gold', 'sombrero-straw', 'tiara-amethyst', 'crown']) expect(wraps).not.toContain(id);
    for (const id of ['beanie', 'cap', 'santa', 'knight-helm', 'hood-black', 'ushanka', 'bandana-red', 'pharaoh-gold', 'cap-patina']) expect(wraps).toContain(id);
    expect(wraps.length).toBeGreaterThan(40);
    // порог с запасом: у шапок на голове боков много, у шляп сверху — нет
    for (const h of hats) {
      const sh = hatShape(models[h.key]);
      if (sh.cover >= 18) expect(sh.side < SIDE_MIN / 4 || sh.side > SIDE_MIN * 2, h.id).toBe(true);
    }
  });
  it('каждая причёска Skin+ даёт посадку: обруч выше макушки на толщину волос и не раздут', () => {
    for (const [id, h] of Object.entries(sp.hair)) {
      const fit = hairFit(h.pieces);
      expect(fit, id).not.toBeNull();
      expect(fit.lift, id).toBeGreaterThanOrEqual(0.5);
      expect(fit.lift, id).toBeLessThanOrEqual(4);
      expect(fit.k, id).toBeGreaterThanOrEqual(1);
      expect(fit.k, id).toBeLessThanOrEqual(FIT_K_MAX);
    }
  });
  it('правило: причёска Мастерской → причёски Skin+ нет; шапка → обрезка по ней; обруч и шляпа сверху → на волосах', () => {
    const tiara = models['hat:tiara-amethyst'], cowboy = models['hat:cowboy'], beanie = models['hat:beanie'];
    expect(headRule(sp, view(null).sel, true, tiara)).toEqual(NO_RULE);
    for (const hair of Object.keys(sp.hair)) {
      const sel = view(hair).sel;
      expect(headRule(sp, sel, true, tiara)).toMatchObject({ hideHair: true, hatLayer: true });
      expect(headRule(sp, sel, false, beanie)).toMatchObject({ hideHair: false, underHat: true, fit: null, hatLayer: false });
      expect(headRule(sp, sel, false, beanie).hat).toBe(hatShape(beanie));
      for (const m of [cowboy, tiara, models['hat:vd26-frost-brow']]) {
        expect(headRule(sp, sel, false, m)).toMatchObject({ hideHair: false, underHat: false, hatLayer: false });
        expect(headRule(sp, sel, false, m).fit).not.toBeNull();
      }
    }
  });
  it('все причёски × все вещи головы: колпака нет нигде, шапка режет только то, что под ней', () => {
    for (const hair of Object.keys(sp.hair)) {
      const sel = view(hair).sel, pieces = sp.hair[hair].pieces;
      for (const it of headItems) {
        const m = models[it.key], name = `${hair} × ${it.key}`;
        const r = it.slot === 'hat' ? headRule(sp, sel, false, m) : headRule(sp, sel, it.slot === 'hair', null);
        if (it.slot === 'hair') {
          expect(r, name).toMatchObject({ hideHair: true, hatLayer: true });
          continue;
        }
        expect(r.hatLayer, name).toBe(false); // второй слой скина (гладкий куб) не вылезает ни под какой вещью
        if (!r.hat) {
          expect(r.underHat, name).toBe(false); // ничего не прячется
          expect(r.fit, name).not.toBeNull();
          continue;
        }
        for (const p of pieces) {
          if (!p.hideUnderHat) continue; // хвосты, косы, пряди сзади — как есть
          expect(clippable(p), name).toBe(true);
          const all = voxOf(p), kept = voxOf(p, clipUnderHat(p, r.hat));
          // остались ровно те, что не выше низа шляпы над ними
          expect(kept.length, name).toBe(all.filter((v) => v.y <= rimAt(r.hat, v.x, v.z) - 0.25).length);
          for (const v of kept) expect(v.y, name).toBeLessThanOrEqual(rimAt(r.hat, v.x, v.z) - 0.25);
          // срез закрыт: грань к убранному соседу открыта
          const keep = new Set(kept.map((v) => v.v.join()));
          const gone = new Set(all.filter((v) => !keep.has(v.v.join())).map((v) => v.v.join()));
          const dir = [[1, 0, 0], [-1, 0, 0], [0, 1, 0], [0, -1, 0], [0, 0, 1], [0, 0, -1]];
          for (const v of kept) dir.forEach((d, f) => gone.has([v.v[0] + d[0], v.v[1] + d[1], v.v[2] + d[2]].join()) && expect(v.mask & (1 << f), name).toBeTruthy());
        }
      }
    }
  });
  it('длинные волосы под шапкой: макушки нет, а пряди по бокам и сзади — из-под края (кадры docs/reports/hair-under-hat)', () => {
    const crown = sp.hair['hair-waves'].pieces.find((p) => p.hideUnderHat);
    const all = voxOf(crown).length;
    for (const [hat, lo, hi] of [['hat:beanie', 0.2, 0.8], ['hat:cap', 0.2, 0.8], ['hat:hood-black', 0.02, 0.5], ['hat:knight-helm', 0, 0.2]]) {
      const kept = voxOf(crown, clipUnderHat(crown, hatShape(models[hat]))).length / all;
      expect(kept, hat).toBeGreaterThanOrEqual(lo);
      expect(kept, hat).toBeLessThanOrEqual(hi);
    }
  });
  it('числа совпадают с модом (core/HeadFitTest)', () => {
    const b = hatShape(models['hat:beanie']);
    expect([b.cover, b.side, b.rest]).toEqual(PARITY.beanie);
    const crown = (h) => sp.hair[h].pieces.find((p) => p.hideUnderHat);
    expect(clipUnderHat(crown('hair-waves'), b).length / 5).toBe(PARITY.wavesBeanie);
    expect(clipUnderHat(crown('hair-frost'), hatShape(models['hat:hood-black'])).length / 5).toBe(PARITY.frostHood);
  });
  it('все причёски × все шляпы: обруч и шляпа сверху в сцене подняты над макушкой волос, шапка — на месте', () => {
    // правило — от причёски, а воксели Skin+ в замер не идут (меряем только шляпу)
    const lookFor = (hat, hair) => ({ ...lookOf({ slim: false, items: { hat }, models, cape: null, capeItem: null, skinplus: hair ? view(hair) : null, fx: false, pets: null, prop: null }), skinplus: null });
    const bare = new Map(hats.map((h) => [h.key, topOf(lookFor(h, null)).top]));
    for (const hair of Object.keys(sp.hair)) {
      const fit = hairFit(sp.hair[hair].pieces);
      for (const h of hats) {
        const t = topOf(lookFor(h, hair)).top, t0 = bare.get(h.key);
        if (hatWraps(models[h.key])) expect([hair, h.id, t]).toEqual([hair, h.id, t0]);
        // обруч: масштаб k вокруг центра макушки (0, −8, 0) и подъём на lift
        else expect(t, `${hair} × ${h.id}`).toBeCloseTo(-8 + fit.k * (t0 + 8) - fit.lift, 2);
      }
    }
  });
  it('сцена: причёска Мастерской убирает воксели Skin+; шапка — только то, что под ней; колпака нет', () => {
    const tiara = byKey.get('hat:tiara-amethyst'), cowboy = byKey.get('hat:cowboy'), beanie = byKey.get('hat:beanie'), long = byKey.get('hair:long-sunset');
    const L = (its) => lookOf({ slim: false, items: its, models, cape: null, capeItem: null, skinplus: view('hair-starmane'), fx: false, pets: null, prop: null });
    const vox = (look) => new Scene(look).B.color.n;
    const only = vox(L({})), withHair = vox(L({ hair: long })), hairAlone = vox(lookOf({ slim: false, items: { hair: long }, models, cape: null, capeItem: null, skinplus: null, fx: false, pets: null, prop: null }));
    expect(withHair).toBe(hairAlone); // от Skin+ на голове не осталось ни одного вокселя причёски
    expect(L({ hair: long }).hideHat).toBe(false);
    const alone = (it) => vox(lookOf({ slim: false, items: { hat: it }, models, cape: null, capeItem: null, skinplus: null, fx: false, pets: null, prop: null }));
    // шляпа сверху: причёска целиком, ни одного вокселя не спрятано
    expect(vox(L({ hat: cowboy })) - alone(cowboy)).toBe(only);
    // шапка: макушка под ней обрезана, остальное — на месте
    const bea = vox(L({ hat: beanie })) - alone(beanie);
    expect(bea).toBeLessThan(only);
    expect(bea).toBeGreaterThan(only / 3);
    for (const it of [cowboy, beanie, tiara]) expect(L({ hat: it }).hideHat).toBe(true); // второй слой скина не рисуется
  });
});
