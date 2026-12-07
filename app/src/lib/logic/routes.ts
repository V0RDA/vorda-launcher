// Маршруты и история разделов. Esc — назад по стеку; верхние вкладки — корни.

export type Route =
  | { name: 'home' }
  | { name: 'packs' }
  | { name: 'pack'; id: string }
  | { name: 'library' }
  | { name: 'instance'; slug: string; tab?: InstanceTab }
  | { name: 'worlds' }
  /** L15: «Сервер 24/7» — без id список и тарифы, с id — экран сервера (Esc — назад к списку) */
  | { name: 'server'; id?: string }
  | { name: 'friends'; tab?: FriendsTab }
  | { name: 'profile' }
  | { name: 'workshop' }
  /** Genesis (docs/genesis/SPEC.md): идея → вопросы → превью → создание; «Мои проекты», «Сделано игроками» */
  | { name: 'create'; tab?: CreateTab }
  /** Музей (docs/features/museum.md): неделя и конкурс, лента, друзья, моё — только в сборке с VITE_VORDA_MUSEUM=1 */
  | { name: 'museum'; tab?: MuseumTab; work?: string }
  | { name: 'settings'; group?: SettingsGroup }
  /** «Задания» 2.0 (концепт launcher-v2.html): Тропа сезона, Вдвоём, Испытания — флажок в шапке */
  | { name: 'quests'; tab?: QuestsTab };

export type RouteName = Route['name'];
export type InstanceTab = 'overview' | 'content' | 'time' | 'settings' | 'service' | 'pulse' | 'guide' | 'studio';
export type FriendsTab = 'chats' | 'friends' | 'requests' | 'party';
export type CreateTab = 'make' | 'mine' | 'catalog';
export type MuseumTab = 'week' | 'feed' | 'friends' | 'mine';
export type SettingsGroup = 'game' | 'ui' | 'sound' | 'account' | 'updates';
export type QuestsTab = 'trail' | 'duo' | 'trials';

export const TOP_TABS: { name: RouteName; label: string }[] = [
  { name: 'home', label: 'Главная' },
  { name: 'packs', label: 'Сборки' },
  { name: 'library', label: 'Библиотека' },
  { name: 'worlds', label: 'Миры' },
  { name: 'server', label: 'Сервер 24/7' },
  { name: 'friends', label: 'Друзья' },
  // Музей — вкладка только при флаге сборки (сюрприз к выкладке; без флага раздела нет в бандле)
  ...(import.meta.env.VITE_VORDA_MUSEUM === '1' ? [{ name: 'museum' as RouteName, label: 'Музей' }] : []),
  { name: 'create', label: 'Создать' },
];

const PARENT: Partial<Record<RouteName, RouteName>> = {
  pack: 'packs',
  instance: 'library',
  profile: 'home',
  workshop: 'profile',
  settings: 'home',
};

/** К какой вкладке верхней панели относится раздел (для подсветки). */
export function topOf(r: Route): RouteName | null {
  let n: RouteName | undefined = r.name;
  while (n && !TOP_TABS.some((t) => t.name === n)) n = PARENT[n];
  if (r.name === 'profile' || r.name === 'workshop' || r.name === 'settings' || r.name === 'quests') return null;
  return n ?? null;
}

export function depth(r: Route): number {
  let d = 0;
  let n: RouteName | undefined = r.name;
  while (n && PARENT[n]) {
    d++;
    n = PARENT[n];
  }
  return d;
}

export function tabIndex(r: Route): number {
  const t = topOf(r);
  return t ? TOP_TABS.findIndex((x) => x.name === t) : TOP_TABS.length;
}

/** +1 — вперёд (новое приходит справа/снизу), −1 — назад. */
export function direction(from: Route, to: Route): 1 | -1 {
  const df = depth(from);
  const dt = depth(to);
  if (dt !== df) return dt > df ? 1 : -1;
  return tabIndex(to) >= tabIndex(from) ? 1 : -1;
}

export function sameRoute(a: Route, b: Route): boolean {
  return JSON.stringify(a) === JSON.stringify(b);
}

export const ROUTE_TITLE: Record<RouteName, string> = {
  home: 'Главная',
  packs: 'Сборки',
  pack: 'Сборка',
  library: 'Библиотека',
  instance: 'Сборка в библиотеке',
  worlds: 'Миры',
  server: 'Сервер 24/7',
  friends: 'Друзья',
  profile: 'Профиль',
  workshop: 'Мастерская',
  settings: 'Настройки',
  create: 'Создать',
  museum: 'Музей',
  quests: 'Задания',
};

export class History {
  stack: Route[];
  constructor(start: Route = { name: 'home' }) {
    this.stack = [start];
  }
  get current(): Route {
    return this.stack[this.stack.length - 1];
  }
  get canBack(): boolean {
    return this.stack.length > 1;
  }
  /** Переход на корневую вкладку сбрасывает стек — так «назад» всегда предсказуем. */
  go(r: Route): void {
    if (sameRoute(r, this.current)) return;
    if (TOP_TABS.some((t) => t.name === r.name) && !('id' in r)) {
      this.stack = r.name === 'home' ? [r] : [{ name: 'home' }, r];
      return;
    }
    this.stack.push(r);
    if (this.stack.length > 30) this.stack.splice(1, 1);
  }
  replace(r: Route): void {
    this.stack[this.stack.length - 1] = r;
  }
  back(): Route | null {
    if (!this.canBack) return null;
    this.stack.pop();
    return this.current;
  }
}
