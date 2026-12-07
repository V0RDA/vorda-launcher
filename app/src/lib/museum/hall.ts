// «Зал» Музея: лента построек, кадров и клипов, подборка недели, конкурсы, автор, публикация кадров и клипов.
// Сайт — site/lib/museum-hall.mjs; файлы кадров и клипов — по подписанным ссылкам playvorda.ru (живут ~1–2 ч).
// Скриншоты сборок читает ядро (src-tauri/src/shots.rs), клип на сайт отправляет ядро (clips_publish).
import { museumBackend as B, type Card, type ReportReason, type Visibility } from './api';
import { fromBase64 } from './vmus';

export type Kind = 'build' | 'shot' | 'clip' | 'world';
export type Review = 'pending' | 'approved' | 'rejected' | null;
export interface Author {
  id: string;
  nickname: string;
  avatar: string | null;
  avatarUrl: string | null;
}
/** Работа в зале: постройка (как Card) или кадр/клип. */
export interface Work {
  type: Kind;
  id: string;
  title: string;
  visibility: Visibility;
  pack: string | null;
  mc: string | null;
  likes: number;
  liked: boolean;
  views: number;
  mine: boolean;
  createdAt: string;
  author: Author;
  status?: 'ok' | 'hidden' | 'removed';
  review?: Review;
  /** постройка: x×y×z; кадр/клип: ширина×высота */
  size: number[];
  blocks?: number;
  durationMs?: number | null;
  /** файл и постер кадра/клипа — абсолютные https://playvorda.ru/… */
  url?: string | null;
  poster?: string | null;
  note?: string | null;
  weekLikes?: number;
  votes?: number;
  votedByMe?: boolean;
  /** мир Витрины (docs/features/cloud-worlds.md §4): копия, сборка и область 3D-превью */
  world?: WorldInfo | null;
}
/** Сборка мира: catalog — сборка каталога VORDA (по ней ставится та же сборка), иначе — версия и загрузчик. */
export interface WorldPack {
  id: string;
  name: string | null;
  mc: string | null;
  loader: string | null;
  catalog?: string | null;
}
export interface WorldInfo {
  bytes: number;
  pack: WorldPack | null;
  tiles: number;
  area: { size: number[]; spawn: number[] };
  downloads: number;
}
export interface Prize {
  place: number;
  vords: number;
  plusDays?: number;
}
export type Phase = 'soon' | 'open' | 'voting' | 'ended' | 'done' | 'draft';
export interface Contest {
  id: string;
  title: string;
  theme: string;
  about: string;
  kinds: 'build' | 'shot' | 'clip' | 'any';
  startsAt: string;
  endsAt: string;
  voteUntil: string;
  prizes: Prize[];
  phase: Phase;
  winners: { place: number; userId: string; itemKind: Kind; itemId: string; votes: number }[] | null;
  entries?: number;
}
export interface ContestFull extends Contest {
  items: Work[];
  votesLeft: number;
  myEntry: { kind: Kind; id: string } | null;
}
export interface Week {
  week: string;
  pickedWeek: string | null;
  picks: Work[];
  top: Work[];
  contest: Contest | null;
}
export interface AuthorPage {
  author: Author & { since: string; works: number; likes: number; wins: { contest: string; place: number; at: string }[]; trusted: boolean };
  items: Work[];
}
export interface Shot {
  id: string;
  pack: string;
  packName: string;
  file: string;
  bytes: number;
  width: number;
  height: number;
  takenAt: number;
}

const SITE = 'https://playvorda.ru';
const MEDIA = /^\/api\/museum\/media\/[A-Za-z0-9_-]{22}\/(file|poster)\?e=\d{1,12}&s=[0-9a-f]{32}$/;
const AVATAR = /^\/api\/avatars\/[0-9a-f]{32}\.png$/;
/** Ссылки сайта → абсолютные, и только известного вида (никаких чужих адресов в <img>/<video>). */
function fix<T extends { url?: string | null; poster?: string | null; author?: Author; avatarUrl?: string | null }>(w: T): T {
  const abs = (u: string | null | undefined, re: RegExp) => (typeof u === 'string' && re.test(u) ? SITE + u : null);
  return {
    ...w,
    ...(w.url !== undefined ? { url: abs(w.url, MEDIA) } : {}),
    ...(w.poster !== undefined ? { poster: abs(w.poster, MEDIA) } : {}),
    ...(w.author ? { author: { ...w.author, avatarUrl: abs(w.author.avatarUrl, AVATAR) } } : {}),
    ...(w.avatarUrl !== undefined ? { avatarUrl: abs(w.avatarUrl, AVATAR) } : {}),
  };
}
const fixAll = <T extends { url?: string | null; poster?: string | null; author?: Author }>(list: T[]) => list.map(fix);

