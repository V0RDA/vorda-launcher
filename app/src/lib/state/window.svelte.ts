// Окно лаунчера на весь экран (волна 3): кнопка в шапке и F11.
import { call } from '../bridge';

class WindowState {
  full = $state(false);

  async toggle() {
    this.full = await call('window_fullscreen', { on: !this.full }).catch(() => this.full);
  }
}

export const win = new WindowState();

if (typeof document !== 'undefined')
  // Выход из полноэкранного режима браузера по Esc — синхронизируем кнопку
  document.addEventListener('fullscreenchange', () => (win.full = !!document.fullscreenElement));
