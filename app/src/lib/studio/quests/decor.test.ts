import { describe, expect, it } from 'vitest';
import { argb, bgValue, cssColor, parseBg, scatter, withAlpha, badgeSpot, rgbOf, imageBox, newImage, isDeco, PRESETS } from './decor';
import { checkBook } from './logic';
import { checkPng, pngSize } from './picture';
import { SPRITES, TILES, badge, filled, png, versionOf } from './pixel';
import type { Book, Quest } from './types';

/** Разобрать PNG этого кодировщика: заголовок, CRC кусков и пиксели из «stored»-блоков. */
function decode(b: Uint8Array): { w: number; h: number; px: Uint8Array } {
  const dv = new DataView(b.buffer, b.byteOffset, b.byteLength);
  expect([...b.slice(0, 8)]).toEqual([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]);
  let o = 8;
  let w = 0;
  let h = 0;
  let idat = new Uint8Array();
  const crcT = Array.from({ length: 256 }, (_, n) => {
    let c = n;
    for (let k = 0; k < 8; k++) c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1;
    return c >>> 0;
  });
  while (o < b.length) {
    const len = dv.getUint32(o);
    const type = String.fromCharCode(...b.slice(o + 4, o + 8));
    const body = b.slice(o + 8, o + 8 + len);
    let c = 0xffffffff;
    for (const x of b.slice(o + 4, o + 8 + len)) c = crcT[(c ^ x) & 0xff] ^ (c >>> 8);
    expect((c ^ 0xffffffff) >>> 0, `CRC ${type}`).toBe(dv.getUint32(o + 8 + len));
    if (type === 'IHDR') {
      w = dv.getUint32(o + 8);
      h = dv.getUint32(o + 12);
    }
    if (type === 'IDAT') idat = body;
    o += 12 + len;
  }
  // zlib: 2 байта заголовка, блоки stored: [final][len lo][len hi][~len][~len] данные
  const raw: number[] = [];
  let p = 2;
  for (;;) {
    const fin = idat[p];
    const len = idat[p + 1] | (idat[p + 2] << 8);
    expect(len ^ 0xffff).toBe(idat[p + 3] | (idat[p + 4] << 8));
    raw.push(...idat.slice(p + 5, p + 5 + len));
    p += 5 + len;
    if (fin & 1) break;
  }
  const px = new Uint8Array(w * h * 4);
  for (let y = 0; y < h; y++) {
    expect(raw[y * (w * 4 + 1)]).toBe(0);
    px.set(raw.slice(y * (w * 4 + 1) + 1, (y + 1) * (w * 4 + 1)), y * w * 4);
  }
  return { w, h, px };
}

describe('пиксель-арт Студии', () => {
  it('PNG собирается правильно и картинка не пустая', () => {
    for (const s of SPRITES) {
      const bmp = s.draw();
      const d = decode(png(bmp));
      expect([d.w, d.h], s.id).toEqual([bmp.w, bmp.h]);
      expect(d.px).toEqual(bmp.px);
      expect(filled(bmp), s.id).toBeGreaterThan(8);
      expect(checkPng(png(bmp), 'image'), s.id).toBe('');
    }
    for (const t of TILES) {
      const bmp = t.draw();
      expect(filled(bmp)).toBe(32 * 32);
      expect(checkPng(png(bmp), 'tile')).toBe('');
    }
  });

  it('одна и та же картинка — те же байты (одно имя файла в сборке)', () => {
    expect(png(SPRITES[0].draw())).toEqual(png(SPRITES[0].draw()));
    expect(png(TILES[0].draw())).toEqual(png(TILES[0].draw()));
  });

  it('плашка версии', () => {
    expect(versionOf('&dEdenium 1.4')).toBe('1.4');
    expect(versionOf('Сборка 2.10.3 beta')).toBe('2.10.3');
    expect(versionOf('Без версии')).toBe('');
    const b = badge('v1.4');
    expect(b.h).toBe(11);
    expect(b.w).toBeGreaterThanOrEqual(16);
    expect(checkPng(png(b), 'image')).toBe('');
    expect(checkPng(png(b), 'icon')).toContain('квадратной');
  });
});

