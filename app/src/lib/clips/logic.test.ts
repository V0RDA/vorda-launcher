import { describe, expect, it } from 'vitest';
import { bytes, cleanCaption, filtered, footerText, KIND, usage, validInvite, when } from './logic';
import type { MomentItem } from '../bridge/clips';

const item = (over: Partial<MomentItem>): MomentItem => ({
  id: 'x',
  type: 'boss',
  caption: 'Победил Вардена за 1:24',
  at: '2026-11-20T18:45:02Z',
  pack: 'p',
  pinned: false,
  bytes: 1,
  seconds: 24,
  hasRaw: true,
  hasThumb: false,
  rendered: null,
  minecraft: '1.21.11',
  ...over,
});

describe('кинолента: логика галереи', () => {
  it('размеры по-русски', () => {
    expect(bytes(512)).toBe('512 Б');
    expect(bytes(1536)).toBe('1,5 КБ');
    expect(bytes(3_400_000)).toBe('3,2 МБ');
    expect(bytes(2 * 1024 ** 3)).toBe('2 ГБ');
    expect(bytes(NaN)).toBe('0 Б');
  });

  it('даты: сегодня, вчера, число', () => {
    const now = new Date(2026, 10, 20, 20, 0);
    expect(when(new Date(2026, 10, 20, 18, 45).toISOString(), now)).toBe('сегодня, 18:45');
    expect(when(new Date(2026, 10, 19, 9, 3).toISOString(), now)).toBe('вчера, 09:03');
    expect(when(new Date(2026, 10, 12, 9, 3).toISOString(), now)).toBe('12 ноября');
    expect(when('мусор', now)).toBe('');
  });

  it('место и фильтры', () => {
    expect(usage(1024 ** 3, 2 * 1024 ** 3)).toEqual({ share: 0.5, text: '1 ГБ из 2 ГБ' });
    expect(usage(5, 0).share).toBe(0);
    const list = [item({ id: 'a' }), item({ id: 'b', pinned: true }), item({ id: 'c', rendered: { at: '', bytes: 1, seconds: 15, caption: '' } })];
    expect(filtered(list, 'all').map((i) => i.id)).toEqual(['a', 'b', 'c']);
    expect(filtered(list, 'pinned').map((i) => i.id)).toEqual(['b']);
    expect(filtered(list, 'ready').map((i) => i.id)).toEqual(['c']);
  });

  it('подпись и ссылка-приглашение', () => {
    expect(cleanCaption('  Победил\nВардена\u0007   за 1:24 ')).toBe('Победил Вардена за 1:24');
    expect(cleanCaption('я'.repeat(100))).toHaveLength(60);
    expect(validInvite('Kx7Pq2mWa9')).toBe(true);
    expect(validInvite('6f1b6c0e-1a2b-4c3d-8e9f-0a1b2c3d4e5f')).toBe(false);
    expect(validInvite('%{pts}')).toBe(false);
    expect(footerText('Kx7Pq2mWa9')).toBe('playvorda.ru/i/Kx7Pq2mWa9');
    expect(footerText(null)).toBe('playvorda.ru');
  });

  it('у каждого типа момента есть подпись и значок', () => {
    for (const k of ['boss', 'rare_kill', 'death', 'find', 'advancement', 'record', 'manual'] as const) {
      expect(KIND[k].label.length).toBeGreaterThan(0);
      expect(KIND[k].icon.length).toBeGreaterThan(0);
    }
  });
});
