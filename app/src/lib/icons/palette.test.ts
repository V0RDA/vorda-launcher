import { describe, expect, it } from 'vitest';
import { ICONS } from './icons';
import { PALETTE, MONO_BY_DEFAULT, bands, shade } from './palette';

describe('цветные иконки (L2b)', () => {
  it('у каждой иконки своя палитра из корректных цветов', () => {
    for (const n of Object.keys(ICONS)) {
      const p = PALETTE[n as keyof typeof ICONS];
      expect(p, n).toBeTruthy();
      for (const c of p) expect(c, n).toMatch(/^#[0-9a-f]{6}$/i);
    }
  });
  it('служебные моно-значки существуют', () => {
    for (const n of MONO_BY_DEFAULT) expect(ICONS).toHaveProperty(n);
  });
  it('светотень: блик светлее, тень темнее основного', () => {
    const lum = (c: string) => [1, 3, 5].reduce((s, i) => s + parseInt(c.slice(i, i + 2), 16), 0);
    const [hl, base, sh] = bands('#5ab8f5');
    expect(lum(hl)).toBeGreaterThan(lum(base));
    expect(lum(base)).toBeGreaterThan(lum(sh));
    expect(shade('#000000', 1)).toBe('#ffffff');
  });
  it('части размечены классами, блик в моно скрыт', () => {
    expect(ICONS.sword).toMatch(/class="k"/);
    expect(ICONS.heart).toMatch(/class="h"[^>]*opacity="0"/);
  });
});
