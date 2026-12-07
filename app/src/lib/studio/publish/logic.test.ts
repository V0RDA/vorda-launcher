import { describe, expect, it } from 'vitest';
import {
  actionLabel,
  bytes,
  changedKeys,
  duration,
  keyLabel,
  pagesFromText,
  pagesToText,
  planGroups,
  steps,
  fileCategory,
  filesByCategory,
  licenseText,
  trialFor,
  trialText,
  validAddress,
  validVersion,
} from './logic';
import { mockOverview, mockDiagnosis, mockPlan } from './mock';
import { keyAction, keyButton, keyGroup, matchScore, optionLabel, optionValue, optionsSummary, searchList } from './names';
import type { Overview } from './types';

describe('studio publish logic', () => {
  it('formats sizes and durations', () => {
    expect(bytes(0)).toBe('0 КБ');
    expect(bytes(612 * 1024 * 1024)).toBe('612 МБ');
    expect(bytes(1.4 * 1024 ** 3)).toBe('1,4 ГБ');
    expect(duration(108)).toBe('1 мин 48 с');
    expect(duration(30)).toBe('30 с');
    expect(duration(120)).toBe('2 мин');
  });

  it('builds the release path and locks release on fatal', () => {
    const o = mockOverview();
    const d = mockDiagnosis(o.fingerprint);
    const s = steps(o, d);
    expect(s.map((x) => x.state)).toEqual(['done', 'current', 'todo', 'locked']);
    expect(s[1].text).toContain('1 ошибка');
    const clean = {
      ...d,
      findings: d.findings.filter((f) => f.severity !== 'fatal'),
    };
    expect(steps(o, clean)[3].state).not.toBe('locked');
  });

  it('marks version done only when nothing changed since release', () => {
    const o: Overview = { ...mockOverview() };
    o.lastRelease = { ...o.lastRelease!, fingerprint: o.fingerprint };
    expect(steps(o, null)[2].state).toBe('done');
  });

  it('picks the trial of the current build', () => {
    const o = mockOverview();
    expect(trialFor(o.state.trials, o.fingerprint)).toBeNull();
    expect(trialFor(o.state.trials, 'old-fp')?.reachedMenu).toBe(true);
    expect(trialText(null)).toContain('ещё не запускали');
    expect(trialText(trialFor(o.state.trials, 'old-fp'))).toContain('1 мин 48 с');
  });

  it('labels keys', () => {
    expect(keyLabel('key.keyboard.z')).toBe('Z');
    expect(keyLabel('key.mouse.left')).toBe('ЛКМ');
    expect(keyLabel('key.keyboard.left.shift')).toBe('Shift');
    expect(actionLabel('key_key.swapOffhand')).toBe('Сменить руку');
    expect(actionLabel('key_key.jei.showRecipe')).toBe('jei: showRecipe');
    expect(
      changedKeys([
        ['key_key.jump', 'key.keyboard.space'],
        ['key_key.zoom', 'key.keyboard.z'],
        ['key_key.hotbar.1', 'key.keyboard.1'],
      ]),
    ).toEqual([['key_key.zoom', 'key.keyboard.z']]);
  });

  it('groups export plan with blockers first', () => {
    const g = planGroups(mockPlan('modrinth'));
    expect(g[0].decision).toBe('blocked');
    expect(g.map((x) => x.decision)).toContain('link');
  });

  it('book pages round trip and validation', () => {
    expect(pagesFromText('Привет\n---\nВторая\n\n---\n')).toEqual(['Привет', 'Вторая']);
    expect(pagesFromText(pagesToText(['a', 'b']))).toEqual(['a', 'b']);
    expect(validAddress('hub.playvorda.ru:25565')).toBe(true);
    expect(validAddress('bad address')).toBe(false);
    expect(validVersion('1.3.0')).toBe(true);
    expect(validVersion('v1')).toBe(false);
  });

  it('release step mentions the VORDA catalog only with the stage-2 flag', () => {
    const o = mockOverview();
    expect(steps(o, null)[3].text).not.toContain('Каталог');
    expect(steps(o, null, true)[3].text).toContain('Каталог VORDA');
  });

  it('summarises newcomer options with names from the game', () => {
    const names = mockOverview().names;
    const txt = [
      'renderDistance:10',
      'simulationDistance:8',
      'graphicsMode:1',
      'lang:ru_ru',
      'autoJump:false',
      'soundCategory_music:0.4',
      'key_key.zoom:key.keyboard.z',
      'resourcePacks:["vanilla","file/vorda_studio_menu.zip","file/Faithful.zip"]',
      '',
    ].join(String.fromCharCode(10));
    const rows = Object.fromEntries(optionsSummary(txt, names));
    expect(rows['Прорисовка']).toBe('10 чанков');
    expect(rows['Симуляция']).toBe('8 чанков');
    expect(rows['Графика']).toBe('Детально');
    expect(rows['Язык']).toBe('Русский');
    expect(rows['Автопрыжок']).toBe('Выкл');
    expect(rows['Музыка']).toBe('40 %');
    expect(rows['Управление']).toBe('1 — как у автора');
    expect(rows['Наборы ресурсов']).toBe('сборки (меню и картинки), Faithful');
    // Без словаря (нет ассетов) — свои русские подписи, не id
    expect(Object.fromEntries(optionsSummary('fancyGraphics:false'))['Графика']).toBe('Выкл');
    expect(optionLabel('soundCategory_hostile', {})).toBe('Враждебные существа');
    expect(optionLabel('toggleSprint', names)).toBe('Бег: переключение');
    expect(optionValue('fov', '0.25', names)).toBe('80');
    expect(optionValue('maxFps', '260', {})).toBe('Без ограничений');
  });

  it('names keys like the game controls menu', () => {
    const o = mockOverview();
    expect(keyAction('key_key.jump', o.names)).toBe('Прыжок');
    expect(keyAction('key_key.ftbquests.quests', o.names)).toBe('Квесты');
    expect(keyButton('key.keyboard.left.control', o.names)).toBe('Ctrl слева');
    expect(keyButton('key.keyboard.f5', {})).toBe('F5');
    expect(keyGroup('key_key.jump', o.names, o.keyMods)).toBe('Движение');
    expect(keyGroup('key_key.hotbar.3', {}, {})).toBe('Инвентарь');
    expect(keyGroup('key_key.ftbquests.quests', o.names, o.keyMods)).toBe('FTB Quests');
  });

  it('searches by Russian, English, id and mod, with typos and wrong layout', () => {
    const o = mockOverview();
    const keys = o.firstRun.authorKeys;
    const fields = ([k, v]: [string, string]) => [keyAction(k, o.names), k, keyButton(v, o.names), keyGroup(k, o.names, o.keyMods)];
    const find = (q: string) => searchList(keys, q, fields).map(([k]) => k);
    expect(find('прыж')[0]).toBe('key_key.jump');
    expect(find('прыжек')[0]).toBe('key_key.jump');
    expect(find('ghsjr')[0]).toBe('key_key.jump');
    expect(find('showRecipe')).toEqual(['key_key.jei.showRecipe']);
    expect(find('ftb')).toEqual(['key_key.ftbquests.quests']);
    expect(find('xyzzy')).toEqual([]);
    expect(searchList(['открытая · MIT', 'закрытая · ARR'], 'закрытая', (x) => [x])).toEqual(['закрытая · ARR']);
    expect(matchScore('ёлка', ['Елка'])).toBeGreaterThan(0);
    expect(
      searchList(
        [1, 2, 3],
        '',
        () => [],
        (x) => x === 3,
      ),
    ).toEqual([3, 1, 2]);
  });

  it('licenses and change categories in Russian', () => {
    expect(licenseText({ license: 'MIT', licenseClass: 'open' })).toBe('открытая · MIT');
    expect(licenseText({ license: 'All Rights Reserved', licenseClass: 'closed' })).toBe('закрытая · All Rights Reserved');
    expect(licenseText({ license: null, licenseClass: 'unknown' })).toBe('неизвестна');
    expect(fileCategory('config/create-common.toml')).toBe('Настройки модов');
    expect(fileCategory('kubejs/server_scripts/a.js')).toBe('Скрипты KubeJS');
    const g = filesByCategory(mockOverview().changes);
    expect(g.map(([c, f]) => `${c}:${f.length}`)).toEqual(['Настройки модов:3']);
  });
});
