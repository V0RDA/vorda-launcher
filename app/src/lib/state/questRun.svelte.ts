// «Играть задание» (docs/QUESTS-PLAN.md, 24.11): задание недели идёт в мире, который поднимает сам лаунчер — ядро
// (quest_start) берёт у сайта мир, ставит «VORDA Испытания» и сервер заданий на 127.0.0.1 (Paper + Grim + плагин:
// команды игрока выключены, режим заперт) и запускает игру сразу на него. Ход — событием vorda:quest.
// Раньше кнопка запускала обычную сборку, и прогресс задания не мог появиться.
import { call, on, type Quest, type QuestRun } from '../bridge';
import { sfx } from '../sound/audio';
import { quests } from './quests.svelte';

/** Задание идёт в мире на ПК, который поднимает лаунчер (а не к друзьям / в «Костёр»). */
export const isWorldQuest = (q: Quest) => q.kind === 'world' && typeof q.slot === 'number' && !q.coop;

/** Идёт ли ход (кнопки других заданий в это время выключены). */
export const runBusy = (r: QuestRun | null) => !!r && r.phase !== 'finished' && r.phase !== 'failed';

class QuestRunState {
  run = $state.raw<QuestRun | null>(null);
  #off: (() => void) | null = null;

  get busy() {
    return runBusy(this.run);
  }

  #listen() {
    if (this.#off) return;
    void on('quest', (r) => this.#event(r)).then((off) => {
      if (this.#off) off();
      else this.#off = off;
    });
  }

  #event(r: QuestRun) {
    this.run = r;
    if (r.phase === 'finished') {
      sfx('ready');
      void quests.load();
    } else if (r.phase === 'failed' && !r.needEula) sfx('error');
  }

  /** fresh — создать мир заново (мир на паузе); eula — игрок только что принял EULA Minecraft. */
  async start(q: Quest, opts: { fresh?: boolean; eula?: boolean } = {}) {
    if (this.busy || typeof q.slot !== 'number') return;
    this.#listen();
    this.run = { slot: q.slot, title: q.title, mode: q.mode ?? '', phase: 'preparing', step: 'Берём мир задания у VORDA…' };
    sfx('launch');
    try {
      const r = await call('quest_start', { slot: q.slot, fresh: opts.fresh, eula: opts.eula });
      // событие могло уже продвинуть ход дальше ответа команды
      if (this.run?.slot === r.slot && this.run.phase === 'preparing') this.run = r;
    } catch (e) {
      this.run = { ...this.run!, phase: 'failed', error: (e as Error).message || 'Мир задания не запустился — попробуй ещё раз.' };
      sfx('error');
    }
  }

  close() {
    if (!this.busy) this.run = null;
  }
}

export const questRun = new QuestRunState();
