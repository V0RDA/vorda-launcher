// Концепции быстрого чата с друзьями (30.11, пожелание из TG: «удобные кнопки чата с другом на главной»). Владелец
// смотрит их в лаунчере и выбирает: ?chat=1 — «Сообщения» в шапке, ?chat=2 — док друзей справа, ?chat=3 — карточка
// чатов на главной, ?chat=0 — как сейчас. Выбор запоминается (localStorage), у игроков по умолчанию ничего не меняется.
import { call, type Friend } from '../bridge';
import { chat } from './chat.svelte';

const KEY = 'vorda.chatConcept';
function initial(): '' | '1' | '2' | '3' {
  try {
    const q = new URLSearchParams(location.search).get('chat');
    if (q !== null) localStorage.setItem(KEY, q === '0' ? '' : q);
    const v = localStorage.getItem(KEY) ?? '';
    return v === '1' || v === '2' || v === '3' ? v : '';
  } catch {
    return '';
  }
}

class ChatConcept {
  mode = $state<'' | '1' | '2' | '3'>(initial());
  friends = $state.raw<Friend[]>([]);
  #timer: ReturnType<typeof setInterval> | null = null;
  #off: (() => void) | null = null;

  /** Друзья и непрочитанные — пока показана хоть одна из концепций */
  start() {
    if (this.#timer) return;
    const load = () => void call('friends_list').then((f) => (this.friends = f)).catch(() => {});
    load();
    this.#off = chat.watchUnread();
    this.#timer = setInterval(() => document.visibilityState === 'visible' && load(), 30_000);
  }
  stop() {
    if (this.#timer) clearInterval(this.#timer);
    this.#timer = null;
    this.#off?.();
    this.#off = null;
  }

  /** Сначала с непрочитанными, потом в игре, в сети, остальные */
  get sorted(): Friend[] {
    const rank = (f: Friend) => (chat.unread[f.id] ? 0 : f.presence === 'playing' ? 1 : f.presence === 'online' ? 2 : f.presence === 'away' ? 3 : 4);
    return [...this.friends].sort((a, b) => rank(a) - rank(b) || a.nick.localeCompare(b.nick));
  }
  get online(): Friend[] {
    return this.sorted.filter((f) => f.presence !== 'offline' || chat.unread[f.id]);
  }
}

export const chatConcept = new ChatConcept();