/** Постройка из старых ручек (museum/friends, museum/mine) → Work. */
export const fromCard = (c: Card): Work => ({ ...c, type: 'build', pack: c.pack ?? null, mc: c.mc, size: c.size, author: { ...c.author, avatar: c.author.avatar ?? null } });

export const hall = {
  feed: async (kind: 'all' | Kind = 'all', sort: 'new' | 'top' = 'new') => fixAll((await (await B()).api<{ items: Work[] }>('GET', `museum/feed?kind=${kind}&sort=${sort}`)).items),
  /** Работы друзей: и «только друзьям», и «всем» до проверки командой. */
  friendsFeed: async () => fixAll((await (await B()).api<{ items: Work[] }>('GET', 'museum/feed?scope=friends&kind=all&sort=new')).items),
  week: async () => {
    const w = await (await B()).api<Week>('GET', 'museum/week');
    return { ...w, picks: fixAll(w.picks), top: fixAll(w.top) };
  },
  author: async (id: string) => {
    const a = await (await B()).api<AuthorPage>('GET', 'museum/author/' + encodeURIComponent(id));
    return { author: fix(a.author), items: fixAll(a.items) };
  },
  contests: async () => (await (await B()).api<{ items: Contest[] }>('GET', 'museum/contests')).items,
  contest: async (id: string) => {
    const c = await (await B()).api<ContestFull>('GET', 'museum/contests/' + encodeURIComponent(id));
    return { ...c, items: fixAll(c.items) };
  },
  enter: async (contestId: string, kind: Kind, id: string) => (await B()).api<{ ok: true; review: Review }>('POST', `museum/contests/${encodeURIComponent(contestId)}/enter`, { kind, id }),
  leaveContest: async (contestId: string) => (await B()).api<{ ok: true }>('DELETE', `museum/contests/${encodeURIComponent(contestId)}/enter`, {}),
  vote: async (contestId: string, kind: Kind, id: string, on: boolean) => (await B()).api<{ ok: true }>(on ? 'POST' : 'DELETE', `museum/contests/${encodeURIComponent(contestId)}/vote`, { kind, id }),

  media: async (id: string) => fix(await (await B()).api<Work>('GET', 'museum/media/' + id)),
  mediaView: async (id: string) => (await B()).api<{ views: number }>('POST', `museum/media/${id}/view`, {}),
  mediaLike: async (id: string, on: boolean) => (await B()).api<{ likes: number; liked: boolean }>(on ? 'POST' : 'DELETE', `museum/media/${id}/like`, {}),
  mediaReport: async (id: string, reason: ReportReason, note: string) => (await B()).api<{ ok: true }>('POST', `museum/media/${id}/report`, { reason, note }),
  mediaUpdate: async (id: string, patch: { title?: string; visibility?: Visibility }) => (await B()).api<{ review: Review }>('PUT', 'museum/media/' + id, patch),
  mediaRemove: async (id: string) => (await B()).api<{ ok: true }>('DELETE', 'museum/media/' + id, {}),
  /** Кадр: JPEG (base64) после обрезки + постер. */
  uploadShot: async (p: { data: string; poster: string; title: string; visibility: Visibility; pack: string | null; mc?: string | null }) =>
    (await B()).api<{ id: string; review: Review; duplicate?: boolean }>('POST', 'museum/media', { kind: 'shot', ...p, title: p.title.normalize('NFC'), mc: p.mc ?? undefined, pack: p.pack ?? undefined }),
  /** Клип «Киноленты»: файл читает и отправляет ядро, интерфейс даёт только постер. */
  async uploadClip(p: { clipId: string; poster: string; title: string; visibility: Visibility; pack: string | null }) {
    const r = await (await B()).call<{ status: number; data: { id?: string; review?: Review; duplicate?: boolean; error?: string } }>('clips_publish', {
      id: p.clipId,
      title: p.title.normalize('NFC'),
      visibility: p.visibility,
      poster: p.poster,
      pack: p.pack,
    });
    if (r.status < 200 || r.status >= 300) throw new Error(r.data?.error ?? 'Сайт VORDA не принял ролик. Попробуй позже.');
    return r.data as { id: string; review: Review; duplicate?: boolean };
  },

  shots: async () => (await B()).call<Shot[]>('shots_list'),
  /** PNG скриншота → blob: (CSP не меняется) */
  async shotBlob(id: string): Promise<Blob> {
    const bytes = await (await B()).call<ArrayBuffer | number[]>('shots_read', { id });
    return new Blob([bytes instanceof ArrayBuffer ? bytes : new Uint8Array(bytes)], { type: 'image/png' });
  },
  shotReveal: async (id: string) => (await B()).call<void>('shots_reveal', { id }),

  /** 3D-превью мира (VMUW): ядро скачивает его по подписанной ссылке сайта (сеть интерфейсу закрыта CSP). */
  worldPreview: async (id: string) => fromBase64(await (await B()).call<string>('museum_world_view', { mediaId: id })),
  /** Мир с Витрины → новый мир в сборке slug (сборку ставит worldInstall.ts). Возвращает папку мира. */
  worldInstall: async (slug: string, id: string, name: string) => (await B()).call<string>('museum_world_install', { slug, mediaId: id, name }),
  /** Выложить мир: VMUW + постер 1200×630 + замороженная копия (kind showcase) из облака. */
  uploadWorld: async (p: { data: string; poster: string; title: string; visibility: Visibility; version: string; pack: string | null; mc: string }) =>
    (await B()).api<{ id: string; review: Review; area: number[]; tiles: number }>('POST', 'museum/media', { kind: 'world', ...p, title: p.title.normalize('NFC'), pack: p.pack ?? undefined }),
};

