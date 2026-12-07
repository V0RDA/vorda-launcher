import { describe, expect, it } from 'vitest';
import { earnFor, friendState, hm, progressPct, rubles, videoState, vordsFor } from './referral';
import { creatorOf, referralFriend, referralRules } from '../bridge/shop-tauri';
import type { CreatorVideo, ReferralFriend } from '../bridge/shop';

const friend = (p: Partial<ReferralFriend>): ReferralFriend => ({ nick: 'Snegir', status: 'pending', minutes: 0, needMinutes: 180, days: 0, needDays: 2, until: null, review: null, ...p });
const terms = { rate: 100, minViews: 1000, capVideo: 5000 };

describe('«Приведи друга»: тексты', () => {
  it('часы и минуты', () => {
    expect(hm(40)).toBe('40 мин');
    expect(hm(112)).toBe('1 ч 52 мин');
    expect(hm(180)).toBe('3 ч');
    expect(hm(-5)).toBe('0 мин');
  });

  it('рубли с неразрывными пробелами', () => {
    expect(rubles(3120)).toBe('3 120 ₽');
    expect(rubles(0)).toBe('0 ₽');
  });

  it('прогресс: 100 % — только когда набраны и часы, и разные дни', () => {
    expect(progressPct({ minutes: 180, needMinutes: 180, days: 2, needDays: 2 })).toBe(100);
    expect(progressPct({ minutes: 180, needMinutes: 180, days: 1, needDays: 2 })).toBeLessThan(100);
    expect(progressPct({ minutes: 90, needMinutes: 180, days: 2, needDays: 2 })).toBe(50);
    expect(progressPct({ minutes: 0, needMinutes: 180, days: 0, needDays: 2 })).toBe(0);
  });

  it('состояние друга', () => {
    expect(friendState(friend({ status: 'qualified', minutes: 180, days: 2 })).tone).toBe('ok');
    const playing = friendState(friend({ minutes: 112, days: 1 }));
    expect(playing.label).toBe('Играет');
    expect(playing.detail).toBe('Ещё 1 ч 8 мин игры, зайти ещё в 1 день');
    expect(friendState(friend({ minutes: 180, days: 1 })).detail).toBe('Зайти ещё в 1 день');
    expect(friendState(friend({ status: 'review', review: 'Одна сеть' })).detail).toBe('Одна сеть');
    expect(friendState(friend({ status: 'expired' })).tone).toBe('off');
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
  it('друг и условия: старые поля по умолчанию', () => {
    expect(referralFriend({ nickname: 'Kotletka', status: 'qualified', minutes: 180 })).toEqual({ nick: 'Kotletka', status: 'qualified', minutes: 180, needMinutes: 180, days: 0, needDays: 2, until: null, review: null });
    expect(referralRules(undefined)).toEqual({ hours: 3, days: 7, minDays: 2, friendVords: 50, inviterVords: 50 });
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
