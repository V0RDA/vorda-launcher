// Студия вдвоём: одна сессия на сборку в этом лаунчере. Хозяин открывает её кнопкой «Позвать в Студию»,
// гость — принимая приглашение. Панели модулей сессию не видят — только hook.ts.
import type { FriendRef } from '$lib/bridge';
import { toasts } from '$lib/state/toasts.svelte';
import { hasCore, mockApi, tauriApi, type DuoApi } from './api';
import { emitChanged, setActive } from './hook';
import type { Link } from './link';
import { MockCore } from './mockcore';
import { DuoSession, type Me } from './session.svelte';

export interface PackInfo {
  name: string;
  minecraft: string;
  loader: string;
}

/** Отпечаток сборки: гость с другой версией игры или загрузчика не войдёт (моды сверяет установка по приглашению). */
export function packPrint(p: PackInfo): string {
  return `${p.loader} ${p.minecraft}`.toLowerCase().slice(0, 128);
}

/** Как позвать друга: в лаунчере — сеть (net.ts), в лаборатории — вторая копия рядом, в превью — сценарный друг. */
export type Connect = (host: DuoSession, friend: FriendRef, pack: PackInfo) => Promise<Link | null>;

class DuoStore {
  sessions = $state<Record<string, DuoSession>>({});
  /** открытый журнал / окно приглашения — по сборке */
  journalFor = $state<string | null>(null);
  inviteFor = $state<string | null>(null);
  /** ждём ответа друга: slug → ник */
  waiting = $state<Record<string, string>>({});

  api: DuoApi = hasCore ? tauriApi : mockApi(new MockCore(demoDocs()));
  connect: Connect = (h, f, p) => defaultConnect(h, f, p);

  of(slug: string): DuoSession | null {
    return this.sessions[slug] ?? null;
  }

  #set(slug: string, s: DuoSession | null) {
    const next = { ...this.sessions };
    if (s) next[slug] = s;
    else delete next[slug];
    this.sessions = next;
    setActive(slug, s && s.status !== 'closed' ? s : null);
  }

  /** Хозяин: открыть сессию (если ещё нет) и позвать друга. */
  async invite(slug: string, me: Me, pack: PackInfo, friend: FriendRef) {
    let s = this.of(slug);
    if (!s || s.status === 'closed') {
      s = await DuoSession.open(slug, me, this.api, packPrint(pack));
      this.#set(slug, s);
    }
    this.waiting = { ...this.waiting, [slug]: friend.nick };
    try {
      const link = await this.connect(s, friend, pack);
      if (link) s.accept(link);
      else toasts.show({ title: `${friend.nick} не ответил`, text: 'Приглашение в Студию закрыто. Позови ещё раз, когда друг будет в лаунчере.', icon: 'info' });
    } catch (e) {
      toasts.error('Не получилось позвать в Студию', (e as Error).message);
    } finally {
      const { [slug]: _, ...rest } = this.waiting;
      this.waiting = rest;
    }
  }

  /** Гость: войти в Студию друга по готовому каналу (после принятия приглашения). */
  join(slug: string, me: Me, pack: PackInfo, link: Link, api: DuoApi = this.api): DuoSession {
    this.of(slug)?.leave();
    const s = DuoSession.join(slug, me, api, packPrint(pack), link);
    this.#set(slug, s);
    return s;
  }

  /** Сессию открыли где-то ещё (лаборатория, тест) — подключить к панелям. */
  attach(slug: string, s: DuoSession) {
    this.#set(slug, s);
  }

  leave(slug: string) {
    this.of(slug)?.leave();
    this.#set(slug, null);
    if (this.journalFor === slug) this.journalFor = null;
  }
}

export const duo = new DuoStore();

// окно закрыли или перезагрузили — попрощаться, чтобы у друга не висел «призрак» (тест на двух профилях, 08.12)
if (typeof window !== 'undefined') {
  window.addEventListener('pagehide', () => {
    for (const s of Object.values(duo.sessions)) if (s.status !== 'closed') s.leave();
  });
}

// ------------------------------------------------------------------ превью без ядра

/** Книга и мир для превью — та же «Мельница», что в моках квестов. */
export function demoDocs() {
  return {
    quests: {
      title: 'Мельница',
      chapters: [
        {
          id: 'C1',
          title: 'Приезд',
          quests: [
            { id: 'Q1', title: '2× хлеб', x: 0, y: 0, rewards: [{ id: 'R1', item: 'minecraft:bread', count: 6 }] },
            { id: 'Q2', title: 'Мотыга', x: 2, y: 0, rewards: [] },
            { id: 'Q3', title: 'Первая пшеница', x: 4, y: 1, rewards: [] },
          ],
        },
        { id: 'C2', title: 'Жернова', quests: [{ id: 'Q4', title: 'Камень для жерновов', x: 0, y: 0, rewards: [] }] },
      ],
    },
    world: { spawn: [0, 64, 0], rules: { doDaylightCycle: true, randomTickSpeed: 3 } },
  };
}

const sleep = (ms: number) => new Promise((r) => setTimeout(r, ms));

/** Превью: друг «принимает» приглашение через пару секунд и правит сам — чтобы увидеть аватарки, курсор и журнал. */
const defaultConnect: Connect = async (host, friend, pack) => {
  if (hasCore) {
    const { connectFriend } = await import('./net');
    return connectFriend(host, friend, pack);
  }
  const { localPair } = await import('./link');
  await sleep(1200);
  const [h, g] = localPair(60);
  const core = new MockCore({});
  const guest = DuoSession.join(`${host.slug}~${friend.nick}`, { nick: friend.nick, avatar: friend.avatar, avatarUrl: friend.avatarUrl }, mockApi(core), host.pack, g);
  void scriptFriend(guest, core);
  return h;
};

/** Сценарный друг: заходит в главу, водит курсором, переименовывает квест, двигает другой. */
export async function scriptFriend(s: DuoSession, core: MockCore, speed = 1) {
  const t = (ms: number) => sleep(ms / speed);
  for (let i = 0; i < 50 && s.status !== 'live'; i++) await t(100);
  if (s.status !== 'live') return;
  const path: [number, number][] = [
    [0.2, 2.4], [0.6, 1.8], [1.1, 1.1], [1.6, 0.6], [2, 0.2], [2.1, 0.1],
  ];
  for (const cur of path) {
    s.here({ m: 'quests', scope: 'chapter:C1', cur, doing: 'правит главу «Приезд»' });
    await t(180);
  }
  s.here({ m: 'quests', scope: 'chapter:C1', sel: 'Q2', cur: [2.1, 0.1], doing: 'правит главу «Приезд»' });
  await t(1400);
  core.edit('quests', 'chapters[C1].quests[Q2].title', 'Железная мотыга');
  emitChanged(s.slug, 'quests'); // своя панель друга перечитала бы сама
  await s.saved('quests');
  await t(1600);
  for (const cur of [[2.4, 0.5], [3, 1], [3.4, 1.6], [3.5, 2]] as [number, number][]) {
    s.here({ m: 'quests', scope: 'chapter:C1', sel: 'Q3', cur, doing: 'двигает квест «Первая пшеница»' });
    await t(160);
  }
  core.edit('quests', 'chapters[C1].quests[Q3].x', 3.5);
  core.edit('quests', 'chapters[C1].quests[Q3].y', 2.5);
  emitChanged(s.slug, 'quests');
  await s.saved('quests');
  await t(900);
  s.here({ m: 'quests', scope: 'chapter:C1', sel: 'Q3', cur: [3.6, 2.6], doing: 'правит главу «Приезд»' });
}
