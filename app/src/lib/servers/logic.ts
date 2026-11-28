// «Серверы VORDA» (site/lib/servers.mjs, src-tauri/src/vorda_servers.rs): разбор ответа сайта и подписи для карточек.
// Деньги на сайте — копейки вордов, в лаунчере — целые ворды.

export type ServerState = 'open' | 'closed' | 'soon';
export interface VordaServer {
  id: string;
  name: string;
  mode: string;
  genre: string;
  tagline: string;
  features: string[];
  accent: string;
  minecraft: string | null;
  state: ServerState;
  ready: boolean;
  locked: boolean;
  address: string | null;
  /** онлайн от прокси (сайт), null — нет свежих данных */
  online: number | null;
  max: number | null;
  up: boolean;
  shop: boolean;
  /** дата вайпа (задаёт команда в панели серверов на сайте), null — не назначен */
  wipeAt: string | null;
}
/** rank — на срок; kit, case (ключи кейсов), item (предметы) — сервер выдаёт один раз по /kit */
export type Kind = 'rank' | 'kit' | 'case' | 'item';
const kindOf = (k: unknown): Kind => (k === 'kit' || k === 'case' || k === 'item' ? k : 'rank');
export interface Product {
  id: string;
  kind: Kind;
  name: string;
  /** ворды */
  price: number;
  days: number | null;
  tier: number;
  perks: string[];
}
export interface Grant {
  id: string;
  product: string;
  kind: Kind;
  status: 'paid' | 'revoked';
  active: boolean;
  expiresAt: string | null;
  claimedAt: string | null;
}
export interface Shop {
  products: Product[];
  grants: Grant[];
}
export interface Ping {
  online: number | null;
  max: number | null;
  version: string | null;
  ms: number;
}
export type PlayPhase = 'idle' | 'preparing' | 'playing' | 'failed';

type Raw = Record<string, unknown>;
const str = (v: unknown, max = 200) => (typeof v === 'string' ? v.slice(0, max) : '');
const num = (v: unknown) => (typeof v === 'number' && Number.isFinite(v) ? v : null);
const STATES: ServerState[] = ['open', 'closed', 'soon'];
const COLOR = /^#[0-9a-f]{6}$/i;

export function serverOf(x: Raw): VordaServer {
  const state = (STATES as string[]).includes(String(x.state)) ? (x.state as ServerState) : 'closed';
  return {
    id: str(x.id, 32),
    name: str(x.name, 60) || 'Сервер VORDA',
    mode: str(x.mode, 40),
    genre: str(x.genre, 80),
    tagline: str(x.tagline, 300),
    features: Array.isArray(x.features) ? x.features.filter((f): f is string => typeof f === 'string').slice(0, 8).map((f) => f.slice(0, 60)) : [],
    accent: COLOR.test(String(x.accent)) ? String(x.accent) : '#f2a36c',
    minecraft: str(x.minecraft, 16) || null,
    state,
    ready: !!x.ready,
    locked: state !== 'open',
    address: state === 'open' ? str(x.address, 80) || null : null,
    online: num(x.online),
    max: num(x.max),
    up: !!x.up,
    shop: !!x.shop,
    wipeAt: !Number.isNaN(Date.parse(str(x.wipeAt, 40))) ? str(x.wipeAt, 40) : null,
  };
}

/** Список: открытые — первыми, потом готовые к открытию, потом «Скоро». */
export function listOf(data: unknown): VordaServer[] {
  const raw = (data as Raw | null)?.servers;
  if (!Array.isArray(raw)) return [];
  const rank = (s: VordaServer) => (s.state === 'open' ? 0 : s.ready ? 1 : 2);
  return raw
    .filter((x): x is Raw => !!x && typeof x === 'object')
    .map(serverOf)
    .filter((s) => /^[a-z0-9-]{2,32}$/.test(s.id))
    .sort((a, b) => rank(a) - rank(b));
}

export function shopOf(data: unknown): Shop {
  const d = (data ?? {}) as Raw;
  const products = (Array.isArray(d.products) ? d.products : []).map((p: Raw) => ({
    id: str(p.id, 40),
    kind: kindOf(p.kind),
    name: str(p.name, 40),
    price: Math.round(Number(p.price || 0) / 100),
    days: num(p.days),
    tier: num(p.tier) ?? 0,
    perks: Array.isArray(p.perks) ? p.perks.filter((x): x is string => typeof x === 'string').slice(0, 8) : [],
  }));
  const grants = (Array.isArray(d.grants) ? d.grants : []).map((g: Raw) => ({
    id: str(g.id, 60),
    product: str(g.product, 40),
    kind: kindOf(g.kind),
    status: g.status === 'revoked' ? ('revoked' as const) : ('paid' as const),
    active: !!g.active,
    expiresAt: str(g.expiresAt, 40) || null,
    claimedAt: str(g.claimedAt, 40) || null,
  }));
  return { products, grants };
}

