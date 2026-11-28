// «У тебя слабый компьютер — советуем выключить анимации» (решение владельца 27.11). Предлагаем, если ядро считает
// ПК слабым (RAM < 7,5 ГБ или < 4 потоков) или замер FPS интерфейса дал «слабый», а анимации или красивая графика
// ещё включены. «Не сейчас» — снова не раньше чем через 14 дней.
import type { Gfx } from '../bridge/types';

export const WEAK_PC_KEY = 'vorda.ui.weakpc';
export const WEAK_PC_SNOOZE_MS = 14 * 24 * 3600 * 1000;

export interface WeakPcInput {
  /** system_info.weak */
  weakSystem: boolean;
  /** замер FPS интерфейса: 'low' — меньше 40 кадров */
  measured: 'low' | 'balance' | 'beauty' | null;
  gfx: Gfx;
  /** анимации сейчас идут (perf.motion) */
  motion: boolean;
  /** когда нажали «Не сейчас» (мс) или null */
  snoozedAt: number | null;
  now: number;
}

export function offerLightMode(i: WeakPcInput): boolean {
  if (!i.weakSystem && i.measured !== 'low') return false;
  if (i.snoozedAt !== null && i.now - i.snoozedAt < WEAK_PC_SNOOZE_MS) return false;
  // уже легко: анимаций нет и графика «Для слабых ПК» (или «Авто», которое само выбрало «слабый»)
  const lightGfx = i.gfx === 'low' || (i.gfx === 'auto' && i.measured === 'low');
  return i.motion || !lightGfx;
}
