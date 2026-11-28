// Мастерская: каталог, состояния карточек, образ (правила старой Мастерской), файл для мода, ворды, хореография.
import { describe, expect, it } from 'vitest';
import catalog from './catalog.json';
import { buildItems, stateOf, visible, plural, vords, MOVE_PRICE, TABS, type CatalogFile, type Filter, type WItem } from './catalog';
import { DEFAULT_LOOK, conflictOf, keysOf, missing, modLook, normalizeLook, onlyOwned, ownedFile, wear } from './look';
import { bonusFor, canPay, nextBonus, payWay, perMonth, pollDelay, shortfall, validAmount } from './pay';
import { familyOf, FAMILIES } from './dances';
import { capeExtras, hatBoxes, petBoxes, wingShape, withRarity } from './accessories';
import { capeStyle, skinRects, PRESET_SKINS } from './texture';
import { DEFAULT_PRICES } from '../bridge/shop-tauri';

const file = catalog as unknown as CatalogFile;
const showcase = { shop: true, balance: { vords: 100 }, equipped: {}, items: [{ key: 'wings:shop-rainbow-wings', price: 40, owned: true }, { key: 'cape:shop-starfall', price: 30, owned: false }] };
const items = buildItems(file, showcase, 60);
const by = new Map(items.map((i) => [i.key, i]));
const f = (p: Partial<Filter>): Filter => ({ tab: 'shop', sub: null, q: '', sort: 'order', only: 'all', ...p });

describe('каталог', () => {
  it('перенесён целиком: все разделы старой Мастерской и платная витрина', () => {
    expect(items.length).toBeGreaterThan(850);
    for (const s of ['skin', 'hat', 'hair', 'face', 'ears', 'body', 'cape', 'wings', 'pet', 'aura', 'emote', 'scene']) expect(items.some((i) => i.slot === s)).toBe(true);
    expect(items.filter((i) => i.source === 'shop').length).toBeGreaterThanOrEqual(35);
    expect(new Set(items.map((i) => i.key)).size).toBe(items.length);
  });
  it('владение: бесплатное — всегда, витрина — по сайту, «Костёр» — по рекорду', () => {
    expect(by.get('hat:wizard')?.owned).toBe(true);
    expect(by.get('wings:shop-rainbow-wings')?.owned).toBe(true);
    expect(by.get('cape:shop-starfall')?.owned).toBe(false);
    expect(by.get('cape:streak-ember')?.owned).toBe(true); // 50 дней ≤ 60
    expect(by.get('wings:streak-phoenix')?.owned).toBe(false); // 200 дней
  });
  it('цена — с сайта; новые движения Nexus без витрины — «Скоро»', () => {
    expect(by.get('cape:shop-starfall')?.price).toBe(30);
    const soon = items.find((i) => i.soon);
    expect(soon?.slot).toBe('emote');
    expect(stateOf(soon!, new Set(), new Set(), true)).toBe('soon');
  });
  it('состояния карточки', () => {
    const star = by.get('cape:shop-starfall')!;
    expect(stateOf(star, new Set(), new Set(), true)).toBe('buy');
    expect(stateOf(star, new Set(), new Set(), false)).toBe('closed');
    expect(stateOf(star, new Set(), new Set([star.key]), true)).toBe('trying');
    const w = by.get('wings:shop-rainbow-wings')!;
    expect(stateOf(w, new Set([w.key]), new Set([w.key]), true)).toBe('worn');
    expect(stateOf(by.get('cape:friends-campfire-banner')!, new Set(), new Set(), true)).toBe('reward');
    expect(stateOf(by.get('wings:streak-phoenix')!, new Set(), new Set(), true)).toBe('streak');
  });
  it('фильтры: витрина без бесплатного, раздел, подраздел, поиск, «Моё», избранное', () => {
    expect(visible(items, f({}), new Set(), new Set()).every((i) => i.source !== 'free')).toBe(true);
    const dances = visible(items, f({ tab: 'dance' }), new Set(), new Set());
    expect(dances.length).toBeGreaterThan(100);
    expect(dances.every((i) => i.kind === 'dance')).toBe(true);
    expect(visible(items, f({ tab: 'head', sub: 'ears' }), new Set(), new Set()).every((i) => i.slot === 'ears')).toBe(true);
    expect(visible(items, f({ tab: 'wings', q: 'феникс' }), new Set(), new Set()).length).toBeGreaterThan(0);
    expect(visible(items, f({ tab: 'mine' }), new Set(), new Set()).map((i) => i.key)).toContain('wings:shop-rainbow-wings');
    expect(visible(items, f({ tab: 'cape', only: 'fav' }), new Set(['cape:aurora']), new Set()).map((i) => i.key)).toEqual(['cape:aurora']);
    const shop = visible(items, f({}), new Set(), new Set());
    expect(shop[0].slot).not.toBe('emote'); // сначала то, что видно на персонаже
  });
  it('склонения', () => {
    expect(vords(1)).toBe('1 ворд');
    expect(vords(3)).toBe('3 ворда');
    expect(vords(11)).toBe('11 вордов');
    expect(plural(22, ['день', 'дня', 'дней'])).toBe('дня');
  });
});

