// Пульс сборки: команды ядра pulse_* (src-tauri/src/pulse.rs). Подключается в tauri.ts только во внутренней сборке
// (VITE_VORDA_PULSE=1) — в публичном tauri-*.js команд Пульса нет (аудит R2-2, как watch_* в R2-1).
import type * as T from './types';

type Call = <R>(cmd: string, args?: Record<string, unknown>) => Promise<R>;
type PulseCmd = 'pulse_status' | 'pulse_apply' | 'pulse_undo' | 'pulse_dismiss';
type Handlers = { [K in PulseCmd]: (a: T.CmdArgs<K>) => Promise<T.CmdResult<K>> };

export function pulseTauri(call: Call): Handlers {
  return {
    pulse_status: ({ slug }) => call('pulse_status', { slug }),
    pulse_apply: ({ slug, action }) => call('pulse_apply', { slug, action }),
    pulse_undo: ({ slug }) => call('pulse_undo', { slug }),
    pulse_dismiss: ({ slug }) => call('pulse_dismiss', { slug }),
  };
}

/** Поле pulse в событии ядра vorda:game (closed без краша) → событие интерфейса 'pulse': игра тормозила. */
export function pulseFromGame(g: { phase: string; slug: string; crash?: unknown; pulse?: { lagSeconds: number; top: T.PulseModShare | null } }): T.PulseEvent | null {
  return g.phase === 'closed' && !g.crash && g.pulse ? { slug: g.slug, lagSeconds: g.pulse.lagSeconds, top: g.pulse.top } : null;
}
