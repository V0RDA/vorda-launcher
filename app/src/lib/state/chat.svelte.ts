// Чат с друзьями (bridge/chat.ts → /api/messages сайта): непрочитанные по друзьям и открытая переписка.
// Сокетов у сайта нет: открытая переписка опрашивается раз в 4 с, непрочитанные — раз в 30 с, пока открыта
// вкладка «Друзья» или чат, и только когда окно на экране (лаунчер спит — сеть не трогаем).
import { call, isMine, type ChatMessage, type Friend } from '../bridge';
import { sfx } from '../sound/audio';

class ChatState {
  /** Непрочитанные по id друга */
  unread = $state<Record<string, number>>({});
  /** С кем открыт чат */
  peer = $state.raw<Pick<Friend, 'id' | 'nick' | 'avatar' | 'presence' | 'activity'> | null>(null);
  messages = $state.raw<ChatMessage[]>([]);
  loading = $state(false);
  error = $state<string | null>(null);
  sending = $state(false);
  #users = 0;
  #unreadTimer: ReturnType<typeof setInterval> | null = null;
  #peerTimer: ReturnType<typeof setInterval> | null = null;

  get total() {
    return Object.values(this.unread).reduce((a, b) => a + b, 0);
  }

  /** Страница, которой нужны непрочитанные (вкладка «Друзья»): подписка со счётчиком */
  watchUnread(): () => void {
    if (this.#users++ === 0) {
      void this.refreshUnread();
      this.#unreadTimer = setInterval(() => document.visibilityState === 'visible' && void this.refreshUnread(), 30_000);
    }
    return () => {
      if (--this.#users > 0) return;
      if (this.#unreadTimer) clearInterval(this.#unreadTimer);
      this.#unreadTimer = null;
    };
  }
  async refreshUnread() {
    const list = await call('chat_unread').catch(() => null);
    if (!list) return;
    this.unread = Object.fromEntries(list.filter((x) => x.count > 0).map((x) => [x.friendId, x.count]));
  }

  async open(f: NonNullable<ChatState['peer']>) {
    this.close();
    this.peer = f;
    this.messages = [];
    this.error = null;
    this.loading = true;
    sfx('open');
    await this.#load();
    this.loading = false;
    this.#peerTimer = setInterval(() => document.visibilityState === 'visible' && void this.#load(), 4_000);
  }
  async #load() {
    const p = this.peer;
    if (!p) return;
    try {
      const list = await call('chat_history', { friendId: p.id });
      if (this.peer?.id !== p.id) return;
      const before = this.messages.length;
      // новое входящее, пока чат открыт — тихий звук
      if (before && list.length > before && !isMine(list[list.length - 1], p.id)) sfx('notify');
      this.messages = list;
      this.error = null;
      if (this.unread[p.id]) this.unread = { ...this.unread, [p.id]: 0 };
    } catch (e) {
      this.error = (e as Error).message || 'Переписка не открылась — проверь интернет.';
    }
  }

  async send(text: string): Promise<boolean> {
    const p = this.peer;
    const t = text.trim();
    if (!p || !t || this.sending) return false;
    this.sending = true;
    try {
      const m = await call('chat_send', { friendId: p.id, text: t });
      if (this.peer?.id === p.id) this.messages = [...this.messages, m];
      sfx('select');
      return true;
    } catch (e) {
      this.error = (e as Error).message || 'Сообщение не ушло — попробуй ещё раз.';
      return false;
    } finally {
      this.sending = false;
    }
  }

  close() {
    if (this.#peerTimer) clearInterval(this.#peerTimer);
    this.#peerTimer = null;
    this.peer = null;
  }
}

export const chat = new ChatState();
