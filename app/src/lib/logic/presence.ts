// Статус для друзей (POST presence на сайте VORDA): чем игрок занят в лаунчере и кого пускает его открытый мир.
// Сайт принимает только свой список занятий; при выключенном «Друзья видят, во что я играю» ядро вырезает всё,
// кроме статуса и linkGuests (условие входа в мир, а не подробность игры).
import type { Route } from './routes';

export type Activity = 'discover' | 'catalog' | 'library' | 'servers' | 'wardrobe' | 'friends' | 'server' | 'myserver' | 'configurator' | 'profile' | 'party' | 'settings' | 'playing';

/** Раздел лаунчера → занятие для сайта; идёт игра — всегда «играет» */
export function activityFor(route: Pick<Route, 'name'> & { tab?: string }, playing: boolean): Activity {
  if (playing) return 'playing';
  switch (route.name) {
    case 'packs':
    case 'pack':
      return 'catalog';
    case 'library':
    case 'instance':
      return 'library';
    case 'worlds':
      return 'servers';
    case 'friends':
      return route.tab === 'party' ? 'party' : 'friends';
    case 'workshop':
      return 'wardrobe';
    case 'profile':
      return 'profile';
    case 'settings':
      return 'settings';
    default:
      return 'discover';
  }
}

/** Открытый мир через VORDA Link: адрес playvorda.ru:256xx и сборка (identity добавит адаптер из pack_identity) */
export interface PresenceWorld {
  server: string;
  slug: string;
}
export interface PresenceBody {
  activity: Activity | null;
  linkGuests?: 'any' | 'licensed' | null;
  /** null — мир закрыт (сайт перестаёт отдавать его друзьям) */
  world?: PresenceWorld | null;
}

/** Слать ли снова: изменилось что-то или прошло больше heartbeatMs с прошлой отправки */
export function shouldSend(prev: { body: PresenceBody; at: number } | null, next: PresenceBody, now: number, heartbeatMs = 120_000): boolean {
  if (!prev) return true;
  if (prev.body.activity !== next.activity || (prev.body.linkGuests ?? null) !== (next.linkGuests ?? null) || (prev.body.world?.server ?? null) !== (next.world?.server ?? null)) return true;
  return now - prev.at >= heartbeatMs;
}
