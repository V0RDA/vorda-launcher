import { describe, expect, it } from 'vitest';
import { launchPortal } from './launchPortal';

describe('портал запуска на главной (28.11)', () => {
  it('системное «уменьшение движения» и слабый ПК — спокойная версия, а не выключено', () => {
    expect(launchPortal(false, true, 'system')).toBe('calm');
    expect(launchPortal(true, false, 'system')).toBe('calm');
    expect(launchPortal(false, false, 'system')).toBe('calm');
  });
  it('обычный ПК — полный прыжок; «Меньше движения» в лаунчере — короткая вспышка', () => {
    expect(launchPortal(true, true, 'system')).toBe('full');
    expect(launchPortal(true, true, 'full')).toBe('full');
    expect(launchPortal(true, true, 'reduced')).toBe('short');
    expect(launchPortal(false, false, 'reduced')).toBe('short');
  });
});
