import { describe, expect, it } from 'vitest';
import { IDLE_MS, nextCheckIn, sleepReason } from './sleep';

const base = { enabled: true, hidden: false, gameRunning: false, lastInput: 0, now: 1000 };
describe('режим сна', () => {
  it('бодрствует при свежем вводе', () => expect(sleepReason(base)).toBeNull());
  it('засыпает через 60 с без ввода', () => expect(sleepReason({ ...base, now: IDLE_MS })).toBe('idle'));
  it('скрытое окно и игра усыпляют всегда', () => {
    expect(sleepReason({ ...base, enabled: false, hidden: true })).toBe('hidden');
    expect(sleepReason({ ...base, enabled: false, gameRunning: true })).toBe('game');
  });
  it('выключенный режим не засыпает по простою', () => expect(sleepReason({ ...base, enabled: false, now: IDLE_MS * 3 })).toBeNull());
  it('один таймер до момента сна', () => {
    expect(nextCheckIn({ ...base, now: 10_000 })).toBe(IDLE_MS - 10_000);
    expect(nextCheckIn({ ...base, gameRunning: true })).toBeNull();
  });
  it('L14: «Вернуться в лаунчер» во время игры — не спит из-за игры, но засыпает по простою и в скрытом окне', () => {
    const awake = { ...base, gameRunning: true, gameAwake: true };
    expect(sleepReason(awake)).toBeNull();
    expect(sleepReason({ ...awake, now: IDLE_MS })).toBe('idle');
    expect(sleepReason({ ...awake, hidden: true })).toBe('hidden');
    expect(nextCheckIn({ ...awake, now: 10_000 })).toBe(IDLE_MS - 10_000);
  });
});
