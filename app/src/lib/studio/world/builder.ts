// ИИ-строитель сцен (для всех: 5 сцен в сутки, с VORDA+ — 10; решение владельца 07.12): клиент договора API v1 — vorda-site, ветка ai-builder, services/ai-builder/API.md.
// В ядре — только общий `vorda_api` (токен лаунчера, ответ JSON); новых команд нет. Файл сцены — JSON с base64
// (`GET builder/scenes/<id>/file`): CSP лаунчера не пускает fetch к playvorda.ru, а картинку превью — пускает.
// Нет сервера, нет входа, старое ядро — status() даёт null, и панель показывает только заготовки.
import { isTauri } from '$lib/bridge';

/** budget_day — общий бюджет строителя на сегодня кончился; plus_required — только у старого сервера */
import type { Palette } from './palette';

/** plus_required и limit_month — только у старого сервера; limit_device — общий счёт компьютера, account_new — аккаунту меньше суток */
export type Reason = 'plus_required' | 'limit_day' | 'limit_month' | 'limit_device' | 'account_new' | 'budget_day' | 'busy' | 'no_funds' | 'down' | 'off' | null;
export type Limit = { used: number; limit: number; resetsAt: string };
export type Stage = 'queued' | 'plan' | 'build' | 'render' | 'critic' | 'export' | 'check' | 'done';
export type SceneStatus = 'queued' | 'running' | 'done' | 'failed' | 'canceled';

export interface SceneFileInfo {
  url: string;
  name: string;
  bytes: number;
  sha256: string;
  size: [number, number, number];
  blocks?: number;
  needsMods: string[];
  expiresAt: string;
  /** v2: отчёт машины рендера о проверке сцены (V2-FORMAT §5) */
  quality?: Quality | null;
}

export interface Quality {
  floating?: number;
  holes?: number;
  entrances?: number;
  unreachable?: number;
  dark?: number;
  chestsBlocked?: number;
  rooms?: number;
  furnished?: number;
}

export interface Scene {
  id: string;
  status: SceneStatus;
  stage: Stage;
  round: number;
  rounds: number;
  progress: number;
  text: string;
  position: number | null;
  prompt: string;
  title: string | null;
  score: number | null;
  createdAt: string;
  updatedAt?: string;
  preview: { url: string; width: number; height: number } | null;
  file: SceneFileInfo | null;
  error: { code: string; text: string } | null;
  refunded: boolean;
}

export interface BuilderStatus {
  enabled: boolean;
  plus: boolean;
  allowed: boolean;
  reason: Reason;
  /** Месячного лимита больше нет (month — только у старого сервера); plusDay — сколько в сутки с VORDA+ */
  limits: { day: Limit; month?: Limit | null; plusDay?: number; device?: { used: number; limit: number } | null };
  /** готовая фраза для игрока при allowed: false */
  text?: string | null;
  /** account_new: когда откроется */
  availableAt?: string | null;
  service: { state: 'ok' | 'busy' | 'no_funds' | 'down' | 'off'; queue: number; text: string | null };
  prompt: { min: number; max: number };
  active: Scene | null;
}

export interface SceneFile {
  name: string;
  bytes: number;
  sha256: string;
  /** base64 архива */
  data: string;
}

/** Ошибка API: текст можно показывать игроку как есть. */
export class BuilderError extends Error {
  constructor(
    message: string,
    public code: string,
    public status: number,
    public scene: Scene | null = null,
    public resetsAt: string | null = null,
  ) {
    super(message);
  }
}

type Reply<T> = { status: number; data: T };
type Transport = <T>(method: 'GET' | 'POST' | 'DELETE', route: string, body?: object) => Promise<Reply<T>>;

const tauriTransport: Transport = async (method, route, body) => {
  const { invoke } = await import('@tauri-apps/api/core');
  return invoke('vorda_api', { method, route, body });
};

const FALLBACK: Record<number, string> = {
  401: 'Войди в аккаунт VORDA — тогда здесь можно строить по описанию.',
  403: 'Строитель откроется через сутки после регистрации.',
  404: 'Сцена не найдена.',
  409: 'Сцена ещё строится — файл будет, когда она готова.',
  410: 'Файл сцены устарел. Построй сцену заново.',
  503: 'Строитель сейчас не принимает сцены. Попробуй позже.',
};

