// Ход попытки испытания сезона (ядро trial.rs → событие vorda:trial): подготовка → игра → сверка → итог.
// Живёт вне страницы: игрок может уйти с «Заданий», а итог придёт после выхода из игры.
import { call, on, type TrialRun } from '../bridge';
import { sfx } from '../sound/audio';
import { toasts } from '../state/toasts.svelte';
import { fmtTime } from './logic';

class TrialRunState {
  run = $state<TrialRun | null>(null);
  /** счётчик итогов — страница перечитывает таблицу, когда он меняется */
  done = $state(0);
  #listening = false;

  get busy() {
    const p = this.run?.phase;
    return p === 'preparing' || p === 'playing' || p === 'checking';
  }

  init() {
    if (this.#listening) return;
    this.#listening = true;
    void call('trial_current').then((r) => r && (this.run = r)).catch(() => {});
    void on('trial', (r) => this.#apply(r));
  }

  #apply(r: TrialRun) {
    const was = this.run?.phase;
    this.run = r;
    if (r.phase === was) return;
    if (r.phase === 'finished' && r.result) {
      this.done++;
      sfx('ready');
      const t = r.result.completed ? fmtTime(r.result.timeMs) : null;
      if (t) toasts.ok(r.result.best ? `Новый лучший результат: ${t}` : `Попытка засчитана: ${t}`, r.result.place ? `${r.result.place} место в таблице${r.result.status === 'review' ? ' · запись на проверке' : ''}` : undefined);
      else toasts.ok('Попытка завершена', 'Цель не достигнута — в таблицу идёт только законченная попытка.');
    } else if (r.phase === 'failed') {
      this.done++;
      toasts.error('Попытка не засчитана', r.error ?? undefined);
    }
  }

  async start(id: string) {
    this.init();
    try {
      this.#apply(await call('trial_start', { id }));
    } catch (e) {
      toasts.error('Не получилось начать', e instanceof Error ? e.message : String(e));
    }
  }
  close() {
    if (!this.busy) this.run = null;
  }
}

export const trialRun = new TrialRunState();
