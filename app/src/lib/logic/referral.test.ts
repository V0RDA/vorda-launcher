import { describe, expect, it } from 'vitest';
import { earnFor, friendState, friendsWord, hm, rubles, videoState, vordsFor } from './referral';
import { creatorOf, referralFriend, referralsOf } from '../bridge/shop-tauri';
import type { CreatorVideo, ReferralFriend } from '../bridge/shop';

const friend = (p: Partial<ReferralFriend>): ReferralFriend => ({ nick: 'Snegir', status: 'pending', minutes: 0, ...p });
const terms = { rate: 100, minViews: 1000, capVideo: 5000 };

describe('«Приведи друга»: тексты', () => {
  it('часы и минуты', () => {
    expect(hm(40)).toBe('40 мин');
    expect(hm(112)).toBe('1 ч 52 мин');
    expect(hm(60)).toBe('1 ч');
    expect(hm(-5)).toBe('0 мин');
  });

  it('рубли с неразрывными пробелами', () => {
    expect(rubles(3120)).toBe('3 120 ₽');
    expect(rubles(0)).toBe('0 ₽');
  });

  it('статусы прода: pending, qualified, review', () => {
    expect(friendState(friend({ status: 'qualified', minutes: 60 }), 60)).toMatchObject({ label: 'Засчитан', tone: 'ok' });
    const playing = friendState(friend({ minutes: 38 }), 60);
    expect(playing).toMatchObject({ label: 'Играет', detail: 'Наиграл 38 мин из 1 ч', pct: 63 });
    expect(friendState(friend({ minutes: 60 }), 60).detail).toBe('Час есть — засчитаем после пополнения или испытания');
    expect(friendState(friend({ status: 'review', minutes: 60 }), 60)).toMatchObject({ label: 'На проверке', tone: 'warn' });
    expect(friendState(friend({ status: 'rejected' }), 60).tone).toBe('off');
  });

  it('сайт не прислал qualifyMinutes — без цифр и полосы', () => {
    const s = friendState(friend({ minutes: 20 }), null);
    expect(s.pct).toBeNull();
    expect(s.detail).not.toMatch(/d/);
  });

  it('склонение друзей', () => {
    expect(friendsWord(1)).toBe('1 друг');
    expect(friendsWord(3)).toBe('3 друга');
    expect(friendsWord(10)).toBe('10 друзей');
    expect(friendsWord(12)).toBe('12 друзей');
  });
});

describe('Программа авторов: расчёты как у сайта', () => {
  it('порог, ставка и потолок за ролик', () => {
    expect(earnFor(999, terms)).toBe(0);
    expect(earnFor(1000, terms)).toBe(100);
    expect(earnFor(48210, terms)).toBe(4821);
    expect(earnFor(10_000_000, terms)).toBe(5000);
  });

  it('вордами на 20 % больше', () => {
    expect(vordsFor(500, 20)).toBe(600);
    expect(vordsFor(3120, 20)).toBe(3744);
  });

  it('состояние ролика', () => {
    const v = (p: Partial<CreatorVideo>): CreatorVideo => ({ id: 'v', platform: 'youtube', url: 'https://youtu.be/x', title: null, status: 'approved', views: 0, viewsAt: null, viewsSource: null, linkOk: null, holdUntil: null, settled: false, earned: 0, note: null, createdAt: '2026-12-01T00:00:00Z', ...p });
    expect(videoState(v({ status: 'pending' })).label).toBe('На проверке');
    expect(videoState(v({ status: 'rejected', note: 'Нет ссылки' })).detail).toBe('Нет ссылки');
    expect(videoState(v({ settled: true })).label).toBe('Начислено');
    expect(videoState(v({ holdUntil: '2026-12-15T00:00:00Z' }), Date.parse('2026-12-07T00:00:00Z')).detail).toContain('15');
  });
});

describe('Ответы сайта → лаунчер', () => {
  it('ответ прода /referrals: share, tiers, qualifyMinutes, applied объектом', () => {
    const r = referralsOf({
      code: 'P2RFL9', link: 'https://playvorda.ru/ref/P2RFL9', counted: 2, canApply: false, applyUntil: null,
      applied: { code: 'GUEST29', kind: 'friend', status: 'pending', label: null },
      friends: [{ nickname: 'Kotletka', status: 'qualified', minutes: 60, since: '2026-12-01T00:00:00Z', countedAt: null }],
      tiers: [
        { friends: 1, kind: 'friend_share', amount: 10, cap: 500, months: 3, start: 29, reached: true },
        { friends: 3, kind: 'workshop_item', amount: 1, reached: false },
        { friends: 10, kind: 'vorda_plus_days', amount: 30, reached: false },
      ],
      share: { percent: 10, months: 3, cap: 500, start: 29, earned: 12 },
      qualifyMinutes: 60, rewards: [],
    });
    expect(r.link).toBe('https://playvorda.ru/ref/P2RFL9');
    expect(r.share).toEqual({ percent: 10, months: 3, cap: 500, start: 29, earned: 12 });
    expect(r.qualifyMinutes).toBe(60);
    expect(r.tiers.map((t) => t.kind)).toEqual(['friend_share', 'workshop_item', 'vorda_plus_days']);
    expect(r.applied).toEqual({ code: 'GUEST29', kind: 'friend', status: 'pending', label: null });
    expect(r.friends).toEqual([{ nick: 'Kotletka', status: 'qualified', minutes: 60 }]);
  });

  it('нет поля — нет цифр: ничего не выдумываем', () => {
    const r = referralsOf({ code: 'P2RFL9' });
    expect(r.share).toBeNull();
    expect(r.qualifyMinutes).toBeNull();
    expect(r.applied).toBeNull();
    expect(r.tiers).toEqual([]);
    expect(r.link).toBe('https://playvorda.ru/ref/P2RFL9');
    expect(referralFriend({ nickname: 'Volna' })).toEqual({ nick: 'Volna', status: '', minutes: 0 });
  });

  it('автор: копейки → рубли, ссылка только на playvorda.ru, чужие адреса роликов не проходят', () => {
    const c = creatorOf({
      status: 'approved', code: 'STASPLAY', channels: [{ platform: 'youtube', url: 'https://youtube.com/@stas' }, { platform: 'x', url: 'javascript:alert(1)' }],
      balance: { available: 312000, earned: 312000, month: 312000, paid: 0, requested: 0, pending: 482100 },
      videos: [{ id: 'v1', platform: 'youtube', url: 'javascript:alert(1)', status: 'approved', views: 48210, earned: 482100 }],
      payouts: [{ id: 'p1', amount: 50000, method: 'vords', vords: 600, status: 'requested' }],
    });
    expect(c.status).toBe('approved');
    expect(c.link).toBe('https://playvorda.ru/r/STASPLAY');
    expect(c.channels).toHaveLength(1);
    expect(c.balance.available).toBe(3120);
    expect(c.videos[0].url).toBe('');
    expect(c.videos[0].earned).toBe(4821);
    expect(c.payouts[0]).toMatchObject({ amount: 500, method: 'vords', vords: 600 });
    expect(creatorOf({ status: 'weird' }).status).toBeNull();
  });
});
