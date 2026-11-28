// Genesis в Tauri: разговор с ИИ-архитектором, проекты, каталог — через сайт (site/lib/genesis.mjs, маршруты
// genesis/* в белом списке ядра account.rs); установка в сборку «Genesis» — команда ядра genesis_install, запуск — обычный launch.
// Мок — genesis-mock.ts.
import type * as G from '../genesis/types';
import { GENESIS_OFFLINE } from '../genesis/types';

type Api = <R>(method: 'GET' | 'POST' | 'PUT' | 'DELETE', route: string, body?: object) => Promise<{ status: number; data: R }>;
type Invoke = <R>(cmd: string, args?: Record<string, unknown>) => Promise<R>;
type Handlers = { [K in keyof G.GenesisCommands]: (a: G.GenesisCommands[K][0]) => Promise<G.GenesisCommands[K][1]> };

/**
 * Маршрута genesis/* на сайте нет: прод ещё не обновлён — его общий ответ 404 «Раздел не найден.» (site/lib/service.mjs),
 * раздел закрыт CLOSED_FEATURES (тот же ответ) или старое ядро не пускает маршрут (403 «…недоступна из лаунчера»).
 * Свои 404 сайта Genesis говорят иначе («Проект не найден.», «Такого действия в Genesis нет.»), их не трогаем.
 */
export function offline(status: number, error?: string | null): boolean {
  const e = (error ?? '').trim();
  return (status === 404 && (e === '' || e === 'Раздел не найден.')) || (status === 403 && e === 'Эта функция недоступна из лаунчера.');
}

export function genesisTauri(api: Api, invoke: Invoke): Handlers {
  async function req<R>(method: 'GET' | 'POST' | 'PUT' | 'DELETE', route: string, body?: object, text = 'Сайт VORDA не ответил. Попробуй ещё раз.'): Promise<R> {
    const r = await api<R & { error?: string }>(method, route, body);
    if (r.status >= 400) {
      const error = (r.data as { error?: string } | null)?.error;
      if (offline(r.status, error)) throw new Error(GENESIS_OFFLINE);
      throw new Error(error ?? text);
    }
    return r.data;
  }
  return {
    genesis_quota: () => req('GET', 'genesis/quota'),
    genesis_chat: (a) => req('POST', 'genesis/chat', a, 'VORDA AI не ответил. Попробуй ещё раз.'),
    genesis_save: ({ project }) => req('POST', 'genesis/projects', { project }),
    genesis_projects: async () => (await req<{ items: G.ProjectCard[] }>('GET', 'genesis/projects')).items,
    genesis_project: async ({ id }) => (await req<{ project: G.Project }>('GET', `genesis/projects/${encodeURIComponent(id)}`)).project,
    genesis_describe: ({ project }) => req('POST', 'genesis/describe', { project }),
    genesis_publish: ({ id, description, tags }) => req('POST', `genesis/projects/${encodeURIComponent(id)}/publish`, { description, tags }),
    genesis_catalog: async ({ sort, genre, q }) => {
      const qs = new URLSearchParams({ sort, ...(genre ? { genre } : {}), ...(q ? { q } : {}) });
      return (await req<{ items: G.CatalogCard[] }>('GET', `genesis/catalog?${qs}`)).items;
    },
    genesis_like: ({ id, on }) => req(on ? 'POST' : 'DELETE', `genesis/projects/${encodeURIComponent(id)}/like`, on ? {} : undefined),
    genesis_report: async ({ id, reason }) => { await req('POST', `genesis/projects/${encodeURIComponent(id)}/report`, { reason }); },
    // Ядро скачивает подписанный пакет проекта с сайта, проверяет подпись и sha256 и ставит в сборку Genesis
    genesis_install: ({ id, revision }) => invoke('genesis_install', { id, revision: revision ?? null }),
    genesis_invite: ({ id }) => req('POST', `genesis/projects/${encodeURIComponent(id)}/invite`, {}),
  };
}
