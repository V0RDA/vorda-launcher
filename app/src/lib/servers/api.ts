// Мост раздела «Серверы VORDA». Отдельно от общего моста (lib/bridge): в Tauri — vorda_api (белый список ядра,
// src-tauri/src/account.rs) и команды vorda_server_play / vorda_server_ping; в браузере — мок (./mock.ts).
import { isTauri } from '$lib/bridge';
import { listOf, shopOf, requestKey, type Ping, type Shop, type VordaServer } from './logic';

type Reply<R> = { status: number; data: R };
type ErrorData = { error?: string };

async function core<R>(cmd: string, args: Record<string, unknown>): Promise<R> {
  const { invoke } = await import('@tauri-apps/api/core');
  return invoke<R>(cmd, args);
}
async function site<R>(method: 'GET' | 'POST', route: string, body?: object): Promise<Reply<R>> {
  if (!isTauri) return (await import('./mock')).mockSite(method, route, body) as Promise<Reply<R>>;
  return core<Reply<R>>('vorda_api', { method, route, body });
}
const fail = (r: Reply<unknown>, fallback: string) => new Error(((r.data ?? {}) as ErrorData).error || fallback);

export async function servers(): Promise<VordaServer[]> {
  const r = await site<unknown>('GET', 'servers/vorda');
  if (r.status !== 200) throw fail(r, 'Сайт VORDA не ответил. Попробуй ещё раз.');
  return listOf(r.data);
}

export async function shop(id: string): Promise<Shop> {
  const r = await site<unknown>('GET', `servers/${id}/shop`);
  if (r.status !== 200) throw fail(r, 'Магазин сервера недоступен.');
  return shopOf(r.data);
}

/** Покупка: один ключ на одно нажатие «Купить» — повтор (сеть моргнула) не спишет второй раз. */
export async function buy(id: string, product: string, key = requestKey(), bonus?: number): Promise<{ expiresAt: string | null }> {
  // bonus — выбор окна подтверждения (lib/pay): сколько бонусных вордов списать; без него сайт берёт максимум
  const r = await site<{ expiresAt?: string | null }>('POST', `servers/${id}/shop/buy`, { product, requestId: key, ...(typeof bonus === 'number' ? { bonus: Math.max(0, Math.floor(bonus)) } : {}) });
  if (r.status !== 200) throw fail(r, 'Покупка не прошла.');
  return { expiresAt: r.data.expiresAt ?? null };
}

export async function play(id: string): Promise<void> {
  if (!isTauri) return (await import('./mock')).mockPlay(id);
  await core('vorda_server_play', { id });
}

export async function ping(address: string): Promise<Ping> {
  if (!isTauri) return (await import('./mock')).mockPing(address);
  return core<Ping>('vorda_server_ping', { address });
}

export type PlayEvent = { id: string; phase: 'preparing' | 'playing' | 'failed'; error?: string };
export async function onPlay(cb: (e: PlayEvent) => void): Promise<() => void> {
  if (!isTauri) return (await import('./mock')).mockOnPlay(cb);
  const { listen } = await import('@tauri-apps/api/event');
  return listen<PlayEvent>('vorda:server-play', (e) => cb(e.payload));
}
