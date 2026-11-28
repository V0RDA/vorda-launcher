// Настройки: загружаются из Rust, меняются мгновенно, сохраняются с задержкой 300 мс.
import { call, type Preferences } from '../bridge';
import { DEFAULT_PREFS_UI } from './defaults';
import { applyUiZoom } from '../shell/uiZoom';

class Prefs {
  v = $state<Preferences>({ ...DEFAULT_PREFS_UI });
  loaded = $state(false);
  saving = $state(false);
  #timer: ReturnType<typeof setTimeout> | null = null;

  async load() {
    try {
      this.v = { ...DEFAULT_PREFS_UI, ...(await call('read_preferences')) };
    } catch {
      /* остаёмся на значениях по умолчанию */
    }
    this.loaded = true;
    this.apply();
  }

  set<K extends keyof Preferences>(key: K, value: Preferences[K]) {
    if (this.v[key] === value) return;
    this.v[key] = value;
    this.apply();
    this.#queue();
  }

  #queue() {
    if (this.#timer) clearTimeout(this.#timer);
    this.saving = true;
    this.#timer = setTimeout(async () => {
      this.#timer = null;
      try {
        await call('save_preferences', { prefs: $state.snapshot(this.v) as Preferences });
      } finally {
        this.saving = false;
      }
    }, 300);
  }

  /** Применить к документу то, что видно сразу: акцент, движение. Графика — в perf. */
  apply() {
    const r = document.documentElement;
    r.dataset.accent = this.v.accent;
    r.dataset.motion = this.v.motion === 'reduced' ? 'reduce' : this.v.motion === 'full' ? 'full' : '';
    // масштаб интерфейса 90–150 %: зум webview (shell/uiZoom.ts), раскладка перестраивается сама
    void applyUiZoom(this.v.uiScale);
  }
}

export const prefs = new Prefs();
