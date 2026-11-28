// Адаптер оплаты к сайту (контракт сессии платежей 21.11): способ оплаты, методы из hosting/config, заглушки.
import { describe, expect, it } from 'vitest';
import { shopTauri } from './shop-tauri';

type Req = { method: string; route: string; body?: object };
function fake(replies: Record<string, { status: number; data: unknown }>) {
  const log: Req[] = [];
  const opened: string[] = [];
  const api = (async (method: string, route: string, body?: object) => {
    log.push({ method, route, body });
    return replies[`${method} ${route}`] ?? { status: 404, data: { error: 'нет' } };
  }) as never;
  const call = (async (cmd: string, args?: Record<string, unknown>) => {
    if (cmd === 'open_url') opened.push(String(args?.url));
  }) as never;
  return { h: shopTauri(call, api), log, opened };
}

describe('оплата: карта/СБП и криптовалюта', () => {
  it('способ оплаты уходит на сайт; страница оплаты открывается в браузере', async () => {
    const { h, log, opened } = fake({ 'POST payments/topup': { status: 201, data: { payment: { id: 'p1', amount: 30000, bonus: 0, status: 'pending', confirmationUrl: 'https://pay.platega.io/x' } } } });
    const r = await h.wallet_topup({ amount: 300, method: 'crypto' });
    expect(r).toMatchObject({ ok: true, paymentId: 'p1', amount: 300, url: 'https://pay.platega.io/x' });
    expect(log[0].body).toEqual({ amount: 300, method: 'crypto' });
    expect(opened).toEqual(['https://pay.platega.io/x']);
    await h.wallet_topup({ amount: 300 });
    expect(log[1].body).toEqual({ amount: 300, method: 'card' }); // без выбора — карта
  });
  it('не https — страницу не открываем; 410/404/503 — заглушка «ничего не списано»', async () => {
    const { h, opened } = fake({ 'POST payments/topup': { status: 201, data: { payment: { id: 'p2', amount: 5000, bonus: 0, status: 'pending', confirmationUrl: 'http://evil.example/' } } } });
    const r = await h.wallet_topup({ amount: 50 });
    expect(r.ok && r.url).toBeNull();
    expect(opened).toEqual([]);
    for (const status of [410, 404, 503]) {
      const { h: h2 } = fake({ 'POST payments/topup': { status, data: { error: 'выключено' } } });
      expect(await h2.wallet_topup({ amount: 100, method: 'crypto' })).toMatchObject({ ok: false, code: 'disabled', message: expect.stringMatching(/ничего не списано/i) });
    }
  });
  it('методы оплаты — из hosting/config; без ответа сайта — только карта', async () => {
    const { h } = fake({
      'GET hosting/balance': { status: 200, data: { balance: { total: 24000, paid: 20000, bonus: 4000 }, plus: null, history: [] } },
      'GET hosting/config': { status: 200, data: { topup: { min: 50, max: 10000, bonuses: [] }, plus: { terms: [] }, methods: { card: true, crypto: true } } },
    });
    expect((await h.wallet_get()).prices.methods).toEqual({ card: true, sbp: true, crypto: true });
  });
  it('СБП — отдельный способ: уходит на сайт как method sbp, страница Getplatinum открывается в браузере', async () => {
    const { h, log } = fake({
      'GET hosting/balance': { status: 200, data: { balance: { total: 0, paid: 0, bonus: 0 }, plus: null, history: [] } },
      'GET hosting/config': { status: 200, data: { topup: { min: 50, max: 10000, bonuses: [] }, plus: { terms: [] }, methods: { card: true, sbp: false, crypto: false } } },
      'POST payments/topup': { status: 201, data: { payment: { id: 'p1', amount: 50000, bonus: 0, status: 'pending', confirmationUrl: 'https://vorda.getplatinum.ru/pay/x' } } },
    });
    expect(await h.wallet_topup({ amount: 500, method: 'sbp' })).toMatchObject({ ok: true, url: 'https://vorda.getplatinum.ru/pay/x' });
    expect(log.at(-1)).toMatchObject({ route: 'payments/topup', body: { amount: 500, method: 'sbp' } });
  });
});

describe('баннер профиля до выкладки сайта', () => {
  it('старый сайт (404/413 или обрыв при живом сайте) — «заработает после обновления», нет связи — как есть', async () => {
    for (const status of [404, 405, 413]) {
      const { h } = fake({ 'PUT profile/banner': { status, data: { error: 'нет' } } });
      expect(await h.profile_banner_upload({ image: 'data:image/png;base64,AA' })).toEqual({ ok: false, message: expect.stringMatching(/после обновления сайта/) });
    }
    const alive = fake({ 'PUT profile/banner': { status: 503, data: { error: 'Сайт VORDA недоступен. Проверь интернет и повтори.' } }, 'GET session': { status: 200, data: { authenticated: true } } });
    expect(await alive.h.profile_banner_upload({ image: 'data:image/png;base64,AA' })).toMatchObject({ message: expect.stringMatching(/после обновления сайта/) });
    const down = fake({ 'PUT profile/banner': { status: 503, data: { error: 'Сайт VORDA недоступен. Проверь интернет и повтори.' } }, 'GET session': { status: 503, data: { error: 'Сайт VORDA недоступен.' } } });
    expect(await down.h.profile_banner_upload({ image: 'data:image/png;base64,AA' })).toMatchObject({ message: expect.stringMatching(/недоступен/) });
    const ok = fake({ 'PUT profile/banner': { status: 200, data: { bannerUrl: '/api/banners/' + 'a'.repeat(32) + '.png' } } });
    expect(await ok.h.profile_banner_upload({ image: 'data:image/png;base64,AA' })).toEqual({ ok: true, url: 'https://playvorda.ru/api/banners/' + 'a'.repeat(32) + '.png' });
  });
});

describe('значки, пока сайт их не отдаёт', () => {
  const profile = (extra: object) => ({ status: 200, data: { self: true, user: { id: 'u1', nickname: 'popsik', avatar: 'traveler', created_at: '2026-05-01T10:00:00Z' }, profile: {}, streak: {}, playtime: [{ pack_id: 'a', pack_name: 'A', seconds: 12 * 3600 }], friends: [], ...extra } });
  it('старый сайт без badges — VORDA+, «Первая волна», часы и «Новичок» по данным профиля', async () => {
    const { h } = fake({ 'GET profile': profile({}), 'GET hosting/plan': { status: 200, data: { plus: { active: true, endsAt: '2027-02-01T00:00:00Z' } } } });
    const p = await h.profile_full({});
    expect(p.badges.map((b) => b.id)).toEqual(['plus', 'early', 'hours', 'first']);
    expect(p.badges.find((b) => b.id === 'hours')?.tier).toBe(10);
  });
  it('сайт прислал badges (даже пустой список) — показываем только их', async () => {
    const { h } = fake({ 'GET profile': profile({ badges: [] }), 'GET hosting/plan': { status: 200, data: { plus: { active: true } } } });
    expect((await h.profile_full({})).badges).toEqual([]);
  });
});