describe('оформление', () => {
  it('цвета темы FTB', () => {
    expect(argb('#B4CCA3A3')).toEqual({ a: 0xb4, r: 0xcc, g: 0xa3, b: 0xa3 });
    expect(argb('#64DC64')).toEqual({ r: 0x64, g: 0xdc, b: 0x64, a: 255 });
    expect(argb('red')).toBeNull();
    expect(cssColor('#80FF0000')).toBe('rgba(255,0,0,0.502)');
    expect(withAlpha('#ffc44d', 0xc8)).toBe('#C8FFC44D');
    expect(rgbOf('#C8FFC44D')).toBe('#ffc44d');
  });

  it('фон: разбор и сборка', () => {
    const bg = parseBg('ftblibrary:textures/gui/background_squares.png; color=#DCFFFFFF; tile_size=64');
    expect(bg).toEqual({ texture: 'ftblibrary:textures/gui/background_squares.png', color: '#DCFFFFFF', tile: 64 });
    expect(bgValue(bg)).toBe('ftblibrary:textures/gui/background_squares.png; color=#DCFFFFFF; tile_size=64');
  });

  it('украшения — рядом с квестами, не на них и не друг на друге, всегда одинаково', () => {
    const qs = [
      { x: 0, y: 0, size: 1 },
      { x: 2, y: 0, size: 1.5 },
      { x: 4, y: 1, size: 1 },
    ] as Quest[];
    const a = scatter(qs, 6, 'ch1');
    expect(a.length).toBe(6);
    expect(scatter(qs, 6, 'ch1')).toEqual(a);
    for (const s of a) {
      expect(qs.every((q) => Math.hypot(q.x - s.x, q.y - s.y) >= (q.size * 0.5 + s.size * 0.5) * 1.05 - 1e-9)).toBe(true);
      expect(qs.some((q) => Math.hypot(q.x - s.x, q.y - s.y) < q.size * 0.5 + 1.2)).toBe(true);
    }
    for (let i = 0; i < a.length; i++) for (let j = i + 1; j < a.length; j++) expect(Math.hypot(a[i].x - a[j].x, a[i].y - a[j].y)).toBeGreaterThanOrEqual((a[i].size + a[j].size) * 0.55 - 1e-9);
    expect(scatter([], 5, 'x')).toEqual([]);
    expect(badgeSpot(qs)).toEqual({ x: 0.5, y: -1.6 });
  });

  it('картинка: угол и центр, метка набора', () => {
    const im = newImage('vorda_studio:textures/studio/deco_spark_gold_1a2b3c4d.png', 2, 3, 2, 1);
    expect(imageBox(im)).toEqual({ cx: 2, cy: 3, hw: 1, hh: 0.5 });
    expect(imageBox({ ...im, corner: true })).toEqual({ cx: 3, cy: 3.5, hw: 1, hh: 0.5 });
    expect(isDeco(im)).toBe(true);
    expect(isDeco({ ...im, image: 'minecraft:item/wheat' })).toBe(false);
    for (const p of PRESETS) for (const c of [p.lineDone, p.lineTodo, p.outline]) expect(argb(c), p.id).not.toBeNull();
  });

  it('PNG по видам: иконка квадратная, картинка главы любая', () => {
    const fake = (w: number, h: number) => {
      const b = new Uint8Array(33);
      b.set([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0, 0, 0, 13, 73, 72, 68, 82]);
      new DataView(b.buffer).setUint32(16, w);
      new DataView(b.buffer).setUint32(20, h);
      return b;
    };
    expect(pngSize(fake(256, 64))).toEqual([256, 64]);
    expect(checkPng(fake(256, 64), 'image')).toBe('');
    expect(checkPng(fake(1024, 32), 'image')).toContain('вытянутая');
    expect(checkPng(fake(256, 64), 'icon')).toContain('квадратной');
    expect(checkPng(fake(64, 64), 'tile')).toBe('');
  });
});

describe('проверка книги: предмета нет в сборке', () => {
  const q = (id: string, item: string): Quest => ({
    id,
    x: 0,
    y: 0,
    size: 1,
    shape: '',
    title: 'Навес',
    subtitle: '',
    description: [],
    deps: [],
    icon: null,
    optional: false,
    hideLines: false,
    tasks: [{ id: id + '1', type: 'item', item: { id: item, count: 1 }, count: 1, target: '', title: '' }],
    rewards: [{ id: id + '2', type: 'xp', item: null, count: 10, command: '', table: '', title: '' }],
  });
  const book = {
    chapters: [{ id: 'C1', title: 'Мебель', quests: [q('AAAAAAAAAAAAAAA1', 'another_furniture:light_blue_awning'), q('AAAAAAAAAAAAAAA2', 'another_furniture:oak_chair'), q('AAAAAAAAAAAAAAA3', 'kubejs:coin')] }],
    groups: [],
  } as unknown as Book;

  it('мод есть, а такого предмета у него нет — предупреждение с id', () => {
    const known = new Set(['another_furniture:oak_chair', 'minecraft:stone']);
    const issues = checkBook(book, ['minecraft', 'another_furniture', 'kubejs'], {}, known);
    const lost = issues.find((i) => i.kind === 'missing-item');
    expect(lost?.level).toBe('warn');
    expect(lost?.items).toEqual(['another_furniture:light_blue_awning']);
    expect(lost?.quests).toEqual(['AAAAAAAAAAAAAAA1']);
    expect(lost?.text).toContain('Предмет another_furniture:light_blue_awning не найден в сборке');
    // kubejs: справочник о нём ничего не знает — не ругаемся
    expect(lost?.items).not.toContain('kubejs:coin');
    // без справочника — молчим
    expect(checkBook(book, ['minecraft', 'another_furniture', 'kubejs'], {}, null).some((i) => i.kind === 'missing-item')).toBe(false);
  });
});
