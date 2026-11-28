import { describe, expect, it } from 'vitest';
import { authError, canAdvance, cleanCode, nextStep, nickProblem, passwordOk, prevStep, stepForError, validEmail, validNick } from './auth';

describe('проверки полей', () => {
  it('почта', () => {
    expect(validEmail('a@b.ru')).toBe(true);
    expect(validEmail('a@b')).toBe(false);
    expect(validEmail('плохо')).toBe(false);
  });
  it('ник 3–16', () => {
    expect(validNick('Steve')).toBe(true);
    expect(validNick('ab')).toBe(false);
    expect(validNick('a'.repeat(17))).toBe(false);
    expect(validNick('Стив')).toBe(false);
    expect(nickProblem('Стив')).toMatch(/латиница/i);
    expect(nickProblem('')).toBeNull();
  });
  it('пароль и код', () => {
    expect(passwordOk('abcdefg1')).toBe(true);
    expect(passwordOk('abcdefgh')).toBe(false);
    expect(cleanCode('12 34-56 7')).toBe('123456');
  });
});

describe('ошибки — человеческим языком и с действием', () => {
  it('ссылка из письма уже открыта → просто войти', () => {
    const e = authError('link_already_used');
    expect(e.text).toMatch(/просто войди/);
    expect(e.action?.id).toBe('to_login');
  });
  it('неверный код → отправить ещё раз', () => expect(authError('code_invalid').action?.label).toBe('Отправить код ещё раз'));
  it('неверный пароль → сброс на сайте', () => expect(authError('bad_credentials').action?.id).toBe('reset_password'));
  it('лимит показывает время', () => expect(authError('rate_limited', 42).text).toMatch(/42/));
});

describe('шаги регистрации', () => {
  it('порядок', () => {
    expect(nextStep('email')).toBe('nick');
    expect(nextStep('consent')).toBe('code');
    expect(nextStep('code')).toBe('done');
    expect(prevStep('email')).toBeNull();
    expect(prevStep('nick')).toBe('email');
    expect(prevStep('code')).toBe('consent');
  });
  it('кнопка «Дальше»', () => {
    const d = { email: 'a@b.ru', code: '12345', nick: 'ok_nick', password: 'abcdefg1', consent: false };
    expect(canAdvance('email', d)).toBe(true);
    expect(canAdvance('code', d)).toBe(false);
    expect(canAdvance('consent', d)).toBe(false);
  });
  it('ошибка возвращает на нужный шаг', () => {
    expect(stepForError('nick_taken')).toBe('nick');
    expect(stepForError('code_expired')).toBe('code');
    expect(stepForError('server')).toBeNull();
  });
});
