import { describe, expect, it } from 'vitest';
import { betaCount, defaultVersion, versionLabel, visibleVersions, type LoaderVersion } from './loaderVersions';

const v = (id: string, o: Partial<LoaderVersion> = {}): LoaderVersion => ({ id, recommended: false, latest: false, stable: true, ...o });
const forge = [v('47.4.16', { latest: true }), v('47.4.10'), v('47.3.0', { recommended: true }), v('47.2.20'), v('48.0.0-beta.2', { stable: false })];

describe('версии загрузчика', () => {
  it('по умолчанию — рекомендуемая', () => {
    expect(defaultVersion(forge)).toBe('47.3.0');
    expect(defaultVersion([v('0.16.9', { latest: true }), v('0.16.8')])).toBe('0.16.9');
    expect(defaultVersion([v('0.28.0-beta.3', { stable: false })])).toBe('0.28.0-beta.3');
    expect(defaultVersion([])).toBeNull();
  });
  it('бета скрыта, пока не включён переключатель', () => {
    expect(visibleVersions(forge, { beta: false, query: '' }).map((x) => x.id)).not.toContain('48.0.0-beta.2');
    expect(visibleVersions(forge, { beta: true, query: '' })).toHaveLength(5);
    expect(betaCount(forge)).toBe(1);
  });
  it('поиск по номеру, выбранная версия не пропадает из списка', () => {
    expect(visibleVersions(forge, { beta: false, query: '47.4' }).map((x) => x.id)).toEqual(['47.4.16', '47.4.10']);
    expect(visibleVersions(forge, { beta: false, query: '47.4' }, '47.3.0').map((x) => x.id)).toEqual(['47.4.16', '47.4.10', '47.3.0']);
  });
  it('метки по-русски', () => {
    expect(versionLabel(forge[0])).toBe('47.4.16 — последняя');
    expect(versionLabel(forge[2])).toBe('47.3.0 — рекомендуемая');
    expect(versionLabel(forge[4])).toBe('48.0.0-beta.2 — бета');
    expect(versionLabel(forge[1])).toBe('47.4.10');
  });
});
