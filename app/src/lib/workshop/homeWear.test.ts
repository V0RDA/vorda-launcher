import { describe, expect, it } from 'vitest';
import { needsMannequin, wornSlots } from './homeWear';

describe('homeWear: когда главной нужен манекен с вещами', () => {
  it('ничего не надето или только плащ — простой персонаж', () => {
    expect(needsMannequin(null)).toBe(false);
    expect(needsMannequin({ hat: 'none', cape: 'aurora', wings: 'none' })).toBe(false);
  });
  it('шляпа, крылья или питомец — манекен со всеми вещами', () => {
    expect(wornSlots({ hat: 'vd26-metro-cap', cape: 'aurora', wings: 'angel', pet: 'none' })).toEqual(['hat', 'wings']);
    expect(needsMannequin({ pet: 'fox' })).toBe(true);
  });
  it('Skin+ поверх своего скина — тоже манекен', () => {
    expect(needsMannequin({ skin: 'custom', customSkin: 'data:image/png;base64,x', skinPlus: { v: 1 } as never })).toBe(true);
    expect(needsMannequin({ skinPlus: { v: 1 } as never })).toBe(false);
  });
});
