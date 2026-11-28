import { describe, expect, it } from 'vitest';
import type { GameAccount } from '../bridge/types';
import { KIND_LABEL, cleanTotp, elyProblem, failureActions, formatLeft, headLayer, msStart, offlineNote, playableNick, shortUrl, splitCode, vordaAccount } from './gameAuth';

const offline = (name: string): GameAccount => ({ id: 'off-' + name.toLowerCase(), kind: 'offline', name, uuid: 'u', skinUrl: null, capeUrl: null, slim: false, active: false, stale: false });

describe('game auth', () => {
  it('offers to play under the VORDA nickname when there is no licence', () => {
    const actions = failureActions('no-license');
    expect(actions[0]).toEqual({ kind: 'vorda', label: 'Играть под ником VORDA' });
    expect(actions.some((a) => a.kind === 'elyby')).toBe(true);
    for (const code of ['no-license', 'child', 'not-approved', 'config', 'region', 'banned'] as const)
      expect(failureActions(code).some((a) => (a.kind as string) === 'offline' || a.label.includes('по нику'))).toBe(false);
  });

  it('shows old offline nicknames as VORDA accounts', () => {
    expect(KIND_LABEL.offline).toBe('Без лицензии · ник VORDA');
    const accounts = [offline('OldNick'), offline('player_ua')];
    expect(vordaAccount(accounts, 'Player_UA')?.id).toBe('off-player_ua');
    expect(vordaAccount([offline('OldNick')], 'Player_UA')).toBeNull();
    expect(vordaAccount(accounts, null)).toBeNull();
    expect(offlineNote(offline('Player_UA'), 'player_ua')).toBe('Без лицензии · ник VORDA');
    expect(offlineNote(offline('OldNick'), 'Player_UA')).toBe('Без лицензии · старый ник');
  });

  it('points children to Microsoft family and Xbox-less accounts to xbox.com', () => {
    expect(failureActions('child')[0]).toMatchObject({ kind: 'url', url: 'https://account.microsoft.com/family' });
    expect(failureActions('no-xbox')[0]).toMatchObject({ kind: 'url' });
    expect(failureActions('expired')).toEqual([{ kind: 'retry', label: 'Получить новый код' }]);
    expect(failureActions(undefined)[0].kind).toBe('retry');
    // 802B9F31: окно Microsoft не дошло до конца — первым предлагаем вход кодом, потом окно заново.
    expect(failureActions('window').map((x) => x.kind)).toEqual(['code', 'retry']);
  });

  it('formats the code and the timer', () => {
    expect(splitCode('abcd2345')).toEqual(['ABCD', '2345']);
    expect(splitCode('AB-CD-23')).toEqual(['ABCD', '23']);
    expect(formatLeft(14 * 60_000 + 32_100)).toBe('14:33');
    expect(formatLeft(-5)).toBe('0:00');
    expect(shortUrl('https://www.microsoft.com/link?otc=ABCD')).toBe('microsoft.com/link');
    expect(shortUrl('nonsense')).toBe('microsoft.com/link');
  });

  it('validates Ely.by input', () => {
    expect(cleanTotp(' 12 34-56 ')).toBe('123456');
    expect(cleanTotp('123456789')).toBe('12345678');
    expect(elyProblem('', 'x')).not.toBeNull();
    expect(elyProblem('a', '')).not.toBeNull();
    expect(elyProblem('a', 'b')).toBeNull();
  });

  it('knows which VORDA nicknames are playable', () => {
    expect(playableNick('Player_UA')).toBe(true);
    expect(playableNick('Игрок')).toBe(false);
    expect(playableNick(null)).toBe(false);
  });

  it('cuts the face out of a skin', () => {
    expect(headLayer(32, 'face')).toBe('background-size:256px auto;background-position:-32px -32px');
    expect(headLayer(32, 'hat')).toBe('background-size:256px auto;background-position:-160px -32px');
  });
  it('shows the device code or the login.live.com window (L20)', () => {
    const now = Date.parse('2026-11-22T10:00:00.000Z');
    // Свой client id VORDA — код устройства с таймером.
    expect(msStart({ code: 'ABCD2345', url: 'https://www.microsoft.com/link?otc=ABCD2345', expiresAt: '2026-11-22T10:15:00.000Z', interval: 5, window: false }, now)).toEqual({
      userCode: 'ABCD2345',
      verifyUrl: 'https://www.microsoft.com/link?otc=ABCD2345',
      expiresIn: 900,
      interval: 5,
    });
    // Без своего id ядро открыло окно входа: кода и таймера нет.
    expect(msStart({ code: '', url: '', expiresAt: '2026-11-22T10:30:00.000Z', interval: 2, window: true }, now)).toEqual({ userCode: '', verifyUrl: '', expiresIn: 0, interval: 2, window: true });
    // Старое ядро без interval и window — как раньше.
    expect(msStart({ code: 'ABCD2345', url: 'u', expiresAt: '2026-11-22T10:01:00.000Z' }, now).interval).toBe(5);
    expect(() => msStart(null, now)).toThrow();
    expect(() => msStart({ code: '', url: '', expiresAt: 'x' }, now)).toThrow();
  });
});