export function makeBuilder(send: Transport) {
  async function call<T>(method: 'GET' | 'POST' | 'DELETE', route: string, body?: object): Promise<T> {
    const r = await send<T & { error?: string; code?: string; scene?: Scene; resetsAt?: string }>(method, route, body);
    if (r.status >= 200 && r.status < 300) return r.data;
    const d = (r.data ?? {}) as { error?: string; code?: string; scene?: Scene; resetsAt?: string; availableAt?: string };
    throw new BuilderError(d.error || FALLBACK[r.status] || 'Строитель ответил ошибкой. Попробуй ещё раз.', d.code || String(r.status), r.status, d.scene ?? null, d.resetsAt ?? d.availableAt ?? null);
  }
  return {
    /** null — строителя нет: сервер не выложен, нет сети или старое ядро. 401 — отдельно (нужен вход). */
    async status(): Promise<BuilderStatus | 'login' | null> {
      try {
        const s = await call<BuilderStatus>('GET', 'builder/status');
        return s && typeof s.plus === 'boolean' && s.enabled !== false ? s : null;
      } catch (e) {
        return e instanceof BuilderError && e.status === 401 ? 'login' : null;
      }
    },
    /** palette — блоки модов сборки (v2, palette.ts): сцена строится и из них; без неё — только ваниль */
    start: (prompt: string, mc: string, requestId: string, palette?: Palette | null) =>
      call<{ scene: Scene }>('POST', 'builder/scenes', palette?.blocks.length ? { prompt, mc, requestId, palette } : { prompt, mc, requestId }).then((r) => r.scene),
    get: (id: string) => call<{ scene: Scene }>('GET', `builder/scenes/${encodeURIComponent(id)}`).then((r) => r.scene),
    list: () => call<{ items: Scene[] }>('GET', 'builder/scenes').then((r) => r.items ?? []),
    // сайт требует JSON у всех не-GET запросов (иначе 415) — тело {}
    cancel: (id: string) => call<{ scene: Scene }>('DELETE', `builder/scenes/${encodeURIComponent(id)}`, {}).then((r) => r.scene),
    file: (id: string) => call<SceneFile>('GET', `builder/scenes/${encodeURIComponent(id)}/file`),
  };
}

export type Builder = ReturnType<typeof makeBuilder>;

let mockB: Builder | null = null;
export const builder: Builder = isTauri
  ? makeBuilder(tauriTransport)
  : new Proxy({} as Builder, {
      get: (_t, k: keyof Builder) => async (...a: unknown[]) => {
        mockB ??= makeBuilder((await import('./builder-mock')).mockTransport());
        return (mockB[k] as (...x: unknown[]) => unknown)(...a);
      },
    });

// --- помощники для панели (покрыты тестами)

export const running = (s: Scene | null | undefined) => !!s && (s.status === 'queued' || s.status === 'running');

const left = (l: Limit) => Math.max(0, l.limit - l.used);
/** «Осталось сегодня: 3 из 5» (старый сервер с месячным лимитом — ещё и месяц) */
export function limitsText(st: BuilderStatus): string {
  const dev = st.limits.device;
  const n = dev ? Math.min(left(st.limits.day), Math.max(0, dev.limit - dev.used)) : left(st.limits.day);
  const d = `Осталось сегодня: ${n} из ${st.limits.day.limit}` + (n < left(st.limits.day) ? ' — счёт общий на этот компьютер' : '');
  const m = st.limits.month;
  return m ? `${d} · в этом месяце ${left(m)} из ${m.limit}` : d;
}

/** Мягкая строка для игроков без подписки — без давления; с VORDA+ — пусто. */
export function plusHint(st: BuilderStatus): string {
  const n = st.limits.plusDay ?? 10;
  return st.plus || n <= st.limits.day.limit ? '' : `С VORDA+ — ${n} в день`;
}

/** Когда снова можно строить: «завтра в 00:00» / «1 января» (время — по часам игрока). */
export function resetText(iso: string, now = new Date()): string {
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return '';
  const time = d.toLocaleTimeString('ru-RU', { hour: '2-digit', minute: '2-digit' });
  const day = (x: Date) => new Date(x.getFullYear(), x.getMonth(), x.getDate()).getTime();
  const diff = Math.round((day(d) - day(now)) / 86_400_000);
  if (diff === 0) return `сегодня в ${time}`;
  if (diff === 1) return `завтра в ${time}`;
  return d.toLocaleDateString('ru-RU', { day: 'numeric', month: 'long' });
}

