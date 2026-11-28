// Логика входа игровых аккаунтов (Microsoft, Ely.by, VORDA): тексты, действия по ошибкам, код и таймер.
// VORDA — способ без лицензии: игра под ником аккаунта VORDA (в ядре это офлайн-аккаунт, kind 'offline').
import type { DeviceCode, GameAccount, GameAccountKind, GameAuthFailureCode } from '../bridge/types';

export const ELY = {
  register: 'https://account.ely.by/register',
  forgot: 'https://account.ely.by/forgot-password',
  site: 'https://ely.by',
  skins: 'https://ely.by/skins',
} as const;

export const KIND_LABEL: Record<GameAccountKind, string> = {
  microsoft: 'Лицензия Microsoft',
  elyby: 'Ely.by',
  offline: 'Без лицензии · ник VORDA',
};

export const VORDA_HINT = 'Без лицензии — играешь под ником VORDA: друзья, свой мир через VORDA Link, одиночная игра и серверы без лицензии';

/** Офлайн-аккаунт игрока — тот, чей ник совпадает с ником VORDA (без учёта регистра). */
export function vordaAccount(accounts: GameAccount[], vordaNick: string | null | undefined): GameAccount | null {
  if (!vordaNick) return null;
  return accounts.find((a) => a.kind === 'offline' && a.name.toLowerCase() === vordaNick.toLowerCase()) ?? null;
}

/** Подпись офлайн-аккаунта: ник VORDA — «Без лицензии · ник VORDA», другой ник (заведён раньше) — «Без лицензии · старый ник». */
export function offlineNote(a: GameAccount, vordaNick: string | null | undefined): string {
  return vordaNick && a.name.toLowerCase() === vordaNick.toLowerCase() ? 'Без лицензии · ник VORDA' : 'Без лицензии · старый ник';
}

/** Что предложить игроку после ошибки входа. */
export type FailureAction =
  | { kind: 'vorda'; label: string }
  | { kind: 'url'; label: string; url: string }
  | { kind: 'retry'; label: string }
  /** Вход Microsoft кодом устройства (microsoft.com/link) вместо окна. */
  | { kind: 'code'; label: string }
  | { kind: 'elyby'; label: string };

export function failureActions(code: GameAuthFailureCode | undefined): FailureAction[] {
  switch (code) {
    case 'no-license':
      return [
        { kind: 'vorda', label: 'Играть под ником VORDA' },
        { kind: 'elyby', label: 'Войти через Ely.by' },
        { kind: 'url', label: 'Купить Minecraft', url: 'https://www.minecraft.net/store/minecraft-java-bedrock-edition-pc' },
      ];
    case 'no-xbox':
      return [
        { kind: 'url', label: 'Создать профиль Xbox', url: 'https://www.xbox.com/live' },
        { kind: 'retry', label: 'Попробовать снова' },
      ];
    case 'child':
      return [
        { kind: 'url', label: 'Открыть семью Microsoft', url: 'https://account.microsoft.com/family' },
        { kind: 'vorda', label: 'Пока играть под ником VORDA' },
      ];
    case 'age-check':
      return [
        { kind: 'url', label: 'Пройти проверку на xbox.com', url: 'https://www.xbox.com/live' },
        { kind: 'retry', label: 'Попробовать снова' },
      ];
    case 'no-profile':
      return [
        { kind: 'url', label: 'Выбрать ник на minecraft.net', url: 'https://www.minecraft.net/msaprofile/mygames/editprofile' },
        { kind: 'retry', label: 'Попробовать снова' },
      ];
    case 'not-approved':
    case 'config':
      return [
        { kind: 'vorda', label: 'Играть под ником VORDA' },
        { kind: 'elyby', label: 'Войти через Ely.by' },
      ];
    case 'window':
      return [
        { kind: 'code', label: 'Войти кодом' },
        { kind: 'retry', label: 'Открыть окно снова' },
      ];
    case 'region':
    case 'banned':
      return [{ kind: 'vorda', label: 'Играть под ником VORDA' }];
    default:
      return [{ kind: 'retry', label: 'Получить новый код' }];
  }
}

/** Через сколько показать «Окно зависло? Войди кодом», пока ждём вход в окне Microsoft. */
export const WINDOW_HINT_AFTER_MS = 45_000;

/** Ожидание входа Microsoft от ядра (`GameAccounts.pending`). `window` — запасной вход в окне login.live.com (L20). */
export interface MsPending {
  code: string;
  url: string;
  expiresAt: string;
  interval?: number;
  window?: boolean;
}

/**
 * Что показать после `game_account_microsoft_start`: код устройства (свой client id VORDA)
 * или «войди в окне Microsoft» (запасной публичный клиент — кода и ссылки нет, окно открыло ядро).
 */
export function msStart(pending: MsPending | null | undefined, now = Date.now()): DeviceCode {
  if (!pending) throw 'Microsoft не выдал код входа. Попробуй ещё раз.';
  const interval = pending.interval ?? (pending.window ? 2 : 5);
  if (pending.window) return { userCode: '', verifyUrl: '', expiresIn: 0, interval, window: true };
  if (!pending.code) throw 'Microsoft не выдал код входа. Попробуй ещё раз.';
  return { userCode: pending.code, verifyUrl: pending.url, expiresIn: Math.max(0, Math.round((Date.parse(pending.expiresAt) - now) / 1000)), interval };
}

/** Код Microsoft читается группами по 4: ABCD-2345. */
export function splitCode(code: string): string[] {
  const clean = code.replace(/[^A-Za-z0-9]/g, '').toUpperCase();
  return clean.match(/.{1,4}/g) ?? [];
}

/** Оставшееся время «м:сс». */
export function formatLeft(ms: number): string {
  const s = Math.max(0, Math.ceil(ms / 1000));
  return `${Math.floor(s / 60)}:${String(s % 60).padStart(2, '0')}`;
}

/** Без схемы и хвоста — для подписи: «microsoft.com/link». */
export function shortUrl(url: string): string {
  try {
    const u = new URL(url);
    return u.hostname.replace(/^www\./, '') + u.pathname.replace(/\/$/, '');
  } catch {
    return 'microsoft.com/link';
  }
}

/** Код 2FA: только цифры, 6–8. */
export function cleanTotp(code: string): string {
  return code.replace(/\D/g, '').slice(0, 8);
}

export function elyProblem(login: string, password: string): string | null {
  if (!login.trim()) return 'Введи ник или почту Ely.by';
  if (!password) return 'Введи пароль';
  return null;
}

/** Ник VORDA подходит для игры, если это 3–16 символов [A-Za-z0-9_]. */
export function playableNick(nick: string | null | undefined): nick is string {
  return !!nick && /^[A-Za-z0-9_]{3,16}$/.test(nick);
}

/** Стиль слоя головы из развёртки скина 64×64 (или 64×32): лицо 8×8 в (8,8), второй слой — в (40,8). */
export function headLayer(size: number, layer: 'face' | 'hat'): string {
  const k = size / 8;
  const x = layer === 'face' ? 8 : 40;
  return `background-size:${64 * k}px auto;background-position:-${x * k}px -${8 * k}px`;
}
