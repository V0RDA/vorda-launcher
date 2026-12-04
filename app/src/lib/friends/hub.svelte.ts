// «Друзья» v2 (04.12): просьбы о приглашении, избранное и свои группы.
// Правило владельца: «Зайти» — только в открытые миры (Наши миры / серверы VORDA). К другу в мир — только по его
// приглашению: «Попросить приглашение» шлёт запрос (site/lib/friends-feed.mjs → invites/ask), друг видит его во
// «Входящих» и тостом и жмёт «Позвать» — дальше обычный путь приглашения (InviteCard → «Принять»).
import { call, type FriendRef, type InviteAsk } from '../bridge';
import { toasts } from '../state/toasts.svelte';
import { prefs } from '../state/prefs.svelte';
import { router } from '../state/router.svelte';
import { sfx } from '../sound/audio';
import type { FriendGroup } from './list';

const KEY = 'vorda:friends-v2';
type Saved = { favs: string[]; groups: FriendGroup[]; feedHidden?: boolean };
function read(): Saved {
  try {
    const v = JSON.parse(localStorage.getItem(KEY) ?? 'null') as Partial<Saved> | null;
    const favs = Array.isArray(v?.favs) ? v.favs.filter((x): x is string => typeof x === 'string').slice(0, 500) : [];
    const groups = Array.isArray(v?.groups)
      ? v.groups
          .filter((g): g is FriendGroup => !!g && typeof g.id === 'string' && typeof g.name === 'string' && Array.isArray(g.members))
          .slice(0, 20)
          .map((g) => ({ id: g.id, name: g.name.slice(0, 24), members: g.members.filter((x) => typeof x === 'string').slice(0, 500) }))
      : [];
    return { favs, groups, feedHidden: v?.feedHidden === true };
  } catch {
    return { favs: [], groups: [] };
  }
}

class FriendsHub {
  /** Кто просит позвать его ко мне в мир (живые) */
  asks = $state.raw<InviteAsk[]>([]);
  favs = $state.raw<ReadonlySet<string>>(new Set());
  groups = $state.raw<FriendGroup[]>([]);
  /** Кого я уже попросил (до ответа): кнопка показывает «Попросили» */
  asked = $state.raw<ReadonlyMap<string, number>>(new Map());
  /** Лента справа скрыта (владелец 04.12: «ленту в друзьях сделай так, чтобы можно было скрыть»); запоминается */
  feedHidden = $state(false);
  #loaded = false;

  load() {
    if (this.#loaded) return;
    this.#loaded = true;
    const s = read();
    this.favs = new Set(s.favs);
    this.groups = s.groups;
    this.feedHidden = !!s.feedHidden;
  }
  toggleFeed() {
    this.feedHidden = !this.feedHidden;
    this.#save();
  }
  #save() {
    try {
      localStorage.setItem(KEY, JSON.stringify({ favs: [...this.favs], groups: this.groups, feedHidden: this.feedHidden }));
    } catch {
      /* без хранилища — до перезапуска */
    }
  }
  toggleFav(id: string) {
    const n = new Set(this.favs);
    if (n.has(id)) n.delete(id);
    else n.add(id);
    this.favs = n;
    this.#save();
  }
  saveGroup(g: FriendGroup) {
    const name = g.name.trim().slice(0, 24) || 'Группа';
    const next = { ...g, name, members: [...new Set(g.members)] };
    this.groups = this.groups.some((x) => x.id === g.id) ? this.groups.map((x) => (x.id === g.id ? next : x)) : [...this.groups, next].slice(0, 20);
    this.#save();
  }
  dropGroup(id: string) {
    this.groups = this.groups.filter((g) => g.id !== id);
    this.#save();
  }

  /** Пришла просьба друга (опрос GET invites, app.svelte.ts → on('invite-ask')) */
  onAsk(a: InviteAsk) {
    if (a.expiresAt <= Date.now()) return;
    const had = this.asks.some((x) => x.from.id === a.from.id);
    this.asks = [a, ...this.asks.filter((x) => x.from.id !== a.from.id && x.expiresAt > Date.now())];
    if (had || prefs.v.dnd) return;
    sfx('notify', true);
    toasts.show({ title: `${a.from.nick} просит позвать к тебе`, text: 'Позови — приглашение придёт ему сразу, лаунчер сам поставит сборку.', icon: 'userPlus', action: { label: 'Позвать', run: () => router.go({ name: 'friends', tab: 'friends' }) } });
  }
  /** Позвал или отказал — просьба закрыта */
  answered(friendId: string, dismiss = false) {
    this.asks = this.asks.filter((x) => x.from.id !== friendId);
    if (dismiss) void call('invite_ask_dismiss', { friendId }).catch(() => {});
  }
  prune(now = Date.now()) {
    if (this.asks.some((a) => a.expiresAt <= now)) this.asks = this.asks.filter((a) => a.expiresAt > now);
  }

  /** «Попросить приглашение» у друга, который играет */
  async askInvite(f: FriendRef) {
    const r = await call('invite_ask', { friendId: f.id }).catch((e) => ({ ok: false as const, message: (e as Error)?.message || 'Не получилось попросить приглашение.' }));
    if (!r.ok) return void toasts.error('Не получилось', r.message);
    this.asked = new Map(this.asked).set(f.id, Date.now());
    sfx('ready');
    toasts.ok(`Попросили ${f.nick} позвать тебя`, 'Как позовёт — всплывёт приглашение: «Принять», и лаунчер сам поставит сборку и зайдёт.');
  }
  /** Попросили недавно (2 мин — как лимит сайта): кнопка неактивна */
  askedRecently(id: string, now = Date.now()) {
    const t = this.asked.get(id);
    return !!t && now - t < 120_000;
  }
}

export const friendsHub = new FriendsHub();
