// Пати с друзьями (волна 3): одно активное пати; статусы участников приходят событием 'party'.
// 01.12 (владелец: «своё пати не видно в «Поиске пати», 1/1, никого не позвать»): пати само публикуется лобби сайта
// (POST lobbies) и держит его пульсом раз в минуту (сайт забывает лобби без пульса за 5 минут); кто вступил в лобби —
// в пати (ядро: party_add_members, мир уже открыт — позовёт сразу). Распустить пати — закрыть лобби.
import { call, on, type LobbyCreate, type LobbyRoom, type Party, type PartyTarget } from '../bridge';
import { app } from './app.svelte';
import { toasts } from './toasts.svelte';
import { sfx } from '../sound/audio';

const BEAT_MS = 60_000;
/** Лобби пати и переключатель «Видно в «Поиске пати»» — по id пати (ядро держит пати, пока лаунчер открыт) */
const KEY = (partyId: string) => 'vorda:party-lobby:' + partyId;
type Saved = { lobbyId: string | null; visible: boolean };
function readSaved(partyId: string): Saved | null {
  try {
    const v = JSON.parse(localStorage.getItem(KEY(partyId)) ?? 'null') as Saved | null;
    return v && typeof v === 'object' ? { lobbyId: typeof v.lobbyId === 'string' ? v.lobbyId : null, visible: v.visible !== false } : null;
  } catch {
    return null;
  }
}

