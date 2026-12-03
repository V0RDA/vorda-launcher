// «Задания» 2.0: адаптер к сайту через vorda_api (белый список ядра — src-tauri/src/account.rs route_allowed) и команды
// ядра испытаний (trial_start / trial_current — src-tauri/src/trial.rs).
import type * as Q from './quests2';

type Api = <R>(method: 'GET' | 'POST' | 'PUT' | 'DELETE', route: string, body?: object) => Promise<{ status: number; data: R }>;
type Call = <R>(cmd: string, args?: Record<string, unknown>) => Promise<R>;
type Handlers = { [K in keyof Q.Quests2Commands]: (a: Q.Quests2Commands[K][0]) => Promise<Q.Quests2Commands[K][1]> };

const err = (d: unknown, fallback: string) => (d && typeof d === 'object' && typeof (d as { error?: unknown }).error === 'string' ? (d as { error: string }).error : fallback);
const codeOf = (d: unknown) => (d && typeof d === 'object' && typeof (d as { code?: unknown }).code === 'string' ? (d as { code: string }).code : '');

export function quests2Tauri(call: Call, api: Api): Handlers {
  const post = async (route: string, body: object): Promise<Q.DuoResult> => {
    const r = await api('POST', route, body).catch(() => ({ status: 0, data: { error: 'Нет связи с сайтом. Попробуй ещё раз.' } }));
    return r.status === 200 ? { ok: true } : { ok: false, code: codeOf(r.data) || String(r.status), message: err(r.data, 'Не получилось. Попробуй ещё раз.') };
  };
  return {
    async duo_get() {
      const r = await api<Q.DuoView>('GET', 'duo').catch(() => null);
      return r && r.status === 200 && Array.isArray(r.data?.contracts) ? r.data : null;
    },
    duo_invite: (a) => post('duo/invite', a),
    duo_answer: (a) => post('duo/answer', a),
    duo_cancel: (a) => post('duo/cancel', a),
    duo_looking: (a) => post('duo/looking', a),
    duo_claim: () => post('duo/claim', {}),
    async trials_get() {
      const r = await api<Q.TrialsView>('GET', 'trials').catch(() => null);
      return r && r.status === 200 && r.data?.trial ? r.data : null;
    },
    trial_start: (a) => call<Q.TrialRun>('trial_start', { id: a.id }),
    trial_current: () => call<Q.TrialRun | null>('trial_current'),
  };
}