/** «37 из 200 в игре», «Сервер спит», «Скоро» */
export function onlineText(s: VordaServer, ping: Ping | null): string {
  if (s.state === 'soon') return 'Скоро';
  if (s.state === 'closed') return 'Закрыт';
  const online = ping?.online ?? s.online,
    max = ping?.max ?? s.max;
  if (online === null) return s.up ? 'В сети' : 'Не отвечает';
  return `${online}${max ? ` из ${max}` : ''} в игре`;
}

/** «Вайп через 3 дня», «Вайп сегодня в 19:00», «Вайп 10 декабря»; пусто — не назначен или прошёл. */
export function wipeText(iso: string | null, now = Date.now()): string {
  if (!iso) return '';
  const at = Date.parse(iso);
  if (Number.isNaN(at) || at <= now) return '';
  const left = at - now,
    days = Math.ceil(left / 864e5);
  if (left < 864e5) return `Вайп через ${Math.max(1, Math.round(left / 3600000))} ч`;
  if (days <= 14) {
    const a = days % 100,
      b = days % 10;
    return `Вайп через ${days} ${a > 10 && a < 20 ? 'дней' : b === 1 ? 'день' : b > 1 && b < 5 ? 'дня' : 'дней'}`;
  }
  return `Вайп ${new Date(at).toLocaleDateString('ru-RU', { day: 'numeric', month: 'long', timeZone: 'Europe/Moscow' })}`;
}

/** Качество связи по задержке */
export function pingTone(ms: number | null): 'ok' | 'warn' | 'bad' | 'idle' {
  if (ms === null) return 'idle';
  return ms < 80 ? 'ok' : ms < 180 ? 'warn' : 'bad';
}

/** Действующий ранг игрока на сервере (старший из активных) */
export function activeRank(shop: Shop | null): { product: Product; until: string | null } | null {
  if (!shop) return null;
  let best: { product: Product; until: string | null } | null = null;
  for (const g of shop.grants) {
    if (g.kind !== 'rank' || !g.active) continue;
    const p = shop.products.find((x) => x.id === g.product);
    if (p && (!best || p.tier > best.product.tier)) best = { product: p, until: g.expiresAt };
  }
  return best;
}

/** Ждут выдачи: наборы, ключи и предметы — «/kit в игре» */
export function pendingKits(shop: Shop | null): number {
  return shop ? shop.grants.filter((g) => g.kind !== 'rank' && g.active).length : 0;
}

/** «до 26 декабря» */
export function untilText(iso: string | null): string {
  if (!iso) return '';
  const d = new Date(iso);
  return Number.isNaN(d.getTime()) ? '' : `до ${d.toLocaleDateString('ru-RU', { day: 'numeric', month: 'long' })}`;
}

/** Ключ покупки: повтор нажатия не спишет дважды (сайт: idem server-shop:<user>:<key>) */
export function requestKey(): string {
  const a = new Uint8Array(12);
  crypto.getRandomValues(a);
  return 'r' + [...a].map((b) => b.toString(16).padStart(2, '0')).join('');
}

/** Детерминированный «рельеф» обложки по id сервера: высоты столбцов 0..1 (без картинок и ИИ). */
export function skyline(seed: string, columns: number, rough = 0.5): number[] {
  let h = 2166136261;
  for (const c of seed) h = Math.imul(h ^ c.charCodeAt(0), 16777619);
  const rnd = () => {
    h = Math.imul(h ^ (h >>> 15), 2246822507);
    h = Math.imul(h ^ (h >>> 13), 3266489909);
    return ((h ^= h >>> 16) >>> 0) / 4294967296;
  };
  const out: number[] = [];
  let y = 0.4 + rnd() * 0.2;
  for (let i = 0; i < columns; i++) {
    y += (rnd() - 0.5) * rough * 0.5;
    y = Math.min(0.95, Math.max(0.12, y));
    out.push(Math.round(y * 16) / 16);
  }
  return out;
}
