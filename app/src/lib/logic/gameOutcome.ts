// L19 (22.11): чем закончился запуск. Вылет игры — только «crashed» без reason (ядро прислало closed с крашем).
// «crashed» с reason — игра не стартовала: обрыв скачивания, Java, OpenGL, аккаунт, моды. Такие исходы не помечают
// сборку «Может не запуститься» (L10) и не показывают старый разбор краша.
import type { GameState } from '$lib/bridge/types';

export type GameOutcome = 'crash' | 'download' | 'mods' | 'java' | 'failed' | null;

export function gameOutcome(g: GameState): GameOutcome {
  if (g.state !== 'crashed') return null;
  if (!g.reason) return 'crash';
  if (g.reason === 'download' || g.reason === 'mods' || g.reason === 'java') return g.reason;
  return 'failed';
}