/** Почему сейчас нельзя: текст сервиса, если он есть, иначе свой. */
export function reasonText(st: BuilderStatus, now = new Date()): string {
  if (!st.allowed && st.text) return st.text;
  if (st.service.text && st.reason && st.reason !== 'plus_required' && st.reason !== 'budget_day' && !st.reason.startsWith('limit_')) return st.service.text;
  switch (st.reason) {
    case 'limit_day':
      return `Сцены на сегодня закончились — следующая ${resetText(st.limits.day.resetsAt, now)}.`;
    case 'limit_month':
      return st.limits.month ? `Сцены на этот месяц закончились — новые с ${resetText(st.limits.month.resetsAt, now)}.` : 'Сцены на этот месяц закончились.';
    case 'budget_day':
      return 'Очередь на сегодня заполнена, попробуй завтра — запрос не потрачен.';
    case 'limit_device':
      return `На этом компьютере сцены на сегодня закончились — следующая ${resetText(st.limits.day.resetsAt, now)}.`;
    case 'account_new': {
      const at = st.availableAt ? resetText(st.availableAt, now) : '';
      return at ? `Строитель откроется через сутки после регистрации — ${at}.` : 'Строитель откроется через сутки после регистрации.';
    }
    case 'plus_required':
      return 'Сейчас строитель открыт только с VORDA+.';
    case 'busy':
      return 'Очередь строителя полна. Загляни через несколько минут.';
    case 'no_funds':
    case 'down':
      return 'Строитель временно не работает. Мы уже чиним — попробуй позже.';
    case 'off':
      return 'Строитель сейчас выключен.';
    default:
      return '';
  }
}

/** Строка прогресса, если сервер не прислал свою. */
export function stageText(s: Scene): string {
  if (s.text) return s.text;
  switch (s.stage) {
    case 'queued':
      return s.position ? `В очереди: ${s.position}-я` : 'В очереди';
    case 'plan':
      return 'Продумываю сцену';
    case 'build':
      return 'Строю';
    case 'render':
      return `Круг ${s.round} из ${s.rounds}: снимаю сцену`;
    case 'critic':
      return `Круг ${s.round} из ${s.rounds}: смотрю на сцену с четырёх сторон`;
    case 'export':
      return 'Собираю файл';
    case 'check':
      return 'Проверяю файл';
    default:
      return 'Готово';
  }
}

const n = (k: number, one: string, few: string, many: string) => {
  const d = k % 10,
    h = k % 100;
  return `${k} ${d === 1 && h !== 11 ? one : d >= 2 && d <= 4 && (h < 12 || h > 14) ? few : many}`;
};

/** Отчёт о проверке сцены — коротко и по делу, только то, что игроку важно. '' — отчёта нет. */
export function qualityText(q: Quality | null | undefined): string {
  if (!q) return '';
  const out: string[] = [];
  if (q.rooms) out.push(n(q.rooms, 'комната', 'комнаты', 'комнат') + (q.furnished && q.furnished >= q.rooms ? ', все обставлены' : q.furnished ? `, обставлено ${q.furnished}` : ''));
  if (q.unreachable === 0 && (q.rooms || q.entrances)) out.push('всё достижимо');
  else if (q.unreachable) out.push(`недостижимых мест: ${q.unreachable}`);
  if (q.entrances) out.push(n(q.entrances, 'вход', 'входа', 'входов'));
  const issues = (q.floating ?? 0) + (q.holes ?? 0) + (q.dark ?? 0) + (q.chestsBlocked ?? 0);
  if (issues === 0 && out.length) out.push('без висящих блоков и дыр');
  else if (issues) out.push(`замечаний: ${issues}`);
  return out.length ? 'Проверено: ' + out.join(', ') + '.' : '';
}

export function b64bytes(b64: string): Uint8Array {
  const bin = atob(b64);
  const out = new Uint8Array(bin.length);
  for (let i = 0; i < bin.length; i++) out[i] = bin.charCodeAt(i);
  return out;
}

export async function sha256hex(data: Uint8Array): Promise<string> {
  const h = new Uint8Array(await crypto.subtle.digest('SHA-256', data as BufferSource));
  return [...h].map((b) => b.toString(16).padStart(2, '0')).join('');
}

/** Файл сцены → File для «Студии»; размер и SHA-256 должны совпасть с тем, что сервер обещал. */
export async function sceneFile(f: SceneFile): Promise<File> {
  const bytes = b64bytes(f.data);
  if (bytes.length !== f.bytes || (await sha256hex(bytes)) !== f.sha256.toLowerCase()) {
    throw new Error('Файл сцены пришёл повреждённым. Нажми «Поставить в мир» ещё раз.');
  }
  const name = f.name.replace(/[<>:"/\\|?*\u0000-\u001f]/g, '').trim() || 'scene.zip';
  return new File([bytes as BlobPart], name);
}
