import { describe, expect, it } from 'vitest';
import type { Book, Quest } from '../types';
import { McFont, expandProviders, parseFormatted } from './font';
import { parseIcon, parseTheme, themeIcon, themeRaw } from './ftb';
import { Frame, type Tex } from './raster';
import { type Assets, type View, render } from './screen';

const white: Tex = { w: 1, h: 1, px: new Uint8Array([255, 255, 255, 255]) };

/** Шрифт из двух глифов 8×8: «a» шириной 5, «b» шириной 3; пробел — 4 */
function tinyFont() {
  const px = new Uint8Array(16 * 8 * 4);
  const on = (x: number, y: number) => (px[(y * 16 + x) * 4 + 3] = 255);
  for (let y = 0; y < 8; y++) {
    for (let x = 0; x < 5; x++) on(x, y);
    for (let x = 0; x < 3; x++) on(8 + x, y);
  }
  const t: Tex = { w: 16, h: 8, px };
  return new McFont([{ type: 'space', advances: { ' ': 4 } }, { type: 'bitmap', file: 'minecraft:font/t.png', ascent: 7, chars: ['ab'] }], (id) => (id === 'minecraft:textures/font/t.png' ? t : null));
}

const quest = (id: string, x: number, item: string, deps: string[] = []): Quest => ({
  id,
  x,
  y: 0,
  size: 1,
  shape: '',
  title: id,
  subtitle: '',
  description: ['ab'],
  deps,
  icon: null,
  optional: false,
  hideLines: false,
  tasks: [{ id: `${id}T`, type: 'item', item: { id: item, count: 16 }, count: 16, target: '', title: '' }],
  rewards: [],
});

const book = (): Book => ({
  format: 'snbt',
  readOnly: null,
  version: 13,
  langMode: 'inline',
  lang: 'ru_ru',
  languages: ['ru_ru'],
  itemStyle: 'plain',
  title: '',
  defaultShape: 'circle',
  groups: [],
  chapters: [{ id: 'C1', filename: 'a', title: 'Глава', subtitle: [], group: '', icon: null, order: 0, defaultShape: '', quests: [quest('A', 0, 'minecraft:wheat'), quest('B', 2, 'another_furniture:light_blue_awning', ['A'])] }],
  tables: [],
  revs: {},
  problems: [],
});

function assets(asked: Set<string>): Assets {
  return {
    font: tinyFont(),
    theme: parseTheme(['[*]\nwidget_border: #FF101010\nbackground: #FF000000\nquest_view_background: {{background}}']),
    tex: (id) => (asked.add(id), id.endsWith('dependency.png') ? null : white),
    item: () => white,
    known: (id) => !id.startsWith('another_furniture:'),
    lang: (k, fb) => ({ 'item.ftbquests.missing_item': 'Отсутствует предмет', 'ftbquests.tasks': 'Задачи' })[k] ?? fb,
    itemName: (id) => id,
    modName: (ns) => (ns === 'ftbquests' ? 'FTB Quests' : 'Minecraft'),
  };
}

const view = (more: Partial<View> = {}): View => ({ chapter: 0, quest: null, mouse: null, chapters: false, done: false, zoom: 16, pan: [0, 0], ...more });

