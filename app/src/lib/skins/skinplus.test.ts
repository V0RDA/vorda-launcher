// @ts-nocheck — тест читает каталог с диска (node:fs), как r2-content.test.ts
import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { layerTree, shapeBoxes } from './layer';
import { blink, budget, EMPTY, faceFrame, fromLook, items, keyOf, priceOf, recolorSkin, shade, texAt, toBuy, toWire, validIds, withPlus, type Catalog, type Selection } from './skinplus';

const cat = JSON.parse(readFileSync(new URL('../../../public/skinplus/catalog.json', import.meta.url), 'utf8')) as Catalog;

describe('каталог Skin+ в лаунчере', () => {
  it('та же коллекция, что в моде: 10–15 причёсок, 10–20 образов, три тела', () => {
    expect(Object.keys(cat.hair).length).toBeGreaterThanOrEqual(10);
    expect(Object.keys(cat.hair).length).toBeLessThanOrEqual(15);
    expect(Object.keys(cat.looks).length).toBeGreaterThanOrEqual(10);
    expect(Object.keys(cat.looks).length).toBeLessThanOrEqual(20);
    expect(Object.keys(cat.bodies)).toEqual(['base', 'athletic', 'soft']);
  });
  it('цены — по шкале Мастерской (0, 10, 20, 40, 60, 80), ключи как на сайте', () => {
    const scale = new Set([0, 10, 20, 40, 60, 80]);
    for (const d of [...Object.values(cat.hair), ...Object.values(cat.acc), ...Object.values(cat.faces)]) expect(scale.has(d.price)).toBe(true);
    for (const l of Object.values(cat.looks)) expect(l.price % 5 === 0 && l.price <= 80).toBe(true);
    const list = items(cat);
    expect(list.every((i) => /^skin:plus-[a-z0-9-]+$/.test(i.key) && i.slot === 'skin')).toBe(true);
    expect(list.filter((i) => i.sub === 'look').length).toBe(Object.keys(cat.looks).length);
  });
  it('каждый образ укладывается в пределы формата', () => {
    for (const id of Object.keys(cat.looks)) expect(budget(cat, fromLook(cat, id)).ok).toBe(true);
    expect(budget(cat, { ...EMPTY, hair: 'hair-starmane', acc: Object.keys(cat.acc) }).ok).toBe(false);
  });
});

describe('Skin+ входит в VORDA+', () => {
  it('с подпиской покупать нечего, без неё — по-старому', () => {
    const look = Object.entries(cat.looks).find(([, l]) => l.price > 0)![0];
    const sel = fromLook(cat, look);
    const none = new Set<string>();
    expect(toBuy(cat, sel, withPlus(none, cat, false))).toEqual([keyOf(look)]);
    expect(toBuy(cat, sel, withPlus(none, cat, true))).toEqual([]);
    expect(withPlus(none, cat, true).size).toBe(items(cat).length);
    expect(withPlus(none, null, true)).toBe(none);
  });
});

describe('выбор и сеть: только id', () => {
  it('правила как у SkinPlus.validIds в моде', () => {
    expect(validIds({ v: 1, look: 'look-north', hair: 'hair-bob', expr: 'smile', acc: ['acc-scarf'], colors: { hair: '#aa3300' } })).toBe(true);
    for (const bad of [{ hair: 'hair-bob' }, { v: 2 }, { v: 1, chunk: {} }, { v: 1, hair: '../x' }, { v: 1, hair: 'HAIR' }, { v: 1, acc: ['a', 'b', 'c', 'd', 'e'] }, { v: 1, colors: { hair: 'red' } }, { v: 1, colors: { lips: '#ff0000' } }, { v: 1, hair: 'a'.repeat(41) }, [1], null])
      expect(validIds(bad)).toBe(false);
  });
  it('выбор образа уходит в гардероб коротким и проходит проверку', () => {
    for (const id of Object.keys(cat.looks)) {
      const w = toWire(fromLook(cat, id));
      expect(validIds(w)).toBe(true);
      expect(JSON.stringify(w).length).toBeLessThan(400);
    }
    expect(toWire(EMPTY)).toEqual({ v: 1, body: 'base' });
  });
  it('что купить: образ целиком, а после правки — только платные части', () => {
    const sel = fromLook(cat, 'look-north');
    expect(toBuy(cat, sel, new Set())).toEqual([keyOf('look-north')]);
    expect(toBuy(cat, sel, new Set([keyOf('look-north')]))).toEqual([]);
    const edited: Selection = { ...sel, look: undefined, hair: 'hair-starmane' };
    // купленный образ открывает свои части; новая причёска — отдельно
    expect(toBuy(cat, edited, new Set([keyOf('look-north')]))).toEqual([keyOf('hair-starmane')]);
    expect(priceOf(cat, [keyOf('hair-starmane')])).toBe(cat.hair['hair-starmane'].price);
    // бесплатное не покупается
    expect(toBuy(cat, { ...EMPTY, hair: 'hair-crop', face: 'face-bright' }, new Set())).toEqual([]);
  });
});