/** Тело POST lobbies из пати: сборка из библиотеки (версия, загрузчик, источник каталога), места — сколько ещё свободно */
export function lobbyBody(p: Party, inst: { packId: string | null; version: string; loader: string; modCount: number | null; cover: string | null } | null): LobbyCreate {
  const pid = inst?.packId ?? '';
  const source = /^cf-/.test(pid) ? 'curseforge' : /^mr-/.test(pid) ? 'modrinth' : pid && !/^local-/.test(pid) ? 'vorda' : 'custom';
  const guests = p.members.filter((m) => m.state !== 'host' && m.state !== 'declined').length;
  const where = p.target.kind === 'pack' ? '' : ` · ${p.target.worldName}`;
  return {
    title: (p.target.name + where).slice(0, 60),
    pack: { name: p.target.name.slice(0, 80), minecraft: inst?.version ?? '', loader: (inst?.loader ?? '').toLowerCase(), source, projectId: source === 'custom' ? '' : pid.replace(/^(cf|mr)-/, ''), mods: inst?.modCount ?? 0, logo: inst?.cover && /^https:\/\//.test(inst.cover) ? inst.cover : '' },
    mode: 'gather',
    // в пати — до 7 человек (хост + 6), друзья, уже позванные из лаунчера, занимают места
    size: Math.max(2, Math.min(7, 7 - guests)),
    tags: [],
    note: 'Хост откроет мир через VORDA Link — приглашение придёт само.',
    voice: true,
  };
}

/** Кто из лобби ещё не в пати (кроме меня и хоста лобби) */
export function lobbyNewcomers(room: LobbyRoom, p: Party, me: string | null): LobbyRoom['members'] {
  return room.members.filter((m) => m.id !== me && m.id !== room.ownerId && !p.members.some((x) => x.id === m.id));
}

class PartyState {
  current = $state.raw<Party | null>(null);
  /** Лобби сайта, если пати видно в «Поиске пати» */
  lobbyId = $state<string | null>(null);
  /** Переключатель в карточке пати: «Видно в «Поиске пати»» (по умолчанию да) */
  visible = $state(true);
  #listening = false;
  #timer: ReturnType<typeof setInterval> | null = null;
  #publishing = false;
  #restored: string | null = null;

  async load() {
    if (!this.#listening) {
      this.#listening = true;
      void on('party', (p) => {
        const before = this.current;
        this.current = p;
        // Кто-то принял приглашение — короткий звук, чтобы хост заметил
        if (p && before && p.members.filter((m) => m.state === 'joined' || m.state === 'ready').length > before.members.filter((m) => m.state === 'joined' || m.state === 'ready').length) sfx('notify', true);
        if (!p) this.#dropLobby();
        else this.#restore();
      });
    }
    this.current = await call('party_current').catch(() => null);
    this.#restore();
  }

  async create(target: PartyTarget, friendIds: string[]) {
    let p = await call('party_create', { target });
    if (friendIds.length) p = await call('party_invite', { partyId: p.id, friendIds });
    this.current = p;
    sfx('ready');
    toasts.ok('Пати создано', friendIds.length ? 'Жми «Запустить»: игра откроет твой мир, и друзья сразу получат приглашение.' : 'Пати видно в «Поиске пати» — кто вступит, сразу окажется в нём. Или позови друзей из карточки.');
    // событие ядра могло прийти раньше ответа — тогда лобби уже публикуется (#restore один раз на пати)
    this.#restore();
  }

  async invite(friendIds: string[]) {
    if (!this.current) return;
    this.current = await call('party_invite', { partyId: this.current.id, friendIds });
  }

  /** Можно ли жать «Запустить всем»: до запуска — всегда; после — когда игра хоста закрыта («Запустить всем снова») */
  get canStart(): boolean {
    const p = this.current;
    if (!p) return false;
    if (p.state === 'gathering') return true;
    return app.game.state !== 'running' && app.game.state !== 'preparing';
  }

  async start() {
    const p = this.current;
    if (!p) return;
    if (app.needAccount()) return;
    app.markOwn(p.target.slug);
    try {
      await call('party_start', { partyId: p.id });
      if (this.lobbyId) void this.#tick();
    } catch (e) {
      toasts.error('Не удалось запустить', (e as Error).message);
    }
  }

  async leave() {
    if (!this.current) return;
    const id = this.current.id;
    this.#dropLobby();
    try {
      localStorage.removeItem(KEY(id));
    } catch {
      /* без хранилища — не страшно */
    }
    await call('party_leave', { partyId: id }).catch(() => {});
    this.current = null;
    sfx('back');
  }

  /** Переключатель «Видно в «Поиске пати»» */
  async setVisible(on: boolean) {
    if (!this.current) return;
    this.visible = on;
    this.#save();
    if (on) return this.#publish(false);
    const id = this.lobbyId;
    this.lobbyId = null;
    this.#save();
    if (id) await call('lobby_close', { id }).catch(() => {});
  }

  /** Хост вышел из своего лобби в комнате лобби («Выйти» в LobbyRoom) — сайт его закрыл: пати больше не видно */
  lobbyClosed(id: string) {
    if (id !== this.lobbyId) return;
    this.lobbyId = null;
    this.visible = false;
    this.#save();
  }

  #save() {
    const p = this.current;
    if (!p) return;
    try {
      localStorage.setItem(KEY(p.id), JSON.stringify({ lobbyId: this.lobbyId, visible: this.visible } satisfies Saved));
    } catch {
      /* без хранилища лобби просто создастся заново */
    }
  }

  /** Окно перезагрузили, а пати в ядре живо — продолжаем пульс своего лобби (или публикуем, если его нет) */
  #restore() {
    const p = this.current;
    if (!p || this.#restored === p.id) return;
    this.#restored = p.id;
    const saved = readSaved(p.id);
    this.visible = saved?.visible ?? true;
    this.lobbyId = saved?.lobbyId ?? null;
    this.#ensureTimer();
    if (this.visible) void (this.lobbyId ? this.#tick() : this.#publish(false));
  }

  #dropLobby() {
    const id = this.lobbyId;
    this.lobbyId = null;
    this.#restored = null;
    if (this.#timer) clearInterval(this.#timer);
    this.#timer = null;
    if (id) void call('lobby_close', { id }).catch(() => {});
  }

  #ensureTimer() {
    // и в скрытом окне: хост в игре, лаунчер свёрнут — лобби должно жить
    this.#timer ??= setInterval(() => void this.#tick(), BEAT_MS);
  }

  async #publish(quiet: boolean) {
    const p = this.current;
    if (!p || !this.visible || this.lobbyId || this.#publishing) return;
    this.#publishing = true;
    try {
      const room = await call('lobby_create', lobbyBody(p, app.library.find((i) => i.slug === p.target.slug) ?? null));
      // пока ждали ответа, пати распустили или скрыли — лобби не нужно
      if (this.current?.id !== p.id || !this.visible) return void call('lobby_close', { id: room.id }).catch(() => {});
      this.lobbyId = room.id;
      this.#save();
      if (p.state !== 'gathering') void this.#tick();
      else void this.#absorb(room);
    } catch (e) {
      if (!quiet) toasts.error('Пати не появилось в «Поиске пати»', `${(e as Error).message} Попробуем ещё раз через минуту.`);
    } finally {
      this.#publishing = false;
    }
  }

  async #tick() {
    const p = this.current;
    if (!p || !this.visible) return;
    const id = this.lobbyId;
    if (!id) return this.#publish(true);
    const room = await call('lobby_beat', { id, status: p.state === 'gathering' ? 'open' : 'playing' }).catch(() => undefined);
    if (room === undefined || id !== this.lobbyId) return; // нет сети — следующий пульс
    if (room === null) {
      // сайт забыл лобби (лаунчер спал дольше 5 минут) — новое
      this.lobbyId = null;
      this.#save();
      return this.#publish(true);
    }
    await this.#absorb(room);
  }

  /** Вступившие в лобби — в пати (ядро добавит, а если мир уже открыт — позовёт сразу) */
  async #absorb(room: LobbyRoom) {
    const p = this.current;
    if (!p) return;
    const fresh = lobbyNewcomers(room, p, app.account?.id ?? null);
    if (!fresh.length) return;
    try {
      const next = await call('party_add_members', { partyId: p.id, members: fresh.map((m) => ({ id: m.id, nick: m.nick, avatar: m.avatar })) });
      const added = fresh.filter((m) => next.members.some((x) => x.id === m.id));
      this.current = next;
      if (!added.length) return;
      sfx('notify', true);
      toasts.ok(added.length === 1 ? `${added[0].nick} вступил в пати` : `В пати вступили: ${added.map((m) => m.nick).join(', ')}`, next.state === 'gathering' ? 'Жми «Запустить всем» — приглашение придёт и ему.' : 'Мир уже открыт — приглашение ушло сразу.');
    } catch {
      /* пати распустили или ядро старое — со следующим пульсом */
    }
  }
}

export const party = new PartyState();
