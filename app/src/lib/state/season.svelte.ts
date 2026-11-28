// Сезонная тема (docs/ideas/winter-2026.md). Дата перепроверяется раз в сутки — в полночь, без опроса.
import { msToMidnight, winterInfo, winterOn } from '../logic/season';
import { prefs } from './prefs.svelte';

class Season {
  today = $state(new Date());
  /** Где сейчас сезон по календарю (null — не зима), независимо от настройки */
  info = $derived(winterInfo(this.today));
  /** Зимняя тема включена: снег, гирлянда, баннер, фильтр «Зима» */
  winter = $derived(winterOn(prefs.v.season, this.today));
  /** Главная → Мастерская: открыть сразу зимнюю коллекцию */
  wantWinterShelf = false;
  #timer: ReturnType<typeof setTimeout> | null = null;

  start() {
    if (this.#timer) return;
    const tick = () => {
      this.today = new Date();
      this.#timer = setTimeout(tick, msToMidnight(this.today) + 1000);
    };
    this.#timer = setTimeout(tick, msToMidnight(this.today) + 1000);
  }

  apply(on: boolean) {
    const r = document.documentElement;
    if (on) r.dataset.season = 'winter';
    else delete r.dataset.season;
  }
}

export const season = new Season();