describe('те же формулы, что в моде', () => {
  it('shade: темнее умножением, светлее с уходом в белый', () => {
    expect(shade(0x6b4430, 1)).toBe(0x6b4430);
    expect(shade(0x6b4430, 0.5)).toBe(0x362218);
    expect(shade(0x000000, 2)).toBe(0x404040);
  });
  it('texAt: перёд груди и лицо на развёртке 64×64', () => {
    expect(texAt('chest', false, 4, -4, -6, -2).map((v) => Math.round(v))).toEqual([20, 20]);
    expect(texAt('chest', false, 4, 4, 0, -2).map((v) => Math.round(v))).toEqual([28, 26]);
    expect(texAt('head', false, 4, -4, -8, -4).map((v) => Math.round(v))).toEqual([8, 8]);
  });
  it('моргание по таймеру: глаза закрыты 1–6 % времени и не реже раза в 8 с', () => {
    let closed = 0, n = 0, run = 0, longest = 0;
    for (let t = 0; t < 120000; t += 10, n++) {
      const ph = blink(42, t);
      if (ph === 2) closed++;
      run = ph === 0 ? run + 10 : 0;
      longest = Math.max(longest, run);
    }
    expect(closed / n).toBeGreaterThan(0.01);
    expect(closed / n).toBeLessThan(0.06);
    expect(longest).toBeLessThan(8000);
  });
  it('кадр лица 16×16: полоса глаз непрозрачна, веко — тоном кожи', () => {
    for (const f of Object.values(cat.faces)) {
      const shut = faceFrame(f, 'neutral', 2, {}, 0x112233);
      expect(shut.length).toBe(16 * 16 * 4);
      for (const x of [3, 4, 11, 12]) expect(shut[(7 * 16 + x) * 4 + 3]).toBe(255);
      let tone = false;
      for (let i = 0; i < shut.length; i += 4) tone ||= shut[i] === 0x11 && shut[i + 1] === 0x22 && shut[i + 2] === 0x33;
      expect(tone).toBe(true);
    }
  });
});

describe('слой на манекене', () => {
  it('сегменты кос вложены в родителя, у висящих частей есть раскачка', () => {
    const sel = { ...EMPTY, hair: 'hair-braids' };
    const head = layerTree(cat, sel, 'head', 10, {});
    expect(head.length).toBe(3); // шапка и два корня кос
    const braid = head.find((n) => n.key.includes('braid1R'))!;
    expect(braid.sway).not.toBeNull();
    expect(braid.kids[0].kids[0].key).toContain('braid3R');
    expect(head[0].planes.length).toBeGreaterThan(5);
    expect(head[0].planes.length).toBe(head[0].sheet.planes.length);
    expect(layerTree(cat, sel, 'chest', 10, {})).toEqual([]);
  });
  it('аксессуары — в своей точке крепления, перекраска акцента меняет цвет', () => {
    const sel = { ...EMPTY, acc: ['acc-scarf', 'acc-pauldron'] };
    expect(layerTree(cat, sel, 'chest', 10, {}).map((n) => n.key)).toEqual(['chest/wrap', 'chest/tail1']);
    expect(layerTree(cat, sel, 'armR', 10, {}).length).toBe(1);
    const a = layerTree(cat, sel, 'chest', 10, {})[0].sheet, b = layerTree(cat, sel, 'chest', 10, { accent: '#00ff00' })[0].sheet;
    expect(a.planes).toEqual(b.planes); // геометрия та же
    expect(a.px).not.toEqual(b.px); // цвет — другой
    // без перекраски — тот же атлас из кэша, не пересобирается
    expect(layerTree(cat, sel, 'chest', 10, {})[0].sheet).toBe(a);
  });
  it('форма тела: рельеф атлета на груди; талия «Изящного» на манекене не рисуется', () => {
    expect(shapeBoxes(cat, { ...EMPTY, body: 'athletic' }, 'chest', 10, false).length).toBe(6 * cat.bodies.athletic.pieces.filter((p) => p.bone === 'chest' || p.bone === 'belly').length);
    const soft = shapeBoxes(cat, { ...EMPTY, body: 'soft' }, 'chest', 10, true);
    expect(soft.length).toBe(6 * cat.bodies.soft.pieces.filter((p) => p.bone === 'chest').length);
    expect(shapeBoxes(cat, EMPTY, 'chest', 10, false)).toEqual([]);
  });
});

describe('цвет кожи в конструкторе (27.11)', () => {
  it('перекрашивает кожу всего скина со светотенью, одежду и глаза не трогает', () => {
    const px = (r: number, g: number, b: number) => [r, g, b, 255];
    const data = Uint8ClampedArray.from([...px(220, 170, 140), ...px(180, 139, 115), ...px(40, 80, 200), ...px(250, 250, 250), ...px(0, 0, 0)]);
    const n = recolorSkin(data, (220 << 16) | (170 << 8) | 140, 0x5a3624);
    expect(n).toBe(2); // светлая и тёмная кожа
    expect(Array.from(data.slice(0, 3))).not.toEqual([220, 170, 140]);
    expect(data[0]).toBeGreaterThan(data[4]); // тень осталась тенью
    expect(Array.from(data.slice(8, 11))).toEqual([40, 80, 200]); // синяя рубашка
    expect(Array.from(data.slice(12, 15))).toEqual([250, 250, 250]); // белки глаз
  });
});
