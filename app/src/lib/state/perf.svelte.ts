// Уровни графики (ТЗ §2): «Красиво», «Баланс», «Для слабых ПК», «Авто» по реальному FPS интерфейса.
import type { Gfx } from '../bridge/types';
import { prefs } from './prefs.svelte';

export type GfxLevel = Exclude<Gfx, 'auto'>;

class Perf {
  measured = $state<GfxLevel | null>(null);
  fps = $state(0);
  reducedSystem = $state(typeof matchMedia !== 'undefined' && matchMedia('(prefers-reduced-motion: reduce)').matches);

  level = $derived<GfxLevel>(prefs.v.gfx === 'auto' ? (this.measured ?? 'balance') : prefs.v.gfx);
  /** Частицы, параллакс, живая сцена */
  rich = $derived(this.level !== 'low');
  motion = $derived(prefs.v.motion === 'full' || (prefs.v.motion === 'system' && !this.reducedSystem));
  particles = $derived(this.rich && this.motion);

  constructor() {
    if (typeof matchMedia !== 'undefined')
      matchMedia('(prefers-reduced-motion: reduce)').addEventListener('change', (e) => (this.reducedSystem = e.matches));
  }

  apply() {
    document.documentElement.dataset.gfx = this.level;
  }

  /** Замер 90 кадров после старта: < 40 FPS — слабый ПК, < 55 — баланс. Один раз. */
  measure(): Promise<void> {
    // В скрытом окне браузер душит rAF — замер был бы ложным; ждём, пока окно покажут
    if (document.visibilityState !== 'visible')
      return new Promise((r) => document.addEventListener('visibilitychange', () => r(this.measure()), { once: true }));
    return new Promise((resolve) => {
      let n = 0;
      let t0 = 0;
      const frame = (t: number) => {
        if (!t0) t0 = t;
        if (++n < 90) return requestAnimationFrame(frame);
        const fps = (n - 1) / ((t - t0) / 1000);
        this.fps = Math.round(fps);
        const cores = navigator.hardwareConcurrency || 4;
        this.measured = fps < 40 || cores <= 2 ? 'low' : fps < 55 || cores <= 4 ? 'balance' : 'beauty';
        resolve();
      };
      requestAnimationFrame(frame);
    });
  }
}

export const perf = new Perf();

export const GFX_LABEL: Record<Gfx, string> = {
  auto: 'Авто',
  beauty: 'Красиво',
  balance: 'Баланс',
  low: 'Для слабых ПК',
};
