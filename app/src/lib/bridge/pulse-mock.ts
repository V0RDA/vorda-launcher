// Пульс сборки в браузерном моке: Immortal тормозит из-за Create. Подключается в mock.ts только во внутренней сборке
// (VITE_VORDA_PULSE=1) — в публичном mock-*.js ни команд, ни текстов Пульса нет (аудит R2-2).
import type * as T from './types';

type PulseCmd = 'pulse_status' | 'pulse_apply' | 'pulse_undo' | 'pulse_dismiss';
export type PulseMockHandlers = { [K in PulseCmd]: (a: T.CmdArgs<K>) => Promise<T.CmdResult<K>> | T.CmdResult<K> };

const pulseApplied = new Map<string, T.PulseAction['id']>();
const pulseHidden = new Set<string>();
function status(slug: string): T.PulseStatus {
  if (slug !== 'immortal') return { report: null, advice: null, history: [], card: false, canUndo: false };
  // как в ядре: отчёт последней игры тот же, применённый совет просто уходит из списка
  const laggy = true;
  const done = pulseApplied.get(slug);
  const sessions: T.PulseSession[] = [62, 58, 71, 44, 39, 66].map((fps, i) => ({
    at: new Date(Date.now() - (6 - i) * 86_400_000).toISOString(),
    minutes: [35, 80, 22, 64, 51, 40][i],
    avgFps: fps,
    normalFps: 95,
    minFps: Math.round(fps / 3),
    avgMspt: 18 + i,
    fpsLagSeconds: [8, 15, 0, 120, 210, 4][i],
    tpsLagSeconds: i === 4 ? 30 : 0,
    laggy: fps < 50,
    top: fps < 50 ? { id: 'create', jar: 'create-1.20.1-6.0.4.jar', frame: i === 4 ? 0.38 : 0.31, tick: 0.12, kind: 'render' } : { id: 'jei', jar: 'jei.jar', frame: 0.06, tick: 0, kind: 'render' },
    kinds: { render: 0.6, gpu: 0.1, ticks: 0.1, world: 0.05, entities: 0.12, gc: 0.03 },
    applied: null,
  }));
  // последняя сессия — с лагами (её показывает карточка)
  sessions.push({ ...sessions[4], at: new Date().toISOString() });
  const actions: T.PulseAction[] = (
    [
        { id: 'boost', title: 'Включить FPS-бустер', detail: 'Моды производительности отдельным слоем: файлы сборки не меняются. Если станет хуже — бустер выключится сам.', primary: true },
        { id: 'disable', title: 'Выключить Create', detail: 'Если мод добавляет блоки или предметы, без него они пропадут из миров. Перед выключением лаунчер сохранит снимок сборки и последнего мира.', primary: false, file: 'create-1.20.1-6.0.4.jar', worldRisk: true },
      ] as T.PulseAction[]
  )
    .filter((a) => a.id !== done && !(done === 'disable'))
    .map((a, i) => ({ ...a, primary: i === 0 }));
  return {
    report: { updatedAt: sessions[6].at, sessionSeconds: 3060, overheadPct: 0.21, samples: { render: 4200, server: 900 }, modVersion: '1.3.2' },
    advice: {
      laggy,
      enoughData: true,
      lagSeconds: laggy ? 240 : 0,
      fpsLagSeconds: laggy ? 210 : 0,
      tpsLagSeconds: laggy ? 30 : 0,
      avgFps: 39,
      normalFps: 95,
      minFps: 13,
      worstMspt: 140,
      gcShare: 0.03,
      gpuShare: 0.1,
      culprit: laggy ? { id: 'create', name: 'Create', file: 'create-1.20.1-6.0.4.jar', share: 0.38, percent: 38, where: 'frame', kind: 'render', kindLabel: 'рендер', role: 'mod', requiredBy: [], clientOnly: false } : null,
      actions,
      explain: laggy ? 'FPS проседал примерно 210 с (до 13, обычно около 95). Больше всего времени забирал Create — 38 % времени кадра (рендер).' : 'Игра шла ровно — лагов не было.',
      aiPrompt: 'Объясни простыми словами, почему тормозила моя сборка Minecraft 1.20.1 (forge), и что лучше сделать. Данные Пульса: FPS проседал примерно 210 с (до 13, обычно около 95). Больше всего времени забирал Create — 38 % времени кадра (рендер).',
    },
    history: sessions,
    card: laggy && !done && !pulseHidden.has(slug),
    canUndo: pulseApplied.has(slug),
  };
}

/** После игры в мок-сборке: событие 'pulse', если она тормозила. */
export function pulseMockAfterGame(slug: string): T.PulseEvent | null {
  const s = status(slug);
  return s.advice?.laggy && s.card ? { slug, lagSeconds: 240, top: s.history.at(-1)?.top ?? null } : null;
}

export function pulseMock(deps: { wait: (ms: number) => Promise<unknown>; boost: (slug: string) => void }): { handlers: PulseMockHandlers } {
  return {
    handlers: {
      pulse_status: ({ slug }) => status(slug),
      pulse_apply: async ({ slug, action }) => {
        await deps.wait(900);
        const a = status(slug).advice?.actions.find((x) => x.id === action);
        if (!a) throw new Error('Этот совет уже неактуален — открой Пульс заново.');
        pulseApplied.set(slug, action);
        if (action === 'boost') deps.boost(slug);
        return { ok: true, message: 'Готово — ' + a.title + '.', snapshotId: 'snap-pulse' };
      },
      pulse_undo: async ({ slug }) => {
        await deps.wait(600);
        if (!pulseApplied.delete(slug)) throw new Error('Откатывать нечего: изменений не было.');
        return 'snap-pulse';
      },
      pulse_dismiss: ({ slug }) => void pulseHidden.add(slug),
    },
  };
}
