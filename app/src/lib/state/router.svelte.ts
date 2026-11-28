import { direction, History, type Route } from '../logic/routes';
import { tick } from 'svelte';
import { sfx } from '../sound/audio';

// Общий элемент «карточка → страница сборки» (аудит, пункт 9): обложка под пальцем перетекает в большую картинку
let lastDown: Element | null = null;
if (typeof window !== 'undefined') window.addEventListener('pointerdown', (e) => (lastDown = e.target as Element), { capture: true });
function motionOk(): boolean {
  const m = document.documentElement.dataset.motion;
  if (m === 'reduce') return false;
  return m === 'full' || !matchMedia('(prefers-reduced-motion: reduce)').matches;
}

class Router {
  #h = new History();
  route = $state.raw<Route>(this.#h.current);
  dir = $state<1 | -1>(1);
  /** Ключ для анимации входа — меняется на каждый переход. */
  key = $state(0);
  canBack = $state(false);

  go(r: Route) {
    const from = this.route;
    this.#h.go(r);
    if (this.#h.current === from) return;
    this.dir = direction(from, this.#h.current);
    sfx('page');
    const img = r.name === 'pack' ? lastDown?.closest('button, a, [role=button], .card')?.querySelector('img') : null;
    lastDown = null;
    const vt = (document as Document & { startViewTransition?: (cb: () => Promise<void>) => unknown }).startViewTransition;
    if (img && vt && motionOk()) {
      img.style.viewTransitionName = 'pack-hero';
      vt.call(document, async () => {
        img.style.viewTransitionName = '';
        this.#commit();
        await tick();
      });
      return;
    }
    this.#commit();
  }
  /** Сменить параметры текущей страницы (вкладку) без записи в историю. */
  replace(r: Route) {
    this.#h.replace(r);
    this.route = r;
  }
  back(): boolean {
    const from = this.route;
    const r = this.#h.back();
    if (!r) return false;
    this.dir = direction(from, r);
    this.#commit();
    sfx('back');
    return true;
  }
  #commit() {
    this.route = this.#h.current;
    this.canBack = this.#h.canBack;
    this.key++;
  }
}

export const router = new Router();
export const go = (r: Route) => router.go(r);

/** Маршрут из строки уведомления: «instance:slug», «friends:requests», «packs». */
export function parseRoute(s: string): Route {
  const [name, arg] = s.split(':');
  switch (name) {
    case 'instance':
      return { name: 'instance', slug: arg };
    case 'pack':
      return { name: 'pack', id: arg };
    case 'friends':
      return { name: 'friends', tab: (arg as 'requests') || 'friends' };
    case 'settings':
      return { name: 'settings', group: (arg as 'game') || 'game' };
    case 'server':
      return arg ? { name: 'server', id: arg } : { name: 'server' };
    case 'packs':
    case 'library':
    case 'worlds':
    case 'profile':
    case 'workshop':
      return { name };
    default:
      return { name: 'home' };
  }
}
