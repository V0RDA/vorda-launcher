// @ts-nocheck — читает public с диска (node:fs)
// Вещи головы поверх причёски Skin+ (правка владельца 06.12): все причёски × все шляпы × ушки — по правилу headFit.ts,
// и сцена WebGL2 его выполняет (обруч поднят, макушка под сплошной шляпой не рисуется, причёска Мастерской вместо Skin+).
import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { buildItems } from './catalog';
import { FIT_K_MAX, hairFit, hatCovers, headRule, NO_RULE } from './headFit';
import { lookOf } from './gl/look';
import { Scene, newFrame } from './gl/scene';
import { apply } from './gl/mat';

const read = (p: string) => JSON.parse(readFileSync(new URL(p, import.meta.url), 'utf8'));
const items = buildItems(read('./catalog.json'), null, 0);
const models = read('../../../public/nexus/models.json');
const sp = read('../../../public/skinplus/catalog.json');
const byKey = new Map(items.map((i) => [i.key, i]));
const hats = items.filter((i) => i.slot === 'hat' && models[i.key]);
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
  it('шляпы делятся на сплошные и обручи (тиары, короны, венки — обручи; шапки и шлемы — сплошные)', () => {
    const band = hats.filter((h) => !hatCovers(models[h.key])).map((h) => h.id);
    for (const id of ['tiara-amethyst', 'tiara-gold', 'crown', 'halo', 'flowers-sakura', 'laurel-gold', 'dark-crown-void', 'flame-crown']) expect(band).toContain(id);
    for (const id of ['cowboy', 'beanie', 'tophat', 'wizard', 'knight-helm', 'hood-black', 'cap', 'santa']) expect(band).not.toContain(id);
    expect(hats.length - band.length).toBeGreaterThan(60);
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
  it('правило: причёска Мастерской → причёски Skin+ нет; сплошная шляпа → макушка под шляпой; обруч → на волосах', () => {
    const tiara = models['hat:tiara-amethyst'], cowboy = models['hat:cowboy'];
    expect(headRule(sp, view(null).sel, true, tiara)).toEqual(NO_RULE);
    for (const hair of Object.keys(sp.hair)) {
      const sel = view(hair).sel;
      expect(headRule(sp, sel, true, tiara)).toMatchObject({ hideHair: true, hatLayer: true });
      expect(headRule(sp, sel, false, cowboy)).toMatchObject({ hideHair: false, underHat: true, fit: null, hatLayer: true });
      expect(headRule(sp, sel, false, tiara)).toMatchObject({ hideHair: false, underHat: false, hatLayer: false });
      expect(headRule(sp, sel, false, tiara).fit).not.toBeNull();
    }
  });
  it('все причёски × все шляпы: обруч в сцене поднят над макушкой волос, сплошная шляпа — на месте', () => {
    // правило — от причёски, а воксели Skin+ в замер не идут (меряем только шляпу)
    const lookFor = (hat, hair) => ({ ...lookOf({ slim: false, items: { hat }, models, cape: null, capeItem: null, skinplus: hair ? view(hair) : null, fx: false, pets: null, prop: null }), skinplus: null });
    const bare = new Map(hats.map((h) => [h.key, topOf(lookFor(h, null)).top]));
    for (const hair of Object.keys(sp.hair)) {
      const fit = hairFit(sp.hair[hair].pieces);
      for (const h of hats) {
        const t = topOf(lookFor(h, hair)).top, t0 = bare.get(h.key);
        if (hatCovers(models[h.key])) expect([hair, h.id, t]).toEqual([hair, h.id, t0]);
        // обруч: масштаб k вокруг центра макушки (0, −8, 0) и подъём на lift
        else expect(t, `${hair} × ${h.id}`).toBeCloseTo(-8 + fit.k * (t0 + 8) - fit.lift, 2);
      }
    }
  });
  it('сцена: причёска Мастерской убирает воксели причёски Skin+, сплошная шляпа — макушку; второй слой скина возвращается', () => {
    const tiara = byKey.get('hat:tiara-amethyst'), cowboy = byKey.get('hat:cowboy'), long = byKey.get('hair:long-sunset');
    const L = (its) => lookOf({ slim: false, items: its, models, cape: null, capeItem: null, skinplus: view('hair-starmane'), fx: false, pets: null, prop: null });
    const vox = (look) => new Scene(look).B.color.n;
    const only = vox(L({})), withHair = vox(L({ hair: long })), hairAlone = vox(lookOf({ slim: false, items: { hair: long }, models, cape: null, capeItem: null, skinplus: null, fx: false, pets: null, prop: null }));
    expect(withHair).toBe(hairAlone); // от Skin+ на голове не осталось ни одного вокселя причёски
    expect(L({ hair: long }).hideHat).toBe(false);
    const cow = vox(L({ hat: cowboy })), cowAlone = vox(lookOf({ slim: false, items: { hat: cowboy }, models, cape: null, capeItem: null, skinplus: null, fx: false, pets: null, prop: null }));
    expect(cow - cowAlone).toBeLessThan(only); // макушка (hideUnderHat) не рисуется, грива сзади — да
    expect(cow - cowAlone).toBeGreaterThan(0);
    expect(L({ hat: cowboy }).hideHat).toBe(false);
    expect(L({ hat: tiara }).hideHat).toBe(true);
  });
});