describe('образ', () => {
  const it2 = (k: string) => by.get(k) as WItem;
  it('плащ и крылья вместе не носятся; второй клик снимает', () => {
    let r = wear(DEFAULT_LOOK, it2('cape:aurora'));
    expect(r.look.cape).toBe('aurora');
    r = wear(r.look, it2('wings:angel'));
    expect(r.look.wings).toBe('angel');
    expect(r.look.cape).toBe('none');
    expect(r.removed).toEqual([{ slot: 'cape', why: 'Плащ и крылья вместе не носятся.' }]);
    r = wear(r.look, it2('wings:angel'));
    expect(r.look.wings).toBe('none');
    expect(r.off).toBe(true);
  });
  it('примерка: чужое видно в missing, «Снять примерку» оставляет только своё', () => {
    const look = wear(wear(DEFAULT_LOOK, it2('hat:wizard')).look, it2('cape:shop-starfall')).look;
    expect(missing(look, by).map((i) => i.key)).toEqual(['cape:shop-starfall']);
    const clean = onlyOwned(look, (k) => by.get(k)?.owned ?? false);
    expect(clean.cape).toBe('none');
    expect(clean.hat).toBe('wizard');
    expect(keysOf(clean).has('hat:wizard')).toBe(true);
  });
  it('испорченный или чужой образ не принимается, неизвестные вещи снимаются', () => {
    const exists = (k: string) => by.has(k);
    expect(normalizeLook({ version: 3 }, exists)).toBeNull();
    expect(normalizeLook({ version: 2, skin: 'nope' }, exists)).toBeNull();
    expect(normalizeLook({ version: 2, skin: 'custom', customSkin: 'data:image/svg+xml;base64,AAA' }, exists)).toBeNull();
    const n = normalizeLook({ version: 2, skin: 'knight', hat: 'deleted-hat', wings: 'angel', emote: 'Wave' }, exists);
    expect(n?.hat).toBe('none');
    expect(n?.wings).toBe('angel');
    expect(n?.emote).toBe('Wave');
  });
  it('файл для мода: старые значения напрямую, остальное в extended; пресет-скин уходит PNG', () => {
    const look = { ...DEFAULT_LOOK, skin: 'knight', hat: 'wizard', wings: 'angel', emote: 'Dance' };
    const png = 'data:image/png;base64,AAAA';
    const m = modLook(look, png);
    expect(m).toMatchObject({ version: 1, hat: 'wizard', cape: 'none', emote: 'Dance', skin: 'custom', customSkin: png });
    expect(m.extended.wings).toBe('angel');
    expect(modLook({ ...look, skin: 'sakura' }, png).skin).toBe('sakura');
  });
  it('vorda-owned.json: только купленные движения и VORDA+', () => {
    const own = ownedFile(buildItems(file, { ...showcase, items: [{ key: 'emote:champion', price: 60, owned: true }] }, 0), { active: true, endsAt: '2026-12-31T00:00:00Z' });
    expect(own.moves).toEqual(['champion']);
    expect(own.plus).toEqual({ active: true, until: '2026-12-31T00:00:00Z' });
    expect(ownedFile(items, { active: false, endsAt: null })).not.toHaveProperty('plus');
    expect(ownedFile(items, { active: true, endsAt: null, nick: 'copper' }).plus).toEqual({ active: true, nick: 'copper' });
    expect(ownedFile(items, { active: true, endsAt: null, nick: 'neon-red' }).plus).toEqual({ active: true }); // не из палитры — ядро отвергло бы
  });
});

