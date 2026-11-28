// Пульс сборки — сюрприз к обновлению 01.12 (docs/features/pulse.md). Два замка, как у Киноленты и Музея:
// 1) флаг сборки `VITE_VORDA_PULSE=1` (интерфейс) и `VORDA_PULSE=1` (ядро, pulse::BUILD). Без него Rollup выкидывает
//    import() целиком: в публичном бандле нет ни карточки, ни вкладки, ни их строк, и labs_get даже не вызывается;
// 2) во внутренней сборке тестер включает Пульс файлом labs.json (ядро сообщает это через labs_get).
import { call } from '../bridge';

export const PULSE_ON: boolean = import.meta.env.VITE_VORDA_PULSE === '1';

// Условие на import.meta.env — в этом же модуле, чтобы при выключенном флаге импорт вырезался из сборки.
export const loadPulseCard = PULSE_ON ? () => import('../shell/PulseCard.svelte') : null;
export const loadPulsePanel = PULSE_ON ? () => import('../components/PulsePanel.svelte') : null;

class Labs {
  /** Пульс включён и в сборке, и тестером (labs.json) */
  pulse = $state(false);

  constructor() {
    if (!PULSE_ON) return;
    // Старое ядро без labs_get — всё выключено.
    void call('labs_get')
      .then((l) => (this.pulse = !!l.pulse))
      .catch(() => {});
  }
}

export const labs = new Labs();
