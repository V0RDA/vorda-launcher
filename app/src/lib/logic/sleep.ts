// Режим сна (ТЗ §2): чистая функция решения «спать или нет».

export const IDLE_MS = 60_000;

export type SleepReason = 'hidden' | 'game' | 'idle' | null;

export interface SleepInput {
  enabled: boolean; // «Режим сна» в центре управления
  hidden: boolean; // окно свёрнуто или скрыто
  gameRunning: boolean;
  /** L14: игрок сам вышел из сна, пока идёт игра («Вернуться в лаунчер») — игра не усыпляет до её закрытия */
  gameAwake?: boolean;
  lastInput: number;
  now: number;
}

export function sleepReason(s: SleepInput): SleepReason {
  // Скрытое окно и запущенная игра усыпляют всегда — это требование бюджета, а не настройка.
  if (s.hidden) return 'hidden';
  if (s.gameRunning && !s.gameAwake) return 'game';
  if (s.enabled && s.now - s.lastInput >= IDLE_MS) return 'idle';
  return null;
}

/** Через сколько мс проверить снова (один таймер вместо опроса). */
export function nextCheckIn(s: SleepInput): number | null {
  if (!s.enabled || s.hidden || (s.gameRunning && !s.gameAwake)) return null;
  return Math.max(250, IDLE_MS - (s.now - s.lastInput));
}
