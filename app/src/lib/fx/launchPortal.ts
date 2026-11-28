// Какой портал запуска играть на главной (28.11). Владелец: «уменьшение движения» в Windows значит «спокойнее»,
// а не «выключено» — персонаж должен провалиться в портал. Совсем коротко (вспышка 0,4 с) — только если игрок сам
// выбрал в настройках лаунчера «Меньше движения».
export type PortalMode = 'full' | 'calm' | 'short';

/**
 * @param motion — perf.motion: системное «уменьшение движения» выключено или «Движение: полностью» в лаунчере
 * @param rich — perf.rich: не «Для слабых ПК»
 * @param choice — prefs.v.motion: 'system' | 'full' | 'reduced'
 */
export function launchPortal(motion: boolean, rich: boolean, choice: string): PortalMode {
  if (choice === 'reduced') return 'short';
  return motion && rich ? 'full' : 'calm';
}
