// Студия вдвоём: сессия у хозяина и у гостя. Хозяин — источник правды: правки гостей идут к нему, его ядро сверяет и
// применяет, он рассылает пронумерованные правки всем. Гость правит у себя, шлёт хозяину, получает подтверждение
// или конфликт. Присутствие (где кто, курсор) — отдельными сообщениями, в журнал не попадает.
import type { AvatarId } from '$lib/bridge';
import type { DuoApi } from './api';
import { bumpRev, duoLock, emitChanged } from './hook';
import type { Link } from './link';
import { mergeJournal, throttle } from './logic';
import type { ConflictView, Here, LinkPath, Member, ModuleId, Msg, Op } from './types';
import { MODULES } from './types';

export const MAX_GUESTS = 3;

export interface Me {
  nick: string;
  avatar: AvatarId;
  avatarUrl?: string | null;
}

export type Status = 'connecting' | 'live' | 'closed';

/** Почему гость вне сессии — по-русски. */
export function byeText(why: string): string {
  switch (why) {
    case 'kicked':
      return 'Хозяин закрыл тебе доступ.';
    case 'pack':
      return 'У тебя другая сборка — обнови её до версии друга.';
    case 'full':
      return 'В Студии уже трое гостей — больше нельзя.';
    case 'closed':
      return 'Хозяин закрыл Студию вдвоём.';
    case 'left':
      return 'Ты вышел из Студии друга.';
    default:
      return 'Связь с хозяином пропала.';
  }
}

export class DuoSession {
  members = $state<Member[]>([]);
  journal = $state<Op[]>([]);
  conflicts = $state<ConflictView[]>([]);
  status = $state<Status>('connecting');
  /** почему закрыто / что не так — по-русски */
  note = $state('');
  path = $state<LinkPath>('local');
  /** последние правки друзей — для всплывающей строки «Миша: Квест «Хлеб»: название …» */
  recent = $state<Op[]>([]);

  #links = new Map<string, Link>();
  #queue: Promise<unknown> = Promise.resolve();
  #sendHere: (h: Here) => void;
  #last: Here = {};
  #beat: ReturnType<typeof setInterval> | null = null;

