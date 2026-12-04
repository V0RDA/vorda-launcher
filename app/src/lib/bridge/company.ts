// «Мир компании» (04.12, ядро app/src-tauri/src/link/world, журнал docs/handoff/shared-world.md): общий мир друзей без
// постоянного хоста. Хост вышел — мир уходит выбранному или игроку с лучшим ПК и интернетом; все вышли — копия у VORDA 48 ч.

export interface CompanyWorld {
  id: string;
  name: string;
  mc: string;
  /** кто хостит сейчас (ник в игре) */
  host: string | null;
  mode: 'live' | 'handover' | 'claimed' | 'idle' | 'closing';
  online: number;
  members: string[];
  lastHost: string | null;
  /** мс: последняя активность и когда копия удалится */
  active: number;
  expires: number;
  /** копия у VORDA есть (или не влезла — why) */
  stored: boolean;
  bytes: number;
  why: 'too_big' | 'no_room' | null;
}

export interface CompanyLocal {
  id: string;
  name: string;
  slug: string;
  folder: string;
  seq: number;
  clean: boolean;
}

export interface CompanyList {
  worlds: CompanyWorld[];
  local: CompanyLocal[];
  online: boolean;
}

export interface CompanyMember {
  nick: string;
  score: number;
  inWorld: boolean;
  best: boolean;
}

export interface CompanyState {
  ui: {
    /** '', host, member, changing, taking, leaving, idle */
    mode: string;
    world: string | null;
    name: string | null;
    host: string | null;
    best: string | null;
    members: CompanyMember[];
    changing: string | null;
    note: string | null;
    stored: boolean | null;
    syncedAt: number | null;
  };
  playing: string | null;
}

export type CompanyContinue =
  | { action: 'launch'; slug: string; world: string; restart?: boolean }
  | { action: 'join'; slug: string; server: string; nick: string }
  | { action: 'opened' }
  | { action: 'wait'; nick: string };

export interface CompanyCommands {
  company_list: [void, CompanyList];
  company_state: [void, CompanyState];
  company_create: [void, { id: string; name: string }];
  company_leave: [{ to: string | null }, void];
  company_continue: [{ id: string }, CompanyContinue];
  /** Мир уже хостит друг: войти (ретранслятор уже пустил этот ПК как участника) */
  company_join: [{ slug: string; server: string; running: boolean }, void];
}

type Call = <R>(cmd: string, args?: Record<string, unknown>) => Promise<R>;
type Handlers = { [K in keyof CompanyCommands]: (a: CompanyCommands[K][0]) => Promise<CompanyCommands[K][1]> };

export function companyTauri(call: Call): Handlers {
  return {
    company_list: () => call('company_list'),
    company_state: () => call('company_state'),
    company_create: () => call('company_create'),
    company_leave: ({ to }) => call('company_leave', { to }),
    company_continue: ({ id }) => call('company_continue', { id }),
    company_join: async ({ slug, server, running }) => {
      // Игра этой сборки уже идёт — мод заходит сам (Link 1.0.4+); иначе запуск с входом.
      if (running && (await call<boolean>('game_join_running', { slug, server, linkHost: null }).catch(() => false))) return;
      await call('game_launch', { slug, options: { server } });
    },
  };
}

/** Срок копии словами: «ещё 31 ч», «ещё 40 мин». */
export function expiresIn(ms: number, now = Date.now()): string {
  const left = Math.max(0, ms - now);
  const h = Math.floor(left / 3_600_000);
  return h >= 1 ? `ещё ${h} ч` : `ещё ${Math.max(1, Math.round(left / 60_000))} мин`;
}

/** Состояние мира одной строкой для карточки. */
export function worldLine(w: CompanyWorld): string {
  if (w.host) return `Хостит ${w.host} · в мире ${w.online}`;
  if (w.mode === 'handover' || w.mode === 'claimed') return 'Хост меняется…';
  if (w.stored) return `Никого нет · копия у VORDA ${expiresIn(w.expires)}`;
  if (w.why === 'too_big') return `Никого нет · мир у ${w.lastHost ?? 'последнего хоста'} (больше лимита копии)`;
  return `Никого нет · мир у ${w.lastHost ?? 'последнего хоста'}`;
}

/* ---------- Мок для браузерного превью ---------- */

export function companyMock(): Handlers {
  const now = Date.now();
  const worlds: CompanyWorld[] = [
    { id: 'a'.repeat(32), name: 'Северяне', mc: '1.20.1', host: 'Lisa_fox', mode: 'live', online: 3, members: ['Lisa_fox', 'timka', 'Ты', 'MaxGG'], lastHost: 'Lisa_fox', active: now, expires: now + 48 * 3600e3, stored: true, bytes: 148e6, why: null },
    { id: 'b'.repeat(32), name: 'Скайблок на троих', mc: '1.21.1', host: null, mode: 'idle', online: 0, members: ['Ты', 'Kira_mur', 'timka'], lastHost: 'Kira_mur', active: now - 17 * 3600e3, expires: now + 31 * 3600e3, stored: true, bytes: 42e6, why: null },
  ];
  let state: CompanyState = { ui: { mode: '', world: null, name: null, host: null, best: null, members: [], changing: null, note: null, stored: null, syncedAt: null }, playing: null };
  return {
    company_list: async () => ({ worlds, local: worlds.map((w) => ({ id: w.id, name: w.name, slug: 'vanilla', folder: w.name, seq: 12, clean: true })), online: true }),
    company_state: async () => state,
    company_create: async () => ({ id: 'c'.repeat(32), name: 'Новый мир' }),
    company_leave: async () => {
      state = { ...state, ui: { ...state.ui, mode: 'leaving' } };
    },
    company_continue: async ({ id }) => {
      const w = worlds.find((x) => x.id === id);
      if (w?.host) return { action: 'join', slug: 'vanilla', server: 'playvorda.ru:25612', nick: w.host };
      await new Promise((r) => setTimeout(r, 900));
      return { action: 'launch', slug: 'vanilla', world: w?.name ?? 'Мир' };
    },
    company_join: async () => {},
  };
}
