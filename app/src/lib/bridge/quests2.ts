// «Задания» 2.0 (сессия quests-v2, 04.12): «Вдвоём» и «Испытания» сезона. Отдельный файл, как monetize.ts:
// Commands расширяет Quests2Commands. Всё считает и решает сайт (site/lib/duo.mjs, site/lib/trials.mjs); ключ попытки
// испытания и итог мода — только в ядре (trial.rs), интерфейс видит ход попытки событием 'trial'.

export interface DuoPerson {
  id: string;
  nickname: string;
  /** игровой ник — по нему рисуется голова скина */
  mcName: string | null;
  avatar: string | null;
  /** в игре (присутствие не старше 3 минут) */
  playing: boolean;
  /** держит открытый мир VORDA Link */
  hosting: boolean;
}
export interface DuoCandidate extends DuoPerson {
  /** сам отметил «ищу напарника» */
  looking: boolean;
  /** уже в связке на эту неделю */
  busy: boolean;
  /** сколько недель вы уже были связкой */
  pastWeeks: number;
}
export type DuoContractId = 'home' | 'boss' | 'hour' | 'gift' | 'dance';
export interface DuoContract {
  id: DuoContractId;
  icon: string;
  title: string;
  text: string;
  goal: number;
  unit: string;
  /** опыт Тропы сезона каждому за контракт */
  xp: number;
  me?: number;
  partner?: number;
  /** общий счётчик (минуты вместе), а не вклад каждого */
  shared?: boolean;
  done?: boolean;
  doneAt?: string | null;
}
export interface DuoFeedItem {
  who: 'me' | 'partner';
  kind: 'blocks' | 'boss' | 'dance';
  value: number;
  tag: string | null;
  at: string;
}
export interface DuoView {
  week: string;
  weekEnd: string;
  contracts: DuoContract[];
  final: { xp: number; item: string; title: string };
  pair: null | { id: string; since: string; partner: DuoPerson; together: boolean; minutes: number };
  looking?: boolean;
  incoming: { id: string; from: DuoPerson; expiresAt: string }[];
  outgoing?: { id: string; to: DuoPerson; expiresAt: string } | null;
  candidates: DuoCandidate[];
  history: { week: string; partner: DuoPerson; done: number }[];
  total?: { done: number; of: number };
  reward?: { ready: boolean; claimed: boolean };
  feed?: DuoFeedItem[];
}
export type DuoResult = { ok: true } | { ok: false; code: string; message: string };

export interface TrialSegment {
  id: string;
  title: string;
  need: boolean;
}
export interface TrialInfo {
  id: string;
  title: string;
  text: string;
  start: string;
  end: string;
  phase: 'soon' | 'live' | 'ended';
  /** сборка закреплена — можно начать */
  ready: boolean;
  seed: string;
  mc: string;
  loader: string;
  pack: string;
  packName: string;
  difficulty: string;
  goal: string;
  segments: TrialSegment[];
  limitMs: number;
}
export interface TrialSplit {
  id: string;
  ms: number;
}
export interface TrialRow {
  place: number;
  nickname: string;
  mcName: string | null;
  timeMs: number;
  me: boolean;
  /** место в общей таблице (у строк таблицы друзей) */
  overall?: number;
}
export interface TrialsView {
  trial: TrialInfo;
  stats: { players: number; finished: number };
  me: null | { best: null | { timeMs: number; splits: TrialSplit[]; status: string }; place: number | null; attempts: number; gapAhead: number | null };
  leader: null | { nickname: string; mcName: string | null; timeMs: number; splits: TrialSplit[] };
  board: { top: TrialRow[]; around: TrialRow[]; friends: TrialRow[]; total: number; friendsTotal: number };
  prizes: { from: number; to: number; vords: number; title: string }[];
  xp: { finish: number; top: number; topShare: number };
  past: { id: string; title: string; nickname: string; mcName: string | null; timeMs: number; start: string; end: string }[];
  next: { id: string; title: string; text: string; start: string; end: string; ready: boolean; packName: string }[];
}
/** Ход попытки (ядро vorda:trial): подготовка → игра → сверка → итог */
export interface TrialRun {
  trialId: string;
  attemptId: string;
  title: string;
  phase: 'preparing' | 'playing' | 'checking' | 'finished' | 'failed';
  result: null | { completed: boolean; timeMs: number | null; place: number | null; best?: boolean; status: string };
  error: string | null;
  packName?: string;
}

export interface Quests2Commands {
  duo_get: [void, DuoView | null];
  duo_invite: [{ friendId: string }, DuoResult];
  duo_answer: [{ id: string; accept: boolean }, DuoResult];
  duo_cancel: [{ id: string }, DuoResult];
  duo_looking: [{ on: boolean }, DuoResult];
  duo_claim: [void, DuoResult];
  trials_get: [void, TrialsView | null];
  /** «Начать попытку»: ключ у сайта, сборка, мир с сидом, игра — всё в ядре */
  trial_start: [{ id: string }, TrialRun];
  trial_current: [void, TrialRun | null];
}
