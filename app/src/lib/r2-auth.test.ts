// Регрессионные тесты безопасности: приглашение по ссылке в лаунчере (мост к сайту).
import { describe, expect, it } from 'vitest';
import { INVITE_CODE, inviteLinksTauri, shareUrls } from './bridge/invite-links';

type Seen = { method: string; route: string; body?: object };

function bridge() {
  const seen: Seen[] = [];
  const api = async <R,>(method: 'GET' | 'POST' | 'PUT' | 'DELETE', route: string, body?: object) => {
    seen.push({ method, route, body });
    return { status: 200, data: {} as R };
  };
  const call = async <R,>(): Promise<R> => ({ catalogId: 'celestia' }) as R;
  return { seen, h: inviteLinksTauri(call, api) };
}

describe('R2: код приглашения в мосте лаунчера', () => {
  it('формат кода не пропускает разделители пути и чужие символы', () => {
    for (const bad of ['Kx7Pq2mWa9/../friends', '../../../x', 'Kx7Pq2mWa9?x=1', 'Kx7Pq2mWa9#', 'Kx7Pq2mWa0', 'Kx7Pq2mWа9', '']) {
      expect(INVITE_CODE.test(bad), bad).toBe(false);
    }
    expect(INVITE_CODE.test('Kx7Pq2mWa9')).toBe(true);
  });

  it('кривой код не доходит до vorda_api (ни просмотр, ни гашение, ни отзыв)', async () => {
    const { seen, h } = bridge();
    for (const code of ['Kx7Pq2mWa9/../../friends', 'lobbies%2f..', 'Kx7Pq2mWa9/redeem']) {
      await expect(Promise.resolve().then(() => h.invite_link_get({ code }))).rejects.toThrow(/invite_not_found/);
      await expect(Promise.resolve().then(() => h.invite_link_redeem({ code }))).rejects.toThrow(/invite_not_found/);
      await expect(Promise.resolve().then(() => h.invite_link_revoke({ code }))).rejects.toThrow(/invite_not_found/);
    }
    expect(seen).toEqual([]);
    await h.invite_link_redeem({ code: 'Kx7Pq2mWa9' });
    expect(seen).toEqual([{ method: 'POST', route: 'invite-links/Kx7Pq2mWa9/redeem', body: {} }]);
  });

  it('id друга в presence кодируется и не меняет маршрут', async () => {
    const { seen, h } = bridge();
    await h.invite_link_world_open({ friendId: '../admin/users?x=1' });
    expect(seen[0].route).toBe('presence/..%2Fadmin%2Fusers%3Fx%3D1');
  });

  it('ссылки «поделиться» не дают нику или названию сборки дописать параметры', () => {
    const s = shareUrls('https://playvorda.ru/i/Kx7Pq2mWa9', 'Celestia&url=https://evil.example', 'Steve#x');
    const tg = new URL(s.telegram);
    expect(tg.origin).toBe('https://t.me');
    expect(tg.searchParams.get('url')).toBe('https://playvorda.ru/i/Kx7Pq2mWa9');
    expect(tg.searchParams.getAll('url')).toHaveLength(1);
    expect(new URL(s.vk).searchParams.get('url')).toBe('https://playvorda.ru/i/Kx7Pq2mWa9');
  });
});