describe('шрифт Minecraft', () => {
  it('ширина по крайнему столбцу + 1, перенос по словам', () => {
    const f = tinyFont();
    expect(f.advance('a'.codePointAt(0)!)).toBe(6);
    expect(f.advance('b'.codePointAt(0)!)).toBe(4);
    expect(f.width('ab ab')).toBe(24);
    expect(f.width('§lab')).toBe(12); // жирный: +1 на символ
    const lines = f.wrap(parseFormatted('ab ab', { color: 0xffffff }), 20);
    expect(lines.map((l) => l.map((r) => r.text).join(''))).toEqual(['ab', 'ab']);
  });

  it('коды форматирования: цвет сбрасывает стиль, \\& — буквальный &', () => {
    const r = parseFormatted('&lA&cB\\&d', { color: 0xffffff });
    expect(r.map((x) => [x.text, x.color, !!x.bold])).toEqual([
      ['A', 0xffffff, true],
      ['B&d', 0xff5555, false],
    ]);
  });

  it('кусок со своим шрифтом рисуется им; шифр — символ той же ширины', () => {
    const f = tinyFont();
    const alt = tinyFont();
    f.fonts.set('minecraft:alt', alt);
    expect(f.of({ font: 'minecraft:alt' })).toBe(alt);
    expect(f.of({ font: 'x:нет' })).toBe(f);
    // TTF: символа нет в шрифте — шаг «пустого» глифа 6
    const ttf = McFont.fromTtf((cp) => (cp === 97 ? { tex: white, x: 0, y: 0, w: 1, h: 1, scale: 1, up: 0, adv: 4.5 } : null));
    f.fonts.set('vorda_studio:my', ttf);
    expect(f.width([{ text: 'ab', color: 0, font: 'vorda_studio:my' }])).toBe(10.5);
    const fr = new Frame(40, 10, 1);
    fr.clear(0xff000000);
    const x = f.draw(fr, [{ text: 'aaa', color: 0xffffff, obf: true }], 0, 0, 0xffffffff);
    expect(x).toBe(18);
  });

  it('reference раскрывается, сильный слой первым', () => {
    const ps = expandProviders(['{"providers":[{"type":"reference","id":"minecraft:include/x"}]}', '{"providers":[{"type":"space","advances":{" ":5}}]}'], (id) =>
      id === 'minecraft:font/include/x.json' ? '{"providers":[{"type":"space","advances":{"x":1}}]}' : null,
    );
    expect(ps.map((p) => Object.keys(p.advances ?? {})[0])).toEqual([' ', 'x']);
  });
});

describe('тема FTB', () => {
  it('слои: сильный поверх слабого, переменные подставляются', () => {
    const t = parseTheme(['[*]\nborder: #FF101010\nbg: #FF000000\nmenu: hollow_rectangle:{{border}}; round_edges + {{bg}}; padding=1', '[*]\nbg: #FF223344\n[chapter=1]\nbg: #FFFFFFFF']);
    expect(themeRaw(t, 'menu')).toBe('hollow_rectangle:#FF101010; round_edges + #FF223344; padding=1');
    const icon = themeIcon(t, 'menu');
    expect(icon.k).toBe('combo');
    if (icon.k === 'combo') expect(icon.list.map((i) => i.k)).toEqual(['hollow', 'pad']);
  });

  it('иконки: спрайт атласа и PNG с плиткой', () => {
    const a = parseIcon('ftbquests:item/x');
    expect(a.k === 'image' && a.tex).toBe('ftbquests:textures/item/x.png');
    const b = parseIcon('ftblibrary:textures/gui/background_squares.png; tile_size=64');
    expect(b.k === 'image' && b.tile).toBe(64);
  });
});

