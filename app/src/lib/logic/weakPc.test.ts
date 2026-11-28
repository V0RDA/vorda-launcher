import { describe, expect, it } from 'vitest';
import { offerLightMode, WEAK_PC_SNOOZE_MS, type WeakPcInput } from './weakPc';

const base: WeakPcInput = { weakSystem: true, measured: 'balance', gfx: 'auto', motion: true, snoozedAt: null, now: 1_800_000_000_000 };

describe('табличка «слабый компьютер»', () => {
  it('слабое железо или низкий FPS интерфейса, анимации включены — предлагаем', () => {
    expect(offerLightMode(base)).toBe(true);
    expect(offerLightMode({ ...base, weakSystem: false, measured: 'low' })).toBe(true);
  });
  it('нормальный ПК — не предлагаем', () => {
    expect(offerLightMode({ ...base, weakSystem: false, measured: 'beauty' })).toBe(false);
    expect(offerLightMode({ ...base, weakSystem: false, measured: null })).toBe(false);
  });
  it('уже легко (без анимаций и «Для слабых ПК» или «Авто», выбравшее слабый) — не предлагаем', () => {
    expect(offerLightMode({ ...base, motion: false, gfx: 'low' })).toBe(false);
    expect(offerLightMode({ ...base, motion: false, gfx: 'auto', measured: 'low' })).toBe(false);
    // анимаций нет, но графика «Красиво» — стекло и сцена ещё нагружают слабую видеокарту
    expect(offerLightMode({ ...base, motion: false, gfx: 'beauty' })).toBe(true);
  });
  it('«Не сейчас» — молчим 14 дней, потом снова', () => {
    expect(offerLightMode({ ...base, snoozedAt: base.now - 1000 })).toBe(false);
    expect(offerLightMode({ ...base, snoozedAt: base.now - WEAK_PC_SNOOZE_MS - 1 })).toBe(true);
  });
});
