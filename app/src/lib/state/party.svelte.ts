// Пати с друзьями (волна 3): одно активное пати; статусы участников приходят событием 'party'.
import { call, on, type Party, type PartyTarget } from '../bridge';
import { app } from './app.svelte';
import { toasts } from './toasts.svelte';
import { sfx } from '../sound/audio';

class PartyState {
  current = $state.raw<Party | null>(null);
  #listening = false;

  async load() {
    if (!this.#listening) {
      this.#listening = true;
      void on('party', (p) => {
        const before = this.current;
        this.current = p;
        // Кто-то принял приглашение — короткий звук, чтобы хост заметил
        if (p && before && p.members.filter((m) => m.state === 'joined' || m.state === 'ready').length > before.members.filter((m) => m.state === 'joined' || m.state === 'ready').length) sfx('notify', true);
      });
    }
    this.current = await call('party_current').catch(() => null);
  }

  async create(target: PartyTarget, friendIds: string[]) {
    let p = await call('party_create', { target });
    if (friendIds.length) p = await call('party_invite', { partyId: p.id, friendIds });
    this.current = p;
    sfx('ready');
    toasts.ok('Пати создано', friendIds.length ? 'Жми «Запустить»: игра откроет твой мир, и друзья сразу получат приглашение.' : 'Позови друзей из карточки пати.');
  }

  async invite(friendIds: string[]) {
    if (!this.current) return;
    this.current = await call('party_invite', { partyId: this.current.id, friendIds });
  }

  async start() {
    const p = this.current;
    if (!p) return;
    if (app.needAccount()) return;
    app.markOwn(p.target.slug);
    try {
      await call('party_start', { partyId: p.id });
    } catch (e) {
      toasts.error('Не удалось запустить', (e as Error).message);
    }
  }

  async leave() {
    if (!this.current) return;
    await call('party_leave', { partyId: this.current.id }).catch(() => {});
    this.current = null;
    sfx('back');
  }
}

export const party = new PartyState();
