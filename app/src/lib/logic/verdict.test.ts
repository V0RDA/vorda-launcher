import { describe, expect, it } from 'vitest';
import type { ContentItem } from '../bridge/types';
import { canPlay, coreIssueTitle, levelOf, shownLevel, VERDICT_LABEL, verdictFromCore, verdictFromReport, type CoreIssueKind } from './verdict';

describe('проблемы от ядра (BRIDGE 1.3)', () => {
  it('каждый вид проблемы получает заголовок по-русски', () => {
    const kinds: CoreIssueKind[] = ['missing-dependency', 'dependency-version', 'wrong-minecraft', 'wrong-loader', 'loader-version', 'java-version', 'breaks', 'conflict', 'duplicate', 'unknown-version', 'forge-on-neoforge', 'no-metadata'];
    for (const k of kinds) {
      const t = coreIssueTitle({ kind: k, mods: ['EMI', 'JEI'] });
      expect(t).toMatch(/[А-Яа-я]/);
      expect(t).toMatch(/EMI/);
    }
    expect(coreIssueTitle({ kind: 'missing-dependency', mods: ['emi'] })).toBe('Не хватает мода emi');
    expect(coreIssueTitle({ kind: 'breaks', mods: ['OptiFine', 'Embeddium'] })).toBe('OptiFine и Embeddium несовместимы');
  });
  it('вердикт ядра: fatal первым, исправление для недостающего мода, текст ядра как есть', () => {
    const v = verdictFromCore({
      verdict: 'fatal',
      issues: [
        { severity: 'warning', kind: 'duplicate', mods: ['jei'], detail: 'Два файла JEI' },
        { severity: 'fatal', kind: 'missing-dependency', mods: ['emi', 'emi_loot'], detail: 'EMI Loot требует EMI 1.1+' },
      ],
    });
    expect(VERDICT_LABEL[v.level]).toBe('Не запустится');
    expect(v.issues[0].title).toBe('Не хватает мода emi');
    expect(v.issues[0].detail).toBe('EMI Loot требует EMI 1.1+');
    expect(v.issues[0].fix).toMatchObject({ kind: 'install_mod', modId: 'emi' });
    expect(v.issues[1].fix).toBeNull();
  });
  it('без verdict уровень считается по проблемам', () => {
    expect(verdictFromCore({ issues: [{ severity: 'info', kind: 'no-metadata', mods: ['x.jar'], detail: '' }] }).level).toBe('ok');
  });
});

const item = (id: string, name: string, modId = id): ContentItem => ({ id, modId, kind: 'mod', name, file: id + '.jar', enabled: true, requires: [], conflicts: [] });
const items = [item('emi-addon', 'EMI Addon'), item('jei-15', 'Just Enough Items', 'jei'), item('optifine', 'OptiFine'), item('embeddium', 'Embeddium')];

describe('вердикт совместимости', () => {
  it('пусто — «Готова к запуску»', () => {
    const v = verdictFromReport({ missing: [], conflicts: [], duplicates: [] }, items, 1);
    expect(v).toEqual({ level: 'ok', issues: [], checkedAt: 1 });
    expect(VERDICT_LABEL[v.level]).toBe('Готова к запуску');
    expect(canPlay(v)).toBe(true);
  });
  it('не хватает зависимости — «Не запустится», с именем мода и действием', () => {
    const v = verdictFromReport({ missing: [{ modId: 'emi', requiredBy: ['emi-addon'] }], conflicts: [], duplicates: [] }, items);
    expect(v.level).toBe('fatal');
    expect(VERDICT_LABEL[v.level]).toBe('Не запустится');
    expect(v.issues[0].title).toBe('Не хватает мода emi');
    expect(v.issues[0].detail).toMatch(/EMI Addon не запустится без него/);
    expect(v.issues[0].fix).toEqual({ kind: 'install_mod', label: 'Поставить emi', modId: 'emi' });
    expect(canPlay(v)).toBe(false);
  });
  it('конфликт — выключить второй мод по его файлу', () => {
    const v = verdictFromReport({ missing: [], conflicts: [{ a: 'embeddium', b: 'optifine', reason: 'Оба меняют рендер' }], duplicates: [] }, items);
    expect(v.issues[0].title).toBe('Embeddium и OptiFine несовместимы');
    expect(v.issues[0].fix).toMatchObject({ kind: 'disable_mod', file: 'optifine.jar' });
  });
  it('мягкий конфликт (severity: warning от ядра) — предупреждение, жёсткий — «Не запустится»', () => {
    const soft = verdictFromReport({ missing: [], conflicts: [{ a: 'embeddium', b: 'optifine', reason: '', severity: 'warning' }], duplicates: [] }, items);
    expect(soft.level).toBe('warning');
    expect(soft.issues[0].title).toBe('Embeddium и OptiFine могут конфликтовать');
    expect(verdictFromReport({ missing: [], conflicts: [{ a: 'embeddium', b: 'optifine', reason: '', severity: 'fatal' }], duplicates: [] }, items).level).toBe('fatal');
  });
  it('дубль — только предупреждение, убрать старый файл', () => {
    const v = verdictFromReport({ missing: [], conflicts: [], duplicates: [{ modId: 'jei', files: ['jei-15.2.jar', 'jei-15.3.jar'] }] }, items);
    expect(v.level).toBe('warning');
    expect(VERDICT_LABEL[v.level]).toBe('Может не запуститься');
    expect(v.issues[0].title).toBe('Just Enough Items стоит 2 раза');
    expect(v.issues[0].fix).toMatchObject({ kind: 'remove_file', file: 'jei-15.2.jar' });
    expect(canPlay(v)).toBe(true);
    // 19.21 новее 19.5: убрать надо 19.5, хотя по алфавиту он второй (аудит 27.11)
    const n = verdictFromReport({ missing: [], conflicts: [], duplicates: [{ modId: 'jei', files: ['jei-1.21.1-neoforge-19.21.jar', 'jei-1.21.1-neoforge-19.5.jar'] }] }, items);
    expect(n.issues[0].fix).toMatchObject({ file: 'jei-1.21.1-neoforge-19.5.jar' });
  });
  it('fatal идёт первым, даже если пришёл последним', () => {
    const v = verdictFromReport({ missing: [], conflicts: [], duplicates: [{ modId: 'jei', files: ['a.jar', 'b.jar'] }], wrongLoader: [{ file: 'sodium.jar', name: 'Sodium', loader: 'Fabric' }] }, items);
    expect(v.issues.map((i) => i.severity)).toEqual(['fatal', 'warning']);
    expect(v.issues[0].title).toBe('Sodium — мод для Fabric');
  });
  it('уровень по списку', () => {
    expect(levelOf([])).toBe('ok');
    expect(levelOf([{ severity: 'info' }])).toBe('ok');
    expect(levelOf([{ severity: 'info' }, { severity: 'warning' }])).toBe('warning');
    expect(levelOf([{ severity: 'warning' }, { severity: 'fatal' }])).toBe('fatal');
  });
});

describe('L10: что показываем игроку', () => {
  it('fatal — всегда, warning — только после вылета, ok — как есть', () => {
    expect(shownLevel('fatal')).toBe('fatal');
    expect(shownLevel('fatal', true)).toBe('fatal');
    expect(shownLevel('warning')).toBe('ok');
    expect(shownLevel('warning', false)).toBe('ok');
    expect(shownLevel('warning', true)).toBe('warning');
    expect(shownLevel('ok', true)).toBe('ok');
    expect(shownLevel(null)).toBeNull();
    expect(shownLevel(undefined, true)).toBeNull();
  });
});