describe('ворды', () => {
  it('«Карта или СБП» — один пункт: на сайт уходит card (форма Getplatinum с картой и СБП), крипта — только если сайт её включил', () => {
    expect(payWay('card', { crypto: true })).toBe('card');
    expect(payWay('sbp', { crypto: true })).toBe('card');
    expect(payWay('crypto', { crypto: true })).toBe('crypto');
    expect(payWay('crypto', { crypto: false })).toBe('card');
    expect(payWay('crypto', undefined)).toBe('card');
  });
  const p = DEFAULT_PRICES;
  it('бонус за пополнение по ступеням и подсказка до следующей', () => {
    expect(bonusFor(300, p)).toBe(0);
    expect(bonusFor(500, p)).toBe(25);
    expect(bonusFor(1000, p)).toBe(100);
    expect(bonusFor(3000, p)).toBe(450);
    expect(nextBonus(300, p)).toEqual({ need: 200, pct: 5 });
    expect(nextBonus(5000, p)).toBeNull();
  });
  it('сумма пополнения', () => {
    expect(validAmount(49, p)).toMatch(/Минимум/);
    expect(validAmount(10001, p)).toMatch(/Максимум/);
    expect(validAmount(100.5, p)).toMatch(/целое/);
    expect(validAmount(100, p)).toBeNull();
  });
  it('бонусными — не больше половины покупки', () => {
    expect(canPay(40, 20, 40, 50)).toBe(true);
    expect(canPay(40, 10, 100, 50)).toBe(false);
    expect(shortfall(40, 10, 100, 50, 50)).toBe(50); // не хватает 10, но меньше минимума не пополнить
    expect(shortfall(40, 40, 0, 50, 50)).toBe(0);
  });
  it('опрос платежа: чаще в начале, стоп через 10 минут', () => {
    expect(pollDelay(0)).toBe(3000);
    expect(pollDelay(60_000)).toBe(4000);
    expect(pollDelay(11 * 60_000)).toBeNull();
  });
  it('VORDA+: цена месяца и выгода срока', () => {
    expect(perMonth([1, 399], 399)).toEqual({ month: 399, save: 0 });
    expect(perMonth([12, 3499], 399)).toEqual({ month: 292, save: 27 });
  });
});

describe('превью на персонаже', () => {
  it('у каждого движения каталога есть хореография', () => {
    for (const i of items.filter((x) => x.slot === 'emote')) expect(FAMILIES).toContain(familyOf(i.id, i.sub));
    expect(familyOf('Wave')).toBe('wave');
    expect(familyOf('pixel-shuffle')).toBe('shuffle');
    expect(familyOf('blade-flurry')).toBe('slash');
    expect(familyOf('mystery', 'funny')).toBe('flail');
  });
  it('вещи из кубиков: шляпа над головой, у питомца есть глаза, крылья по форме', () => {
    const hat = hatBoxes('wizard', 'indigo');
    expect(Math.min(...hat.map((b) => b.y))).toBeLessThan(-8); // выше макушки
    expect(petBoxes('fox', 'fox', false).some((b) => b.c === '#16141a')).toBe(true);
    expect(wingShape('bat', 'membrane')).toBe('membrane');
    expect(wingShape('butterfly', 'insect')).toBe('insect');
  });
  it('скины-пресеты: развёртка в пределах 64×64; плащи — узор по модели', () => {
    for (const s of PRESET_SKINS) for (const [x, y, w, h] of skinRects(s)) expect(x >= 0 && y >= 0 && x + w <= 64 && y + h <= 64).toBe(true);
    expect(capeStyle('creeper')).toBe('glyph');
    expect(capeStyle('galaxy')).toBe('stars');
    expect(capeStyle('rainbow')).toBe('rainbow');
  });
});

