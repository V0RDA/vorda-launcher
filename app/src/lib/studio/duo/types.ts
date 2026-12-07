// Студия вдвоём: типы правок (как в ядре, src-tauri/src/studio_duo/ops.rs) и сообщений между лаунчерами.
// Договор — docs/handoff/studio-duo.md.
import type { AvatarId } from '$lib/bridge';

export type ModuleId = 'quests' | 'world' | 'recipes' | 'translate' | 'publish';
export const MODULES: ModuleId[] = ['quests', 'world', 'recipes', 'translate', 'publish'];

export interface Op {
  v: number;
  id: string;
  by: string;
  at: number;
  /** номер у хозяина; 0 — ещё не применена */
  seq: number;
  m: ModuleId;
  k: 'set' | 'add' | 'del';
  path: string;
  before: unknown;
  after: unknown;
  /** подпись для журнала — ставит ядро хозяина */
  label: string;
  undoes?: number;
}

export interface ConflictView {
  op: Op;
  now: unknown;
  nowBy: string | null;
  label: string;
}

export type Reply = { t: 'applied'; ops: Op[] } | { t: 'conflict'; conflicts: ConflictView[] } | { t: 'rejected'; why: string };

/** Как идут сообщения: напрямую (WebRTC), через сайт VORDA (запасной путь), в превью — внутри окна. */
export type LinkPath = 'direct' | 'relay' | 'local';

export interface Member {
  nick: string;
  avatar: AvatarId;
  avatarUrl?: string | null;
  host: boolean;
  /** где сейчас: модуль, глава/объект, курсор на холсте */
  m?: ModuleId;
  scope?: string;
  sel?: string;
  cur?: [number, number];
  /** что подписать: «правит главу «Приезд»» — шлёт сам участник, человеческим текстом */
  doing?: string;
  seen: number;
  path?: LinkPath;
}

export interface Here {
  m?: ModuleId;
  scope?: string;
  sel?: string;
  cur?: [number, number];
  doing?: string;
}

/** Сообщения по каналу. Хозяин рассылает, гости шлют только ему. */
export type Msg =
  | { t: 'hello'; v: 1; nick: string; avatar: AvatarId; avatarUrl?: string | null; slug: string; pack: string }
  | { t: 'welcome'; host: string; members: Member[]; docs: Partial<Record<ModuleId, unknown>>; journal: Op[] }
  | { t: 'ops'; batch: Op[] }
  | { t: 'applied'; ops: Op[] }
  | { t: 'conflict'; conflicts: ConflictView[] }
  | { t: 'rejected'; why: string }
  | { t: 'here'; nick: string; here: Here }
  | { t: 'members'; members: Member[] }
  | { t: 'file'; m: ModuleId; name: string; data: string }
  | { t: 'bye'; nick: string; why?: 'left' | 'kicked' | 'closed' | 'pack' };
