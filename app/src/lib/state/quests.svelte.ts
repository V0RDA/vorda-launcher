// Задания недели — одно состояние для шапки, главной и панели: после «Забрать» всё обновляется сразу.
import { call, type Quest } from '../bridge';
import { sortQuests, questState } from '../logic/quests';
import { wallet } from './wallet.svelte';
import { toasts } from './toasts.svelte';
import { sfx } from '../sound/audio';
import { plural } from '../logic/text';

class QuestsState {
  list = $state.raw<Quest[] | null>(null);
  /** Только что забранное задание — для вспышки на карточке */
  justClaimed = $state<string | null>(null);
  busy = $state<string | null>(null);

  sorted = $derived(this.list ? sortQuests(this.list) : []);
  ready = $derived(this.sorted.filter((q) => questState(q) === 'ready').length);
  active = $derived(this.sorted.filter((q) => questState(q) === 'active').length);

  async load() {
    this.list = await call('quests_board').catch(() => this.list ?? []);
  }

  async claim(q: Quest) {
    if (this.busy) return;
    this.busy = q.id;
    try {
      const r = await call('quest_claim', { id: q.id });
      if (!r.ok) {
        toasts.error('Награда не получена', r.message ?? '');
        return;
      }
      const got = r.reward ?? q.reward;
      // показываем, сколько пришло на самом деле (при лимите недели может быть меньше уровня)
      this.list = (this.list ?? []).map((x) => (x.id === q.id ? { ...x, claimed: true, reward: got } : x));
      if (got === 0) {
        // ворды за задания недели закончились (общий лимит 15) — задание засчитано в Паспорт без вордов
        toasts.show({ title: 'Засчитано в Паспорт', text: 'Ворды за задания недели уже получены (лимит — 15). Задание попало в Паспорт.', icon: 'check' });
        sfx('ready');
        return;
      }
      if (r.capped) toasts.show({ title: `+${got} ${plural(got, ['ворд', 'ворда', 'вордов'])}`, text: 'Меньше обычного — упёрлось в недельный лимит вордов за задания (15).', icon: 'check' });
      this.justClaimed = q.id;
      setTimeout(() => this.justClaimed === q.id && (this.justClaimed = null), 1600);
      sfx('ready');
      void wallet.refresh();
    } finally {
      this.busy = null;
    }
  }
}

export const quests = new QuestsState();
