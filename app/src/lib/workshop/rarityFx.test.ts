import { describe, expect, it } from 'vitest';
import { COLORS, REVEAL, anchor, rarest, rarityLayer, reveal, tier } from './rarityFx';
import { RARITY, type WItem } from './catalog';

describe('rarityFx', () => {
  it('цвета — из каталога Мастерской (их же берёт мод)', () => {
    const names = ['common', 'uncommon', 'rare', 'epic', 'legendary', 'mythic'] as const;
    names.forEach((n, i) => expect('#' + COLORS[i].toString(16).padStart(6, '0')).toBe(RARITY[n].color));
  });
  it('уровни и якоря', () => {
    expect(tier('mythic')).toBe(5);
    expect(tier('base')).toBe(0);
    expect(tier(null)).toBe(0);
    expect(anchor('hat')).toBe('head');
    expect(anchor('wings')).toBe('back');
    expect(anchor('pet')).toBe('side');
  });
  it('в мире искрит только самая редкая вещь от эпической', () => {
    const it = (slot: string, rarity: string) => ({ slot, rarity }) as unknown as WItem;
    expect(rarest({ hat: it('hat', 'rare'), body: it('body', 'legendary'), aura: it('aura', 'mythic') })).toEqual({ tier: 4, slot: 'body' });
    expect(rarityLayer(2, 'hat')).toBeNull();
    expect(rarityLayer(3, 'hat')?.p).toBe('rise');
    expect(rarityLayer(4, 'hat')?.p).toBe('orbit');
    expect(rarityLayer(5, 'wings')?.z0).toBe(-3);
    expect(rarityLayer(5, 'hat')?.tr).toBe(7);
  });
  it('открытие: вспышка в начале, кольцо растёт, имя дописывается, темнота у мифического уходит', () => {
    const d = REVEAL[5];
    expect(reveal(5, 0.12 * d)[0]).toBeCloseTo(1, 5);
    expect(reveal(5, 0)[6]).toBe(1);
    expect(reveal(5, d)[6]).toBe(0);
    expect(reveal(5, d)[5]).toBe(1);
    expect(reveal(4, 0.3 * REVEAL[4])[5]).toBe(0);
    expect(reveal(2, 0.3 * REVEAL[2])[1]).toBeGreaterThan(reveal(2, 0.1 * REVEAL[2])[1]);
    expect(reveal(0, 0.1)[0]).toBe(0);
    expect(reveal(1, 0.12 * REVEAL[1])[3]).toBe(0);
  });
});
