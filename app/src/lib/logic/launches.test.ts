import { describe, expect, it } from 'vitest';
import { isOwnLaunch } from './launches';

describe('ошибки только своего запуска', () => {
  it('по launchId, когда ядро его прислало', () => {
    const mine = new Set(['immortal', 'L1']);
    expect(isOwnLaunch(mine, 'immortal', 'L1')).toBe(true);
    // та же сборка, но другой запуск (вторая копия лаунчера) — чужой
    expect(isOwnLaunch(mine, 'immortal', 'L2')).toBe(false);
  });
  it('без launchId — по сборке', () => {
    expect(isOwnLaunch(new Set(['immortal']), 'immortal')).toBe(true);
    expect(isOwnLaunch(new Set(['immortal']), 'tlou')).toBe(false);
    expect(isOwnLaunch(new Set(), 'immortal', null)).toBe(false);
  });
});