/** Сколько осталось: «2 дня 5 ч», «3 ч 10 мин», «12 мин». */
export function left(until: string, now = Date.now()): string {
  const ms = Date.parse(until) - now;
  if (!(ms > 0)) return 'закончилось';
  const m = Math.floor(ms / 60_000),
    h = Math.floor(m / 60),
    d = Math.floor(h / 24);
  if (d >= 1) return `${d} ${d % 10 === 1 && d % 100 !== 11 ? 'день' : d % 10 >= 2 && d % 10 <= 4 && (d % 100 < 10 || d % 100 >= 20) ? 'дня' : 'дней'} ${h % 24} ч`;
  if (h >= 1) return `${h} ч ${m % 60} мин`;
  return `${Math.max(1, m)} мин`;
}

export const phaseText: Record<Phase, string> = {
  draft: 'черновик',
  soon: 'скоро старт',
  open: 'приём работ и голосование',
  voting: 'голосование',
  ended: 'подводим итоги',
  done: 'итоги подведены',
};

/** Видимость и проверка — одной фразой для автора. */
export function reviewText(w: Pick<Work, 'visibility' | 'review' | 'status'>): string | null {
  if (w.status === 'hidden') return 'Скрыто до проверки: на работу пожаловались.';
  if (w.visibility !== 'all') return null;
  if (w.review === 'pending' || w.review === null || w.review === undefined) return 'На проверке у команды — пока видят только друзья.';
  if (w.review === 'rejected') return 'Не прошло проверку для общего Музея — видят только друзья.';
  return null;
}

/** Рамка обрезки: пропорция → наибольший прямоугольник по центру картинки. */
export function cropFrame(w: number, h: number, ratio: number | null): { x: number; y: number; w: number; h: number } {
  if (!ratio) return { x: 0, y: 0, w, h };
  let cw = w,
    ch = Math.round(w / ratio);
  if (ch > h) {
    ch = h;
    cw = Math.round(h * ratio);
  }
  return { x: Math.round((w - cw) / 2), y: Math.round((h - ch) / 2), w: cw, h: ch };
}

/** Размер на выходе: не больше maxSide по длинной стороне (качество Музея — 1920, постер — 480). */
export function fitSize(w: number, h: number, maxSide: number): { w: number; h: number } {
  const k = Math.min(1, maxSide / Math.max(w, h));
  return { w: Math.max(1, Math.round(w * k)), h: Math.max(1, Math.round(h * k)) };
}
