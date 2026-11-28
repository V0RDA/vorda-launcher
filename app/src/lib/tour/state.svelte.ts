// Состояние обучения: вопрос «показать, где что?» после первого входа аккаунта на этом ПК, шаги, итог.
// Итог (прошёл или отказался) — в localStorage по аккаунту: второй раз сам не спрашивает. Повтор — из Настроек.
import { TOUR_STEPS } from './steps';

const key = (account: string) => 'vorda.ui.tour.' + account;

class Tour {
  /** Карточка-вопрос «Показать, где что?» */
  ask = $state(false);
  /** Номер шага или null — обучение не идёт */
  step = $state<number | null>(null);
  private account = '';

  get active(): boolean {
    return this.ask || this.step !== null;
  }

  /** Первый вход аккаунта на этом ПК: спросить, если ещё не спрашивали. */
  offer(account: string) {
    this.account = account;
    try {
      if (localStorage.getItem(key(account))) return;
    } catch {
      return; // без хранилища не спрашиваем — иначе спрашивали бы при каждом запуске
    }
    this.ask = true;
  }

  start(account?: string) {
    if (account) this.account = account;
    this.ask = false;
    this.step = 0;
  }

  next() {
    if (this.step === null) return;
    if (this.step + 1 >= TOUR_STEPS.length) this.finish('done');
    else this.step++;
  }

  back() {
    if (this.step !== null && this.step > 0) this.step--;
  }

  finish(result: 'done' | 'skipped') {
    this.ask = false;
    this.step = null;
    try {
      if (this.account) localStorage.setItem(key(this.account), result);
    } catch {
      /* нет хранилища — не страшно */
    }
  }
}

export const tour = new Tour();
