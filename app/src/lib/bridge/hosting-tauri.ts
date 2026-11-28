// Адаптер «Сервера 24/7» к сайту: всё через vorda_api (белый список ядра, src-tauri/src/account.rs) и
// site/lib/hosting.mjs + site/lib/hosting/console.mjs. Мир из сборки упаковывает ядро (hosting_world_pack).
import type * as H from './hosting';

type Api = <R>(method: 'GET' | 'POST' | 'PUT' | 'DELETE', route: string, body?: object) => Promise<{ status: number; data: R }>;
type Call = <R>(cmd: string, args?: Record<string, unknown>) => Promise<R>;
type Handlers = { [K in keyof H.HostingCommands]: (a: H.HostingCommands[K][0]) => Promise<H.HostingCommands[K][1]> };
type Raw = Record<string, unknown>;

const KOP = 100;
const v = (kop: unknown) => Math.round(Number(kop || 0) / KOP);
const err = (d: unknown, fallback: string) => (d && typeof d === 'object' && typeof (d as { error?: unknown }).error === 'string' ? (d as { error: string }).error : fallback);
const STATES: H.HostState[] = ['creating', 'starting', 'running', 'stopping', 'sleeping', 'error'];
const STAGES = ['vm', 'boot', 'install', 'launch', 'ready', 'problem', 'failed'];

/** Ответ сайта ownerView → то, что видит интерфейс */
export function serverOf(x: Raw): H.HostServer {
  const plan = (x.plan ?? {}) as Raw;
  const spec = (x.spec ?? {}) as Raw;
  const pack = (spec.pack ?? null) as Raw | null;
  return {
    id: String(x.id),
    name: String(x.name ?? 'Сервер'),
    state: (STATES as string[]).includes(String(x.state)) ? (x.state as H.HostState) : 'error',
    stage: STAGES.includes(String(x.stage)) ? (x.stage as H.HostStage) : null,
    error: typeof x.error === 'string' ? x.error : null,
    building: !!x.building,
    plan: { id: String(plan.id ?? ''), name: String(plan.name ?? ''), ram: Number(plan.ram ?? 0), players: Number(plan.players ?? 0), perHour: v(plan.perHour), perHourPlus: v(plan.perHourPlus) },
    perHour: v(x.perHour),
    playMinutes: Math.max(0, Number(x.playMinutes ?? 0)),
    minutesLeft: typeof x.minutesLeft === 'number' ? x.minutesLeft : null,
    freeMinutes: Number(x.freeMinutes ?? 0),
    unbilled: v(x.unbilled),
    address: typeof x.address === 'string' ? x.address : null,
    players: Number(x.players ?? 0),
    agentOnline: !!x.agentOnline,
    access: spec.access === 'everyone' ? 'everyone' : 'friends',
    minecraft: typeof spec.minecraft === 'string' ? spec.minecraft : null,
    core: typeof spec.core === 'string' ? spec.core : null,
    packName: pack && typeof pack.name === 'string' ? pack.name : null,
    suspended: !!x.suspended,
    storageUntil: typeof x.storageUntil === 'string' ? x.storageUntil : null,
    storageDays: Number(x.storageDays ?? 30),
    lastStartedAt: typeof x.lastStartedAt === 'string' ? x.lastStartedAt : null,
    createdAt: String(x.createdAt ?? ''),
    hoursLeft: Math.max(0, Number(x.hoursLeft ?? 0)),
    paidMinutes: Math.max(0, Number(x.paidMinutes ?? 0)),
    autoRenew: !!x.autoRenew,
    renewHours: Math.max(0, Number(x.renewHours ?? 0)),
    sleepKeepHours: Number(x.sleepKeepHours ?? 24),
    world: x.world && typeof (x.world as Raw).savedAt === 'string' ? { savedAt: String((x.world as Raw).savedAt), size: Math.max(0, Number((x.world as Raw).size ?? 0)) } : null,
    archived: !!x.archived,
    restoring: !!x.restoring,
  };
}
const jobOf = (x: Raw): H.HostJob => ({
  id: String(x.id),
  kind: x.kind as H.JobKind,
  state: (['queued', 'taken', 'done', 'failed'].includes(String(x.state)) ? x.state : 'failed') as H.HostJob['state'],
  error: typeof x.error === 'string' ? x.error : null,
  path: typeof x.path === 'string' ? x.path : null,
  command: typeof x.command === 'string' ? x.command : null,
  result: (x.result ?? null) as H.HostJob['result'],
});
const uploadOf = (x: Raw): H.WorldUpload => ({
  id: String(x.id),
  name: String(x.name ?? 'Мир'),
  size: Number(x.size ?? 0),
  chunks: Number(x.chunks ?? 0),
  chunk: Number(x.chunk ?? 256 * 1024),
  received: Number(x.received ?? 0),
  state: x.state as H.WorldUpload['state'],
  jobId: typeof x.jobId === 'string' ? x.jobId : null,
});
function fail<T>(status: number, data: unknown, fallback: string): H.HostResult<T> {
  const code = status === 402 ? 'short' : status === 503 || status === 429 ? 'busy' : status === 404 ? 'off' : 'error';
  // Сайт ждёт облако дольше, чем ядро ждёт сайт (20 с): это не «сайт недоступен», а «облако отвечает не сразу».
  const slow = status === 503 && /нет связи|не ответил|timed out/i.test(err(data, ''));
  return { ok: false, code, message: slow ? 'Облако отвечает не сразу — проверяем состояние сервера.' : err(data, fallback) };
}

