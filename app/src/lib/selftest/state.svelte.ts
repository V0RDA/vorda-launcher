// «Проверка VORDA»: открыто ли окно и виден ли пункт в настройках. Пункт скрыт от обычных игроков: появляется после
// ссылки vorda://selftest (файл VORDA-Проверка.cmd) или пяти щелчков по номеру версии в «Настройки → Обновления».
const KEY = 'vorda.selftest.unlocked';

function stored(): boolean {
  try {
    return localStorage.getItem(KEY) === '1';
  } catch {
    return false;
  }
}

class SelftestUi {
  open = $state(false);
  /** Открыто ссылкой для второго ПК (vorda://selftest/guest) */
  guest = $state(false);
  unlocked = $state(stored());
  #clicks = 0;
  #clickAt = 0;

  show(guest = false) {
    this.guest = guest;
    this.open = true;
    this.unlock();
  }

  close() {
    this.open = false;
  }

  unlock() {
    this.unlocked = true;
    try {
      localStorage.setItem(KEY, '1');
    } catch {
      /* нет хранилища — пункт останется до перезапуска */
    }
  }

  /** Щелчок по номеру версии: пятый подряд (с паузами меньше 1,5 с) открывает пункт. true — открыли сейчас */
  tap(now = Date.now()): boolean {
    this.#clicks = now - this.#clickAt < 1500 ? this.#clicks + 1 : 1;
    this.#clickAt = now;
    if (this.#clicks >= 5 && !this.unlocked) {
      this.unlock();
      return true;
    }
    return false;
  }
}

export const selftestUi = new SelftestUi();

/** Время шага для людей: «1 мин 05 с», «42 с» */
export function duration(ms: number): string {
  const s = Math.max(0, Math.round(ms / 1000));
  return s >= 60 ? `${Math.floor(s / 60)} мин ${String(s % 60).padStart(2, '0')} с` : `${s} с`;
}

/** Счёт проверок: работает / замечания / не работает */
export function tally(steps: { checks: { status: string }[] }[]): { ok: number; warn: number; fail: number } {
  const all = steps.flatMap((s) => s.checks);
  return { ok: all.filter((c) => c.status === 'ok').length, warn: all.filter((c) => c.status === 'warn').length, fail: all.filter((c) => c.status === 'fail').length };
}

/** Уровень микрофона по кадрам анализатора (0…1, корень из среднего квадрата) */
export function rms(samples: ArrayLike<number>): number {
  if (!samples.length) return 0;
  let sum = 0;
  for (let i = 0; i < samples.length; i++) sum += samples[i] * samples[i];
  return Math.sqrt(sum / samples.length);
}
