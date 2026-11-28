// Чат с друзьями в лаунчере: личная переписка сайта (site/lib/service.mjs, /api/messages — таблица direct_messages).
// Писать можно только друзьям, до 500 знаков, не больше 30 сообщений в минуту. Ядро пропускает messages и
// messages?with=<id> в белом списке vorda_api. Мок — localStorage с короткими ответами друзей.

/** Своё сообщение в переписке с другом — то, что ушло ему (id своего аккаунта для этого не нужен) */
export const isMine = (m: ChatMessage, friendId: string) => m.toUser === friendId;

export interface ChatMessage {
  id: string;
  fromUser: string;
  toUser: string;
  text: string;
  createdAt: string;
  readAt: string | null;
}
export interface ChatCommands {
  /** Последние 60 сообщений с другом (заодно отмечает входящие прочитанными) */
  chat_history: [{ friendId: string }, ChatMessage[]];
  chat_send: [{ friendId: string; text: string }, ChatMessage];
  /** Непрочитанные по друзьям */
  chat_unread: [void, { friendId: string; count: number; last: string }[]];
}

/** Предел сайта на сообщение */
export const CHAT_MAX = 500;

type Api = <R>(method: 'GET' | 'POST' | 'PUT' | 'DELETE', route: string, body?: object) => Promise<{ status: number; data: R }>;
type Handlers = { [K in keyof ChatCommands]: (a: ChatCommands[K][0]) => Promise<ChatCommands[K][1]> };
type MockHandlers = { [K in keyof ChatCommands]: (a: ChatCommands[K][0]) => Promise<ChatCommands[K][1]> | ChatCommands[K][1] };

const msg = (m: Record<string, unknown>): ChatMessage => ({
  id: String(m.id ?? ''),
  fromUser: String(m.fromUser ?? m.from_user ?? ''),
  toUser: String(m.toUser ?? m.to_user ?? ''),
  text: String(m.text ?? ''),
  createdAt: String(m.createdAt ?? m.created_at ?? ''),
  readAt: (m.readAt ?? m.read_at ?? null) as string | null,
});

export function chatTauri(api: Api): Handlers {
  const fail = (r: { status: number; data: unknown }, text: string) => {
    if (r.status >= 400) throw new Error((r.data as { error?: string } | null)?.error ?? text);
  };
  return {
    async chat_history({ friendId }) {
      const r = await api<{ items?: Record<string, unknown>[] }>('GET', `messages?with=${encodeURIComponent(friendId)}`);
      fail(r, 'Переписка не открылась — проверь интернет.');
      return (r.data.items ?? []).map(msg);
    },
    async chat_send({ friendId, text }) {
      const r = await api<{ message?: Record<string, unknown> }>('POST', 'messages', { to: friendId, text: text.slice(0, CHAT_MAX) });
      fail(r, 'Сообщение не ушло — попробуй ещё раз.');
      return msg(r.data.message ?? {});
    },
    async chat_unread() {
      const r = await api<{ items?: { user_id: string; count: number; last: string }[] }>('GET', 'messages/unread');
      if (r.status >= 400) return [];
      return (r.data.items ?? []).map((x) => ({ friendId: String(x.user_id), count: Number(x.count) || 0, last: String(x.last ?? '') }));
    },
  };
}

// ---- браузерный мок
const KEY = 'vorda.mock.chat';
const ME = 'me';
const load = (): ChatMessage[] => {
  try {
    return JSON.parse(localStorage.getItem(KEY) || 'null') ?? seed();
  } catch {
    return seed();
  }
};
const save = (l: ChatMessage[]) => {
  try {
    localStorage.setItem(KEY, JSON.stringify(l.slice(-400)));
  } catch {
    /* приватный режим */
  }
};
function seed(): ChatMessage[] {
  const t = (min: number) => new Date(Date.now() - min * 60_000).toISOString();
  return [
    { id: 'c1', fromUser: 'u1', toUser: ME, text: 'Го в Immortal вечером? Я открою мир', createdAt: t(42), readAt: t(40) },
    { id: 'c2', fromUser: ME, toUser: 'u1', text: 'Давай, после восьми', createdAt: t(39), readAt: t(38) },
    { id: 'c3', fromUser: 'u1', toUser: ME, text: 'Нашёл крепость незера, бери огнестойкость', createdAt: t(6), readAt: null },
    { id: 'c4', fromUser: 'u2', toUser: ME, text: 'Видел новый танец в Мастерской?', createdAt: t(15), readAt: null },
  ];
}
const REPLIES = ['Ага, понял', 'Захожу через пару минут', 'Ок, жду в мире', 'Ха, давай', 'Сейчас посмотрю'];

export const chatMock: MockHandlers = {
  chat_history({ friendId }) {
    const all = load().map((m) => (m.fromUser === friendId && m.toUser === ME && !m.readAt ? { ...m, readAt: new Date().toISOString() } : m));
    save(all);
    return all.filter((m) => (m.fromUser === friendId && m.toUser === ME) || (m.fromUser === ME && m.toUser === friendId)).slice(-60);
  },
  chat_send({ friendId, text }) {
    const m: ChatMessage = { id: 'c' + Date.now(), fromUser: ME, toUser: friendId, text: text.slice(0, CHAT_MAX), createdAt: new Date().toISOString(), readAt: null };
    save([...load(), m]);
    // друг отвечает через пару секунд — видно, как чат подхватывает новые сообщения
    setTimeout(() => save([...load(), { id: 'c' + Date.now(), fromUser: friendId, toUser: ME, text: REPLIES[Math.floor(Math.random() * REPLIES.length)], createdAt: new Date().toISOString(), readAt: null }]), 2500);
    return m;
  },
  chat_unread() {
    const by = new Map<string, { count: number; last: string }>();
    for (const m of load()) if (m.toUser === ME && !m.readAt) by.set(m.fromUser, { count: (by.get(m.fromUser)?.count ?? 0) + 1, last: m.createdAt });
    return [...by].map(([friendId, v]) => ({ friendId, ...v }));
  },
};
