import { sfx } from '../sound/audio';
import type { IconName } from '../icons/icons';

export interface Toast {
  id: number;
  title: string;
  text?: string;
  kind: 'info' | 'ok' | 'error';
  icon?: IconName;
  action?: { label: string; run: () => void };
  ms: number;
}

class Toasts {
  list = $state<Toast[]>([]);
  #id = 0;
  dnd = false;

  show(t: Omit<Toast, 'id' | 'ms' | 'kind'> & { kind?: Toast['kind']; ms?: number }) {
    const toast: Toast = { kind: 'info', ms: t.action ? 6000 : 3800, ...t, id: ++this.#id };
    this.list = [...this.list.slice(-2), toast];
    if (!this.dnd || toast.kind === 'error') sfx(toast.kind === 'error' ? 'error' : 'notify');
    setTimeout(() => this.close(toast.id), toast.ms);
    return toast.id;
  }
  ok(title: string, text?: string, action?: Toast['action']) {
    return this.show({ title, text, kind: 'ok', icon: 'check', action });
  }
  error(title: string, text?: string, action?: Toast['action']) {
    return this.show({ title, text, kind: 'error', icon: 'alert', action });
  }
  close(id: number) {
    this.list = this.list.filter((t) => t.id !== id);
  }
}

export const toasts = new Toasts();