  private constructor(
    readonly role: 'host' | 'guest',
    readonly slug: string,
    readonly me: Me,
    readonly api: DuoApi,
    readonly pack: string,
  ) {
    this.#sendHere = throttle((h: Here) => this.#broadcastHere(this.me.nick, h), 100);
    // «я здесь» раз в 8 с, пока окно на экране: иначе друг через 20 с увидит «отошёл», хотя ты просто читаешь
    this.#beat = setInterval(() => {
      if (this.status !== 'live' || (typeof document !== 'undefined' && document.visibilityState === 'hidden')) return;
      this.#touch(this.me.nick, this.#last);
      this.#broadcastHere(this.me.nick, this.#last);
    }, 8000);
  }

  get host() {
    return this.role === 'host';
  }

  /** Хозяин открывает сессию: база = сейчас, гостей пока нет. */
  static async open(slug: string, me: Me, api: DuoApi, pack: string): Promise<DuoSession> {
    const s = new DuoSession('host', slug, me, api, pack);
    await api.begin(slug);
    s.journal = await api.journal(slug).catch(() => []);
    s.members = [{ ...me, host: true, seen: Date.now() }];
    s.status = 'live';
    return s;
  }

  /** Гость входит по каналу до хозяина: «привет» → хозяин присылает документы и журнал. */
  static join(slug: string, me: Me, api: DuoApi, pack: string, link: Link): DuoSession {
    const s = new DuoSession('guest', slug, me, api, pack);
    s.#links.set('host', link);
    s.path = link.path;
    link.onMessage((m) => s.#serial(() => s.#guestMsg(m)));
    link.onClose((why) => s.#closed(byeText(why)));
    link.send({ t: 'hello', v: 1, nick: me.nick, avatar: me.avatar, avatarUrl: me.avatarUrl ?? null, slug, pack });
    return s;
  }

  /** Все входящие обрабатываем по одному: правки одного модуля не должны обгонять друг друга. */
  #serial<T>(job: () => Promise<T>): Promise<T> {
    const next = this.#queue.then(job, job);
    this.#queue = next.catch(() => undefined);
    return next;
  }

  // ------------------------------------------------------------------ хозяин

  /** Новый канал от гостя (после приглашения и встречи). */
  accept(link: Link) {
    if (!this.host) return;
    let nick: string | null = null;
    link.onMessage((m) =>
      this.#serial(async () => {
        if (m.t === 'hello') {
          if (nick) return;
          if (this.#links.size >= MAX_GUESTS) return link.close('full');
          if (m.pack !== this.pack) {
            link.send({ t: 'bye', nick: this.me.nick, why: 'pack' });
            return link.close('pack');
          }
          nick = m.nick;
          this.#links.get(nick)?.close('replaced');
          this.#links.set(nick, link);
          this.path = link.path;
          const docs = await this.api.snapshot(this.slug);
          // постройка мира — до документов: ядро гостя соберёт по ней стартовый мир, когда запишет конфиг
          if ((docs.world as { source?: { kind?: string } } | null | undefined)?.source?.kind) await this.#sendFiles('world', [link]);
          this.members = [...this.members.filter((x) => x.nick !== m.nick), { nick: m.nick, avatar: m.avatar, avatarUrl: m.avatarUrl ?? null, host: false, seen: Date.now(), path: link.path }];
          link.send({ t: 'welcome', host: this.me.nick, members: this.members, docs, journal: this.journal.slice(-500) });
          this.#broadcast({ t: 'members', members: this.members }, m.nick);
          return;
        }
        if (!nick) return; // до «привета» — ничего
        if (m.t === 'ops') return this.#hostApply(m.batch, nick, false, link);
        if (m.t === 'here') return this.#here(nick, m.here, nick);
        if (m.t === 'bye') return link.close('left');
      }),
    );
    link.onClose(() => {
      if (!nick || this.#links.get(nick) !== link) return;
      this.#links.delete(nick);
      this.members = this.members.filter((x) => x.nick !== nick);
      this.#broadcast({ t: 'members', members: this.members });
    });
  }

  /** notify — ядро записало файл модуля за панель (правка друга, отмена): панель перечитает. */
  async #hostApply(batch: Op[], by: string, fromHost: boolean, reply?: Link, notify = by !== this.me.nick) {
    const m = batch[0]?.m;
    if (!m) return;
    // запись по очереди с автосохранением панели (hook.duoLock), счётчик — до того, как очередь отпустят
    const r = await duoLock(this.slug, m, async () => {
      const r = await this.api.hostReceive(this.slug, batch, by, fromHost).catch((e: Error) => ({ t: 'rejected' as const, why: e.message }));
      if (r.t === 'applied' && r.ops.length && notify) bumpRev(this.slug, m);
      return r;
    });
    if (r.t === 'applied') {
      if (!r.ops.length) return;
      this.journal = mergeJournal(this.journal, r.ops);
      // хозяин сменил карту — сначала файл постройки, потом правки (тест на двух профилях, 08.12)
      if (fromHost && r.ops.some((o) => o.m === 'world' && /^(source|mode)\b/.test(o.path))) await this.#sendFiles('world', [...this.#links.values()]);
      this.#broadcast({ t: 'applied', ops: r.ops });
      if (by !== this.me.nick) this.#remember(r.ops);
      if (notify) emitChanged(this.slug, m);
    } else if (r.t === 'conflict') {
      if (reply) reply.send({ t: 'conflict', conflicts: r.conflicts });
      else this.conflicts = [...this.conflicts, ...r.conflicts];
    } else {
      if (reply) reply.send({ t: 'rejected', why: r.why });
      else this.note = r.why;
    }
  }

  /** Файлы модуля, без которых документ у гостя не записать. Мир: постройка (стартовый мир гость соберёт сам). */
  async #sendFiles(m: ModuleId, to: Link[]) {
    const names = m === 'world' ? ['source.vsw'] : [];
    for (const name of names) {
      const f = await this.api.fileGet(this.slug, m, name).catch(() => null);
      if (!f) continue; // «Мир-шаблон» — постройки нет
      for (const l of to) l.send({ t: 'file', m, name: f.name, data: f.data });
    }
  }

  kick(nick: string) {
    const l = this.#links.get(nick);
    if (!l) return;
    l.send({ t: 'bye', nick: this.me.nick, why: 'kicked' });
    l.close('kicked');
  }

  // ------------------------------------------------------------------ гость

  async #guestMsg(m: Msg) {
    switch (m.t) {
      case 'welcome': {
        const ids = Object.keys(m.docs) as ModuleId[];
        await this.#locked(ids, async () => {
          await this.api.adopt(this.slug, m.docs);
          for (const id of ids) bumpRev(this.slug, id);
        });
        this.journal = mergeJournal([], m.journal);
        this.members = m.members;
        this.status = 'live';
        for (const id of ids) emitChanged(this.slug, id);
        return;
      }
      case 'applied': {
        if (!m.ops.length) return;
        const theirs = m.ops.some((o) => o.by !== this.me.nick);
        await this.#locked([m.ops[0].m], async () => {
          await this.api.guestReceive(this.slug, m.ops);
          if (theirs) bumpRev(this.slug, m.ops[0].m);
        });
        this.journal = mergeJournal(this.journal, m.ops);
        if (theirs) {
          this.#remember(m.ops.filter((o) => o.by !== this.me.nick));
          emitChanged(this.slug, m.ops[0].m);
        }
        return;
      }
      case 'file':
        // только хозяин шлёт файлы; ядро ещё раз проверит вид и размер (никаких jar и скриптов)
        await this.api.filePut(this.slug, m.m, m.name, m.data, true).catch((e: Error) => (this.note = e.message));
        return;
      case 'conflict':
        this.conflicts = [...this.conflicts, ...m.conflicts.filter((c) => c.op.by === this.me.nick || !c.op.by)];
        return;
      case 'rejected':
        this.note = m.why;
        return;
      case 'members':
        this.members = m.members.map((x) => ({ ...x, seen: Date.now() }));
        return;
      case 'here':
        this.#touch(m.nick, m.here);
        return;
      case 'bye':
        this.#closed(byeText(m.why ?? 'closed'));
        return;
    }
  }

  /** Запись нескольких модулей разом (документы от хозяина) — по очереди с панелями каждого. */
  #locked<T>(ms: ModuleId[], job: () => Promise<T>): Promise<T> {
    const [first, ...rest] = ms;
    return first ? duoLock(this.slug, first, () => this.#locked(rest, job)) : job();
  }

  // ------------------------------------------------------------------ общее

  /** Панель модуля сохранила: считаем свои правки и отправляем (хозяин — применяет сразу). */
  saved(m: ModuleId) {
    return this.#serial(async () => {
      if (this.status !== 'live') return;
      const ops = await this.api.local(this.slug, m, this.me.nick);
      if (!ops.length) return;
      if (this.host) return this.#hostApply(ops, this.me.nick, true);
      this.#links.get('host')?.send({ t: 'ops', batch: ops });
    });
  }

  /** Конфликт: «Оставить моё» или «Взять у друга». */
  resolve(c: ConflictView, keepMine: boolean) {
    return this.#serial(async () => {
      this.conflicts = this.conflicts.filter((x) => x !== c && x.op.id !== c.op.id);
      const op = await this.#locked([c.op.m], async () => {
        const op = await this.api.resolve(this.slug, c, keepMine);
        if (!keepMine) bumpRev(this.slug, c.op.m);
        return op;
      });
      if (!keepMine) emitChanged(this.slug, c.op.m);
      if (!op) return;
      if (this.host) return this.#hostApply([op], this.me.nick, true);
      this.#links.get('host')?.send({ t: 'ops', batch: [op] });
    });
  }

  /** Отменить правку из журнала (свою или чужую): обратная правка с той же сверкой. */
  undo(seq: number) {
    return this.#serial(async () => {
      const op = await this.api.undoOp(this.slug, seq, this.me.nick).catch((e: Error) => {
        this.note = e.message;
        return null;
      });
      if (!op) return;
      if (this.host) {
        await this.#hostApply([op], this.me.nick, true, undefined, true);
      } else this.#links.get('host')?.send({ t: 'ops', batch: [op] });
    });
  }

  /** Где я: модуль, глава, выделенный объект, курсор. Не чаще 10 раз в секунду. */
  here(h: Here) {
    if (this.status !== 'live') return;
    this.#last = h;
    this.#touch(this.me.nick, h);
    this.#sendHere(h);
  }

  #broadcastHere(nick: string, here: Here) {
    if (this.host) this.#broadcast({ t: 'here', nick, here });
    else this.#links.get('host')?.send({ t: 'here', nick, here });
  }

  #here(nick: string, h: Here, from: string) {
    this.#touch(nick, h);
    this.#broadcast({ t: 'here', nick, here: h }, from);
  }

  #touch(nick: string, h: Here) {
    this.members = this.members.map((x) => (x.nick === nick ? { ...x, m: h.m, scope: h.scope, sel: h.sel, cur: h.cur, doing: h.doing, seen: Date.now() } : x));
  }

  #broadcast(m: Msg, except?: string) {
    for (const [nick, l] of this.#links) if (nick !== except) l.send(m);
  }

  #remember(ops: Op[]) {
    this.recent = [...ops, ...this.recent].slice(0, 5);
  }

  #closed(why: string) {
    if (this.status === 'closed') return;
    if (this.#beat) clearInterval(this.#beat);
    this.status = 'closed';
    this.note = why;
  }

  /** Выйти (гость) или закрыть сессию для всех (хозяин). */
  leave() {
    const why = this.host ? 'closed' : 'left';
    this.#broadcast({ t: 'bye', nick: this.me.nick, why });
    for (const l of this.#links.values()) l.close(why);
    this.#links.clear();
    this.#closed(this.host ? 'Студия вдвоём закрыта.' : 'Ты вышел из Студии друга.');
  }

  /** Модули, о которых сессия знает (для «все правки синхронизированы»). */
  static readonly modules = MODULES;
}
