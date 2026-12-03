// Ленивая загрузка разделов (ТЗ §2: начальный JS ≤ 200 КБ gzip).
import type { Component } from 'svelte';
import type { RouteName } from './logic/routes';

type Loader = () => Promise<{ default: Component<Record<string, never>> }>;

export const PAGES: Record<RouteName, Loader> = {
  home: () => import('../pages/Home.svelte') as never,
  packs: () => import('../pages/Catalog.svelte') as never,
  pack: () => import('../pages/PackPage.svelte') as never,
  library: () => import('../pages/Library.svelte') as never,
  instance: () => import('../pages/Instance.svelte') as never,
  worlds: () => import('../pages/Worlds.svelte') as never,
  server: () => import('../pages/Server.svelte') as never,
  friends: () => import('../pages/Friends.svelte') as never,
  profile: () => import('../pages/Profile.svelte') as never,
  workshop: () => import('../pages/Workshop.svelte') as never,
  settings: () => import('../pages/Settings.svelte') as never,
  create: () => import('../pages/Create.svelte') as never,
  quests: () => import('../pages/Quests.svelte') as never,
  // Без флага Музея страница не собирается в бандл: ветка с import() вырезается при сборке
  museum: (import.meta.env.VITE_VORDA_MUSEUM === '1' ? () => import('../pages/Museum.svelte') : () => import('../pages/Home.svelte')) as never,
};

const cache = new Map<RouteName, Component<Record<string, never>>>();

export function cached(name: RouteName) {
  return cache.get(name) ?? null;
}

export async function loadPage(name: RouteName) {
  const hit = cache.get(name);
  if (hit) return hit;
  const m = await PAGES[name]();
  cache.set(name, m.default);
  return m.default;
}

/** Подгрузить вкладки верхней панели в простое, чтобы переход был мгновенным. */
export function prefetchTop() {
  const idle = (cb: () => void) => ('requestIdleCallback' in window ? requestIdleCallback(cb, { timeout: 3000 }) : setTimeout(cb, 1200));
  idle(() => {
    for (const n of ['packs', 'library', 'worlds', 'friends'] as RouteName[]) void loadPage(n);
  });
}