describe('экран книги', () => {
  it('квесты на местах, чего нет — в заметках', () => {
    const asked = new Set<string>();
    const f = new Frame(640, 360, 2);
    f.clear(0xff000000);
    const d = render(f, book(), view(), assets(asked));
    const qs = d.hits.filter((h) => h.kind === 'quest');
    expect(qs.map((h) => h.id)).toEqual(['A', 'B']);
    expect(qs[1].x).toBeGreaterThan(qs[0].x);
    expect(d.notes).toContain('ftbquests:textures/gui/dependency.png');
    // предмета нет в сборке — значок FTB «missing_item»
    expect(asked.has('ftbquests:textures/item/missing_item.png')).toBe(true);
  });

  it('окно квеста: подсказка над несуществующим предметом как в игре', () => {
    const a = assets(new Set());
    const f = new Frame(640, 360, 2);
    const d0 = render(f, book(), view({ quest: 'B' }), a);
    const task = d0.hits.find((h) => h.kind === 'task')!;
    expect(task).toBeTruthy();
    const d = render(f, book(), view({ quest: 'B', mouse: [task.x + 5, task.y + 5], deferTooltip: true }), a);
    const lines = d.tooltip!.map((l) => l.map((r) => r.text).join(''));
    expect(lines).toEqual(['16x another_furniture:light_blue_awning', 'Отсутствует предмет', 'FTB Quests']);
    expect(d.tooltip![1][0].color).toBe(0xff5555);
    expect(d.tooltip![2][0]).toMatchObject({ color: 0x5555ff, italic: true });
  });

  it('предмет выше плоских слоёв (глубина как у GUI)', () => {
    const f = new Frame(4, 4, 1);
    f.clear(0xff000000);
    f.z = 100;
    f.rect(0, 0, 4, 4, 0xffff0000);
    f.z = 10;
    f.rect(0, 0, 4, 4, 0xa0202020);
    expect([...f.px.slice(0, 3)]).toEqual([255, 0, 0]);
  });
});

describe('шрифт сборки, как в игре', () => {
  // мод (vminus) кладёт свой minecraft:font/default.json только со значками — ванильный слой client.jar остаётся
  it('default.json мода со значками + client.jar: буквы из ванили, значки из мода, нет значка — шрифт жив', () => {
    const px = (w: number, h: number) => ({ w, h, px: new Uint8Array(w * h * 4).fill(255) });
    const tex: Record<string, Tex> = {
      'minecraft:textures/font/ascii.png': px(128, 128),
      'minecraft:textures/font/nonlatin_european.png': px(128, 128),
      'vminus:textures/customunicode/sword.png': px(9, 9),
    };
    const files: Record<string, string[]> = {
      // слои от слабого к сильному: client.jar, мод
      'minecraft:font/include/default.json': [JSON.stringify({ providers: [{ type: 'bitmap', file: 'minecraft:font/ascii.png', ascent: 7, chars: ['AB'] }, { type: 'bitmap', file: 'minecraft:font/nonlatin_european.png', ascent: 7, chars: ['ЖЯ'] }] })],
      'minecraft:font/include/unifont.json': [JSON.stringify({ providers: [{ type: 'unihex', hex_file: 'minecraft:font/unifont.zip' }] })],
    };
    const layers = [
      JSON.stringify({ providers: [{ type: 'reference', id: 'minecraft:include/space' }, { type: 'reference', id: 'minecraft:include/default', filter: { uniform: false } }, { type: 'reference', id: 'minecraft:include/unifont' }] }),
      JSON.stringify({ providers: [{ type: 'bitmap', file: 'vminus:customunicode/sword.png', ascent: 8, height: 9, chars: ['￴'] }, { type: 'bitmap', file: 'vminus:customunicode/missing.png', ascent: 8, height: 9, chars: ['￵'] }] }),
    ];
    const ps = expandProviders(layers, (id) => files[id] ?? null);
    expect(ps.map((p) => p.file ?? p.type)).toEqual(['vminus:customunicode/sword.png', 'vminus:customunicode/missing.png', 'minecraft:font/ascii.png', 'minecraft:font/nonlatin_european.png', 'unihex']);
    const f = new McFont(ps, (id) => tex[id] ?? null);
    // кириллица и латиница — глифы ванили (клетка 64×128 при высоте 8 → 5), а не «пустая» ширина 6
    expect(f.advance('Ж'.codePointAt(0)!)).toBe(5);
    expect(f.advance('A'.codePointAt(0)!)).toBe(5);
    expect(f.advance(0xfff4)).toBe(10);
    // нет только значка мода; запас unifont не пугает «нет в сборке»
    expect(f.unsupported).toEqual(['vminus:customunicode/missing.png']);
  });
});
