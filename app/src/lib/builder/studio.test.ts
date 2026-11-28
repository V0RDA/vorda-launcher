import { describe, expect, it } from 'vitest';
import { cmpMc, nextSteps, recommendLoader, releases, stepOf, summarizeBuild, versionTiles } from './studio';

describe('конструктор сборки (L7)', () => {
  it('версии сравниваются как числа, снапшоты отбрасываются', () => {
    expect(cmpMc('1.20.1', '1.9.4')).toBeGreaterThan(0);
    expect(cmpMc('1.21', '1.21.0')).toBe(0);
    expect(releases(['1.19.2', '24w10a', '1.21.1', '1.21.1', '1.20.1'])).toEqual(['1.21.1', '1.20.1', '1.19.2']);
  });

  it('советуемый загрузчик: NeoForge с 1.20.2, ниже — Forge; нет его — другой доступный', () => {
    expect(recommendLoader('1.21.1')).toBe('NeoForge');
    expect(recommendLoader('1.20.1')).toBe('Forge');
    expect(recommendLoader('1.12.2')).toBe('Forge');
    expect(recommendLoader('1.21.4', ['Fabric', 'Quilt'])).toBe('Fabric');
    expect(recommendLoader('1.21.4', [])).toBeNull();
  });

  it('плитки: новейший релиз первым, популярные — только те, что есть у ядра', () => {
    const t = versionTiles(['1.21.4', '1.21.1', '1.20.1', '1.12.2']);
    expect(t.map((x) => x.v)).toEqual(['1.21.4', '1.21.1', '1.20.1', '1.12.2']);
    expect(t[0].tag).toBe('новая');
    expect(t.find((x) => x.v === '1.20.1')?.tag).toBe('больше всего модов');
    // Без ответа ядра — популярные как есть
    expect(versionTiles([]).length).toBe(7);
  });

  it('шаг: первый незаполненный, иначе тот, что открыл игрок', () => {
    expect(stepOf({ version: null, loader: null, want: 'content' })).toBe('version');
    expect(stepOf({ version: '1.20.1', loader: null, want: 'content' })).toBe('loader');
    expect(stepOf({ version: '1.20.1', loader: null, want: 'version' })).toBe('version');
    expect(stepOf({ version: '1.20.1', loader: 'Forge', want: 'content' })).toBe('content');
  });

  it('«что дальше» говорит, что будет по кнопке', () => {
    expect(nextSteps({ loader: 'Forge', files: 21, sizeText: '86 МБ', hasCart: true })[1]).toBe('Скачаем 21 файл (≈ 86 МБ)');
    expect(nextSteps({ loader: 'Forge', files: 3, sizeText: null, hasCart: true })[1]).toBe('Скачаем 3 файла');
    expect(nextSteps({ loader: 'Vanilla', files: 0, sizeText: null, hasCart: false })[1]).toBe('Minecraft скачается при первом запуске');
    expect(nextSteps({ loader: null, files: 0, sizeText: null, hasCart: false })).toHaveLength(3);
    expect(nextSteps({ loader: 'Forge', files: 0, sizeText: null, hasCart: true, bad: 5 })[0]).toContain('не подходит');
  });
});

describe('аддоны в корзине (L23)', () => {
  it('аддон без базового мода — в «сиротах», с базой — нет', async () => {
    const { orphans, addonFrom, shortVersion } = await import('./studio');
    const cart = [
      { key: 'mr:RAILS', from: addonFrom('mr:create') },
      { key: 'mr:DECO', from: addonFrom('mr:create') },
      { key: 'mr:MEGA', from: addonFrom('mr:ae2') },
      { key: 'mr:ae2', from: 'search' },
      { key: 'mr:jei', from: 'qol' },
    ];
    expect(orphans(cart)).toEqual([{ base: 'mr:create', keys: ['mr:RAILS', 'mr:DECO'] }]);
    expect(orphans([...cart, { key: 'mr:create', from: 'search' }])).toEqual([]);
    expect(shortVersion('CreateDragonsPlus-1.11.9.jar')).toBe('CreateDragonsPlus-1.1…');
    expect(shortVersion('1.7.3')).toBe('1.7.3');
  });
});

describe('итог сборки (владелец 27.11)', () => {
  it('замены и отказы сгруппированы по причине, у строки — короткая причина', () => {
    const s = summarizeBuild([
      { key: 'a', title: 'Sodium', ok: true, message: 'Добавлен' },
      { key: 'b', title: 'JEI', ok: true, message: 'Заменён на EMI: нет версии', replacedBy: 'EMI' },
      { key: 'c', title: 'Jade', ok: false, message: 'Сборка не изменена: Fabric API требует Java >=25, а в сборке 21. Ещё текст.' },
      { key: 'd', title: 'AppleSkin', ok: false, message: 'Сборка не изменена: Fabric API требует Java >=25, а в сборке 21.' },
      { key: 'e', title: 'Old', ok: false, message: 'Нет версии для Minecraft 26.3 · Fabric' },
      { key: 'f', title: 'Odd', ok: false, message: 'Что-то странное' },
    ]);
    expect([s.total, s.ok, s.replaced, s.failed]).toEqual([6, 2, 1, 4]);
    expect(s.groups.map((g) => g.id)).toEqual(['replaced', 'java', 'version', 'other']);
    expect(s.groups[0].title).toBe('1 мод заменён равноценными');
    expect(s.groups[0].items[0].text).toBe('→ EMI');
    expect(s.groups[1].items.map((i) => i.text)).toEqual(['Fabric API требует Java >=25, а в сборке 21', 'Fabric API требует Java >=25, а в сборке 21']);
    expect(summarizeBuild([{ key: 'a', title: 'A', ok: true, message: 'Добавлен' }]).groups).toEqual([]);
  });
});