describe('бриф владельца: совместимость, редкость конструкцией, реальные и оригинальные танцы', () => {
  const W = (k: string) => by.get(k) as WItem;
  it('шлем снимает причёску и уши, с причиной; ранец мешает плащу', () => {
    const helmet = items.find((i) => i.slot === 'hat' && i.m === 'viking')!;
    const hair = items.find((i) => i.slot === 'hair')!;
    let r = wear(wear(DEFAULT_LOOK, hair).look, helmet, (k) => by.get(k));
    expect(r.look.hair).toBe('none');
    expect(r.removed[0]).toMatchObject({ slot: 'hair', why: expect.stringMatching(/Шлем/) });
    r = wear(r.look, hair, (k) => by.get(k));
    expect(r.look.hat).toBe('none'); // симметрично
    const pack = items.find((i) => i.slot === 'body' && i.m === 'backpack')!;
    r = wear(wear(DEFAULT_LOOK, W('cape:aurora')).look, pack, (k) => by.get(k));
    expect(r.look.cape).toBe('none');
    expect(conflictOf(W('hat:wizard'), hair)).toBeNull();
  });
  it('редкость читается по форме: у легендарной вещи больше конструктивных частей, чем у обычной', () => {
    const base = hatBoxes('crown', 'gold');
    const sizes = ['common', 'uncommon', 'rare', 'epic', 'legendary'].map((r) => withRarity(base, r, 'gold').length);
    for (let k = 1; k < sizes.length; k++) expect(sizes[k]).toBeGreaterThan(sizes[k - 1]);
    expect(withRarity(base, 'legendary', 'gold').some((b) => b.cls === 'float')).toBe(true);
    expect(withRarity(base, 'common', 'gold')).toEqual(base);
    expect(capeExtras('legendary', 'gold', 'royal').length).toBeGreaterThan(capeExtras('uncommon', 'gold', 'royal').length);
  });
  it('все танцы продаются (решение владельца 20.11), в том числе по реальным референсам; цена — по редкости', () => {
    const rows = [
      ['emote', 'tt-1', 'Волна плечами', 'rare', 'street', '', '', { k: 'dance', src: 'shop', price: 20, origin: 'real' }],
      ['emote', 'tt-2', 'Шаг назад', 'epic', 'street', '', '', { k: 'dance', origin: 'real', noShop: true }],
    ];
    const [a, b] = buildItems({ ...file, rows } as unknown as CatalogFile, { ...showcase, items: [{ key: 'emote:tt-1', price: 20, owned: false }] }, 0);
    expect(a.price).toBe(20);
    expect(stateOf(a, new Set(), new Set(), true)).toBe('buy');
    expect(a.origin).toBe('real'); // в данных остаётся для учёта
    expect(b.price).toBe(MOVE_PRICE.epic); // цены нет — по шкале редкостей
    expect(stateOf(b, new Set(), new Set(), true)).toBe('soon'); // пока сайт не выставил на витрину
    expect(TABS.find((t) => t.id === 'dance')!.subs!.some(([id]) => id.startsWith('o:'))).toBe(false); // витрина не подчёркивает
  });
});

describe('VORDA Skin+ в образе', () => {
  const sp = { v: 1, look: 'ranger', body: 'athletic', hair: 'braids', acc: ['scarf'], colors: { hair: '#6b4430' } };
  it('образ хранит выбор Skin+, но в vorda-wardrobe.json его нет: extended — только строки (моды 1.0–1.4.2)', () => {
    const look = normalizeLook({ ...DEFAULT_LOOK, skin: 'custom', customSkin: 'data:image/png;base64,AAAA', skinPlus: sp }, (k) => by.has(k))!;
    expect(look.skinPlus).toEqual(sp);
    expect(modLook(look).extended).not.toHaveProperty('skinPlus');
    expect(Object.values(modLook(look).extended).every((v) => typeof v === 'string')).toBe(true);
  });
  it('испорченный выбор не принимается, классический скин снимает Skin+', () => {
    const bad = normalizeLook({ ...DEFAULT_LOOK, skin: 'custom', customSkin: 'data:image/png;base64,AAAA', skinPlus: { v: 1, body: '<script>' } }, (k) => by.has(k))!;
    expect(bad.skinPlus).toBeUndefined();
    const worn = wear({ ...DEFAULT_LOOK, skin: 'custom', skinPlus: sp }, { slot: 'skin', id: 'knight' }).look;
    expect(worn.skinPlus).toBeUndefined();
    expect(modLook(worn).extended).not.toHaveProperty('skinPlus');
  });
});

describe('раздел «Фон» убран (27.11)', () => {
  it('вкладки нет, фоны не попадают ни в витрину, ни в «Моё», но остаются вещами аккаунта', () => {
    expect(TABS.some((t) => t.id === 'scene')).toBe(false);
    const items = buildItems(file, null, 0);
    expect(items.some((i) => i.slot === 'scene')).toBe(true);
    for (const tab of ['shop', 'mine'] as const) {
      const f: Filter = { tab, sub: null, q: '', sort: 'order', only: 'all' };
      expect(visible(items, f, new Set(), new Set()).some((i) => i.slot === 'scene')).toBe(false);
    }
  });
});

describe('новые движения не продаются до проверки в игре (27.11)', () => {
  it('review — «скоро» даже если сайт отдал цену', () => {
    const rows = file.rows.filter((r) => (r[7] as Record<string, unknown> | undefined)?.review);
    expect(rows.length).toBeGreaterThanOrEqual(5);
    const showcase = { shop: true, balance: { vords: 999 }, items: rows.map((r) => ({ key: `emote:${r[1]}`, price: 40, owned: false })), equipped: {} };
    for (const i of buildItems(file, showcase, 0).filter((x) => rows.some((r) => r[1] === x.id))) {
      expect(i.soon, i.id).toBe(true);
      expect(stateOf(i, new Set(), new Set(), true)).toBe('soon');
    }
  });
});