export function hostingTauri(call: Call, api: Api): Handlers {
  const srv = (id: string, rest = '') => `hosting/servers/${encodeURIComponent(id)}${rest}`;
  return {
    async hosting_list() {
      const r = await api<Raw>('GET', 'hosting/servers');
      if (r.status === 404) return { enabled: false, items: [], balance: 0, plus: false };
      if (r.status >= 300) throw new Error(err(r.data, 'Список серверов не загрузился.'));
      const items = (Array.isArray(r.data.items) ? r.data.items : []) as Raw[];
      const bal = (r.data.balance ?? {}) as Raw;
      const t = r.data.trial as Raw | undefined;
      const trial = t && typeof t.ok === 'boolean' ? { ok: t.ok, why: typeof t.why === 'string' ? t.why : null, hours: Math.max(1, Number(t.hours ?? 2)) } : null;
      return { enabled: true, items: items.map(serverOf), balance: v(bal.total), plus: !!(r.data.plus as Raw | undefined)?.active, trial };
    },
    async hosting_create({ name, plan, minecraft, kind, core, items, pack, eula, requestId, hours, autoRenew, renewHours }) {
      // сайт проверяет spec строго (spec.mjs): ядро — только у модовых, сборка — только у modpack
      const spec = { kind, minecraft, items: items ?? [], ...(kind === 'custom' || kind === 'modpack' ? { core: core ?? null } : {}), ...(kind === 'modpack' ? { pack } : {}) };
      const r = await api<Raw>('POST', 'hosting/servers', { name, plan, eula, requestId, spec, ...(plan === 'trial' ? { trial: true } : { hours: hours ?? 1, autoRenew: !!autoRenew, ...(autoRenew ? { renewHours: renewHours ?? hours ?? 1 } : {}) }) });
      return r.status < 300 ? { ok: true, value: serverOf(r.data.server as Raw) } : fail(r.status, r.data, 'Сервер не создался.');
    },
    async hosting_get({ id }) {
      const r = await api<Raw>('GET', srv(id));
      if (r.status >= 300) throw new Error(err(r.data, 'Сервер не загрузился.'));
      return serverOf(r.data.server as Raw);
    },
    async hosting_start({ id }) {
      const r = await api<Raw>('POST', srv(id, '/start'), {});
      return r.status < 300 ? { ok: true, value: serverOf(r.data.server as Raw) } : fail(r.status, r.data, 'Сервер не проснулся.');
    },
    async hosting_stop({ id }) {
      const r = await api<Raw>('POST', srv(id, '/stop'), {});
      return r.status < 300 ? { ok: true, value: serverOf(r.data.server as Raw) } : fail(r.status, r.data, 'Сервер не уснул.');
    },
    async hosting_delete({ id }) {
      const r = await api<Raw>('DELETE', srv(id), { confirm: true });
      return r.status < 300 ? { ok: true, value: true } : fail(r.status, r.data, 'Сервер не удалился.');
    },
    async hosting_hours({ id, hours }) {
      const r = await api<Raw>('POST', srv(id, '/hours'), { hours });
      return r.status < 300 ? { ok: true, value: serverOf(r.data.server as Raw) } : fail(r.status, r.data, 'Часы не добавились.');
    },
    async hosting_renew({ id, on, hours }) {
      const r = await api<Raw>('PUT', srv(id, '/renew'), { on, ...(hours ? { hours } : {}) });
      return r.status < 300 ? { ok: true, value: serverOf(r.data.server as Raw) } : fail(r.status, r.data, 'Не сохранилось.');
    },
    async hosting_access({ id, access }) {
      const r = await api<Raw>('PUT', srv(id, '/access'), { access });
      return r.status < 300 ? { ok: true, value: serverOf(r.data.server as Raw) } : fail(r.status, r.data, 'Не сохранилось.');
    },
    async hosting_console({ id, after }) {
      const r = await api<Raw>('GET', srv(id, `/console?after=${Math.max(0, Math.floor(after))}`));
      if (r.status >= 300) throw new Error(err(r.data, 'Консоль не загрузилась.'));
      const lines = (Array.isArray(r.data.lines) ? r.data.lines : []) as Raw[];
      return {
        lines: lines.map((l) => ({ seq: Number(l.seq), at: String(l.at), text: String(l.text ?? '') })),
        last: Number(r.data.last ?? after),
        state: (STATES as string[]).includes(String(r.data.state)) ? (r.data.state as H.HostState) : 'error',
        agentOnline: !!r.data.agentOnline,
      };
    },
    async hosting_command({ id, command }) {
      const r = await api<Raw>('POST', srv(id, '/console'), { command });
      return r.status < 300 ? { ok: true, value: jobOf(r.data.job as Raw) } : fail(r.status, r.data, 'Команда не отправилась.');
    },
    async hosting_files(a) {
      const { id, ...body } = a;
      const r = await api<Raw>('POST', srv(id, '/files'), body);
      return r.status < 300 ? { ok: true, value: jobOf(r.data.job as Raw) } : fail(r.status, r.data, 'Сервер не принял запрос.');
    },
    async hosting_job({ id, job }) {
      const r = await api<Raw>('GET', srv(id, `/jobs/${encodeURIComponent(job)}`));
      if (r.status >= 300) throw new Error(err(r.data, 'Задание не найдено.'));
      return jobOf(r.data.job as Raw);
    },
    async hosting_world_last({ id }) {
      const r = await api<Raw>('GET', srv(id, '/world'));
      return r.status < 300 && r.data.upload ? uploadOf(r.data.upload as Raw) : null;
    },
    async hosting_world_begin({ id, name, size, sha256 }) {
      const r = await api<Raw>('POST', srv(id, '/world'), { name, size, sha256 });
      return r.status < 300 ? { ok: true, value: uploadOf(r.data.upload as Raw) } : fail(r.status, r.data, 'Перенос не начался.');
    },
    async hosting_world_part({ id, upload, n, data }) {
      const r = await api<Raw>('PUT', srv(id, `/world/${encodeURIComponent(upload)}`), { n, data });
      return r.status < 300 ? { ok: true, value: uploadOf(r.data.upload as Raw) } : fail(r.status, r.data, 'Часть мира не загрузилась.');
    },
    async hosting_world_done({ id, upload }) {
      const r = await api<Raw>('POST', srv(id, `/world/${encodeURIComponent(upload)}/done`), {});
      return r.status < 300 ? { ok: true, value: { upload: uploadOf(r.data.upload as Raw), job: jobOf(r.data.job as Raw) } } : fail(r.status, r.data, 'Мир не отправился на сервер.');
    },
    async hosting_world_cancel({ id, upload }) {
      await api('DELETE', srv(id, `/world/${encodeURIComponent(upload)}`), {});
    },
    hosting_world_pack: (a) => call<H.PackedWorld>('hosting_world_pack', a),
    hosting_world_chunk: (a) => call<string>('hosting_world_chunk', a),
    hosting_world_drop: async (a) => {
      await call('hosting_world_drop', a).catch(() => undefined);
    },
  };
}
