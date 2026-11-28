// Вход и регистрация (ТЗ §7): проверки полей, человеческие ошибки с кнопкой-действием,
// шаги регистрации как конечный автомат.
import type { AuthErrorCode } from '../bridge/types';

export type AuthAction = 'resend' | 'reset_password' | 'to_login' | 'to_register' | 'retry' | 'edit_email' | 'device_login';

export interface HumanError {
  title: string;
  text: string;
  action: { id: AuthAction; label: string } | null;
}

export function authError(code: AuthErrorCode, retryAfter?: number): HumanError {
  switch (code) {
    case 'bad_credentials':
      return { title: 'Пароль не подошёл', text: 'Проверь раскладку и Caps Lock. Если не помнишь пароль — сбрось его на сайте.', action: { id: 'reset_password', label: 'Сбросить пароль на сайте' } };
    case 'email_not_found':
      return { title: 'Такой почты нет', text: 'На эту почту аккаунт VORDA не заведён. Можно создать его за минуту.', action: { id: 'to_register', label: 'Создать аккаунт' } };
    case 'email_taken':
      return { title: 'Эта почта уже занята', text: 'Аккаунт с такой почтой уже есть — просто войди в него.', action: { id: 'to_login', label: 'Войти с этой почтой' } };
    case 'email_invalid':
      return { title: 'Почта написана с ошибкой', text: 'Нужен адрес вида name@mail.ru.', action: { id: 'edit_email', label: 'Исправить почту' } };
    case 'code_invalid':
      return { title: 'Код не подошёл', text: 'Сверь 6 цифр из последнего письма. Старые коды больше не работают.', action: { id: 'resend', label: 'Отправить код ещё раз' } };
    case 'code_expired':
      return { title: 'Код устарел', text: 'Код действует 15 минут. Пришлём новый.', action: { id: 'resend', label: 'Отправить код ещё раз' } };
    case 'link_already_used':
      return {
        title: 'Почта уже подтверждена',
        text: 'Ты уже открыл ссылку из письма — аккаунт готов. Код больше не нужен: просто войди с почтой и паролем.',
        action: { id: 'to_login', label: 'Войти' },
      };
    case 'nick_taken':
      return { title: 'Ник уже занят', text: 'Попробуй добавить цифры или подчёркивание.', action: null };
    case 'nick_invalid':
      return { title: 'Ник не подходит', text: 'Ник — от 3 до 16 символов: латиница, цифры и «_».', action: null };
    case 'password_weak':
      return { title: 'Пароль слишком простой', text: 'Нужно минимум 8 символов, буквы и цифры.', action: null };
    case 'rate_limited': {
      const s = retryAfter ?? 60;
      return { title: 'Слишком много попыток', text: `Подожди ${s} с и попробуй снова.`, action: null };
    }
    case 'offline':
      return { title: 'Нет связи с VORDA', text: 'Проверь интернет. Если он есть — сайт мог прилечь, попробуй через минуту.', action: { id: 'retry', label: 'Повторить' } };
    default:
      return { title: 'Сервер не ответил', text: 'Это не твоя ошибка. Попробуй ещё раз или войди через сайт.', action: { id: 'device_login', label: 'Войти через сайт' } };
  }
}

export function validEmail(s: string): boolean {
  return /^[^\s@]+@[^\s@]+\.[^\s@]{2,}$/.test(s.trim());
}

/** Игровой офлайн-ник и ник VORDA: 3–16 символов, латиница, цифры, «_». */
export function validNick(s: string): boolean {
  return /^[A-Za-z0-9_]{3,16}$/.test(s);
}

export function nickProblem(s: string): string | null {
  if (s.length === 0) return null;
  if (s.length < 3) return 'Минимум 3 символа';
  if (s.length > 16) return 'Максимум 16 символов';
  if (/[А-Яа-яЁё]/.test(s)) return 'Только латиница: Minecraft не понимает кириллицу в нике';
  if (!/^[A-Za-z0-9_]+$/.test(s)) return 'Только буквы, цифры и «_»';
  return null;
}

export function passwordScore(s: string): 0 | 1 | 2 | 3 {
  if (s.length < 8) return 0;
  let k = 0;
  if (/[a-zа-я]/.test(s) && /[A-ZА-Я]/.test(s)) k++;
  if (/\d/.test(s)) k++;
  if (/[^A-Za-zА-Яа-я0-9]/.test(s) || s.length >= 12) k++;
  return Math.max(1, k) as 1 | 2 | 3;
}

export function passwordOk(s: string): boolean {
  return s.length >= 8 && /\d/.test(s) && /[A-Za-zА-Яа-я]/.test(s);
}

export const CODE_LEN = 6;
export function cleanCode(s: string): string {
  return s.replace(/\D/g, '').slice(0, CODE_LEN);
}

/* ---------- Шаги регистрации ---------- */
export type RegStep = 'email' | 'code' | 'nick' | 'password' | 'consent' | 'done';
// Код из письма — последним: сайт отправляет его только после ника, пароля и согласия (BRIDGE §11)
export const REG_STEPS: RegStep[] = ['email', 'nick', 'password', 'consent', 'code'];
export const REG_LABEL: Record<RegStep, string> = {
  email: 'Почта',
  code: 'Код из письма',
  nick: 'Ник',
  password: 'Пароль',
  consent: 'Согласие',
  done: 'Готово',
};

export function nextStep(s: RegStep): RegStep {
  const i = REG_STEPS.indexOf(s);
  return i < 0 || i === REG_STEPS.length - 1 ? 'done' : REG_STEPS[i + 1];
}
export function prevStep(s: RegStep): RegStep | null {
  const i = REG_STEPS.indexOf(s);
  return i <= 0 ? null : REG_STEPS[i - 1];
}

export interface RegData {
  email: string;
  code: string;
  nick: string;
  password: string;
  consent: boolean;
}

/** Можно ли нажать «Дальше» на шаге. */
export function canAdvance(step: RegStep, d: RegData): boolean {
  switch (step) {
    case 'email':
      return validEmail(d.email);
    case 'code':
      return d.code.length === CODE_LEN;
    case 'nick':
      return validNick(d.nick);
    case 'password':
      return passwordOk(d.password);
    case 'consent':
      return d.consent;
    default:
      return false;
  }
}

/** Куда вернуть пользователя при ошибке сервера. */
export function stepForError(code: AuthErrorCode): RegStep | null {
  switch (code) {
    case 'email_invalid':
    case 'email_taken':
      return 'email';
    case 'code_invalid':
    case 'code_expired':
      return 'code';
    case 'nick_taken':
    case 'nick_invalid':
      return 'nick';
    case 'password_weak':
      return 'password';
    default:
      return null;
  }
}
