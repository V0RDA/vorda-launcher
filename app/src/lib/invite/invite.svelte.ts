// «Играть со мной» у приглашённого (docs/handoff/play-link.md, основа — docs/features/invite-link.md §7):
// playvorda.ru/i/<код> → vorda://invite/<код> (или установщик / подхват после первого входа) → карточка
// «Петя зовёт в мир «Остров» · сборка X · N МБ» → одна кнопка «Установить и зайти»:
//   гашение (= дружба) → сборка (каталог VORDA по id, своя — точные моды по рецепту) → поверх неё OptiFine, шейдеры
//   и ресурспаки друга (Modrinth, SHA-1) и его выбор шейдера → мир открыт — сразу вход (friend_join: без перезапуска,
//   если игра уже идёт — .vorda/join.request, VORDA Link 1.0.4+) / закрыт — понятно почему и «Напомнить, когда откроет».
// Код живёт здесь и в localStorage, пока игрок входит или регистрируется: приглашение «висит сверху и не теряется»,
// а нажатое до входа «Установить и зайти» продолжится само сразу после входа.
import { call, errCode, extrasRefs, inviteError, INVITE_CODE, on, type InviteHostState, type Invite, type InviteLinkRedeemed, type InviteLinkView } from '../bridge';
import { app } from '../state/app.svelte';
import { router } from '../state/router.svelte';
import { toasts } from '../state/toasts.svelte';
import { sfx } from '../sound/audio';
import { addReminder, dropReminder, liveReminders, openedTitle, parseReminders, type Reminder } from './remind';

const KEY = 'vorda.invite.pending';
const REMIND_KEY = 'vorda.invite.remind';
/** подхват по IP — один раз на установку (первый вход), чтобы не предлагать чужие приглашения за общим NAT */
const HANDOFF_KEY = 'vorda.invite.handoff-done';
export type InviteStep = 'pack' | 'extras' | 'join';
export type InvitePhase =
  | { s: 'loading' }
  | { s: 'view'; v: InviteLinkView }
  | { s: 'redeeming'; v: InviteLinkView }
  | { s: 'installing'; v: InviteLinkView; r: InviteLinkRedeemed; step: InviteStep; progress: number | null; detail: string }
  | { s: 'waiting'; v: InviteLinkView; r: InviteLinkRedeemed; slug: string | null; host: InviteHostState; checks: number }
  | { s: 'open'; v: InviteLinkView; r: InviteLinkRedeemed; slug: string | null }
  | { s: 'error'; code: string | null; nick: string; text: string; action: 'ask' | 'catalog' | 'retry'; v?: InviteLinkView };

const store = {
  get: (k: string) => {
    try {
      return localStorage.getItem(k);
    } catch {
      return null;
    }
  },
  set: (k: string, v: string | null) => {
    try {
      if (v === null) localStorage.removeItem(k);
      else localStorage.setItem(k, v);
    } catch {
      /* приватный режим */
    }
  },
};

/** Где друг: мир открыт → 'open'; иначе по статусу из списка друзей */
async function hostState(id: string): Promise<InviteHostState> {
  if (await call('invite_link_world_open', { friendId: id }).catch(() => false)) return 'open';
  const f = await call('friends_list')
    .then((l) => l.find((x) => x.id === id) ?? null)
    .catch(() => null);
  return f?.presence === 'playing' ? 'playing' : f?.presence === 'online' || f?.presence === 'away' ? 'online' : 'offline';
}

/** Вход к другу в свою копию его сборки: friend_join сверит сборку, при идущей игре зайдёт без перезапуска */
function joinHost(host: { id: string; nick: string }, slug: string | null, identity: Record<string, unknown> | null, recipe: unknown) {
  const via = { id: `link-${host.id}`, from: host, packId: '', packName: '', world: null, expiresAt: 0, address: null, identity, recipe: (recipe as Record<string, unknown> | null) ?? null, trust: slug } as Invite;
  return app.joinFriend(host, false, via);
}

/** Задание установки сборки каталога: ждём install-progress с её id (или jobId) до done */
function waitInstall(id: string, onProgress: (p: number, stage: string) => void): Promise<string | null> {
  return new Promise((resolve) => {
    let off: (() => void) | null = null;
    void on('install-progress', (p) => {
      if (p.id !== id && p.jobId !== id) return;
      if (!p.done) return onProgress(p.progress, p.stage);
      off?.();
      resolve(p.error ? p.error : null);
    }).then((f) => (off = f));
  });
}
/** Задание сборки по рецепту / шейдеров (catalog_build): ждём его конец */
async function waitBuild(jobId: string, onProgress: (p: number | null, label: string) => void): Promise<{ error: string | null; lost: string[] }> {
  const { contentApi } = await import('../bridge/content');
  const capi = await contentApi();
  return new Promise((resolve) => {
    let off: (() => void) | null = null;
    void capi
      .onBuild((b) => {
        if (b.jobId !== jobId) return;
        if (!b.finished) return onProgress(b.total ? b.done / b.total : null, b.current ? `«${b.current}» · ${b.done} из ${b.total}` : `${b.done} из ${b.total}`);
        off?.();
        resolve({ error: b.error, lost: b.results.filter((x) => !x.ok).map((x) => x.title) });
      })
      .then((f) => (off = f));
  });
}

class InviteLink {
  code = $state<string | null>(null);
  phase = $state<InvitePhase>({ s: 'loading' });
  /** Что на самом деле поставится — название и обложка из каталога по catalogId после гашения (аудит R2-4):
   *  данные приглашения (pack.name, cover) задаёт автор ссылки, им для установки не верим */
  cat = $state.raw<{ id: string; name: string; cover: string | null } | null>(null);
  /** свёрнута в полоску сверху (игрок ещё входит или смотрит сборку) */
  folded = $state(false);
  /** «Напомнить, когда откроет»: кого ждём (переживает перезапуск) */
  reminders = $state<Reminder[]>(parseReminders(store.get(REMIND_KEY)));
  /** «Установить и зайти» нажато до входа — продолжить сразу после него */
  #goAfterLogin = false;
  #busy = false;
  #timer: ReturnType<typeof setInterval> | null = null;
  #remindTimer: ReturnType<typeof setInterval> | null = null;

  constructor() {
    const c = store.get(KEY);
    if (c && INVITE_CODE.test(c)) this.open(c);
    // мок в браузере: ?invite=<код> открывает карточку приглашённого
    const q = typeof location !== 'undefined' ? new URLSearchParams(location.search).get('invite') : null;
    if (q && INVITE_CODE.test(q)) this.open(q);
  }

  /** Новое приглашение: ссылка из vorda://invite/<код> (или от установщика через deep_link_pending) */
  open(code: string) {
    if (!INVITE_CODE.test(code)) return;
    if (this.code === code && this.phase.s !== 'error') return;
    this.code = code;
    this.folded = false;
    store.set(KEY, code);
    void this.load();
  }

  async load() {
    const code = this.code;
    if (!code) return;
    this.phase = { s: 'loading' };
    try {
      const v = await call('invite_link_get', { code });
      if (code !== this.code) return;
      if (v.state !== 'live') return this.fail(`invite_${v.state}`, v.from.nickname, v);
      this.phase = { s: 'view', v };
    } catch (e) {
      this.fail(errCode(e), 'друг');
    }
  }

  fail(code: string | null, nick: string, v?: InviteLinkView) {
    const e = inviteError(code, nick);
    this.phase = { s: 'error', code, nick, ...e, v };
    // мёртвая ссылка больше не нужна — после перезапуска карточка не вернётся
    if (e.action !== 'retry') this.forget();
  }

  /** После входа (links.flush): продолжить «Установить и зайти»; нет приглашения — подхват по странице ссылки */
  async afterLogin() {
    this.startReminders();
    if (this.#goAfterLogin && this.phase.s === 'view') {
      this.#goAfterLogin = false;
      this.folded = false;
      return void this.go();
    }
    if (this.code || store.get(HANDOFF_KEY)) return;
    store.set(HANDOFF_KEY, String(Date.now()));
    const code = await call('invite_link_handoff').catch(() => null);
    if (code && !this.code) this.open(code);
  }

  /** «Установить и зайти»: гашение → сборка → OptiFine/шейдеры → мир. До входа — сначала вход, дальше само. */
  async go() {
    const p = this.phase;
    if (p.s !== 'view' || !this.code || this.#busy) return;
    if (!app.account) {
      this.#goAfterLogin = true;
      this.folded = true;
      return;
    }
    this.#busy = true;
    this.phase = { s: 'redeeming', v: p.v };
    let r: InviteLinkRedeemed;
    try {
      r = await call('invite_link_redeem', { code: this.code });
      const id = r.pack.identity.catalogId;
      const pd = id && !/^(local|cf|mr)-/.test(id) ? await call('catalog_pack', { id }).catch(() => null) : null;
      this.cat = id ? { id, name: pd?.name ?? r.pack.identity.name ?? id, cover: pd?.cover ?? null } : null;
      this.forget();
    } catch (e) {
      this.#busy = false;
      return this.fail(errCode(e), p.v.from.nickname, p.v);
    }
    try {
      await this.#prepare(p.v, r);
    } finally {
      this.#busy = false;
    }
  }
  /** Старое имя кнопки «Принять» — то же самое */
  accept() {
    return this.go();
  }

  /** Сборка из приглашения уже стоит? (паспорт из каталога) */
  has(r: InviteLinkRedeemed): string | null {
    const id = r.pack.identity.catalogId;
    return (id && app.library.find((i) => i.packId === id || i.slug === id)?.slug) || null;
  }
  packId(r: InviteLinkRedeemed): string | null {
    return r.pack.identity.catalogId ?? null;
  }

  #step(v: InviteLinkView, r: InviteLinkRedeemed, step: InviteStep, progress: number | null, detail: string) {
    if (this.phase.s === 'installing' || this.phase.s === 'redeeming' || this.phase.s === 'open' || this.phase.s === 'waiting') this.phase = { s: 'installing', v, r, step, progress, detail };
  }

  async #prepare(v: InviteLinkView, r: InviteLinkRedeemed) {
    const nick = r.inviter.nickname;
    let slug = this.has(r);
    // 1. Сборка
    if (!slug) {
      this.#step(v, r, 'pack', 0, 'Ставим сборку');
      const id = this.packId(r);
      const catalog = id && !/^(local|cf|mr)-/.test(id) ? id : null;
      try {
        if (catalog) {
          const done = waitInstall(catalog, (pr, stage) => this.#step(v, r, 'pack', pr, stage || 'Ставим сборку'));
          await app.install(catalog, this.cat?.name ?? catalog);
          // установка не началась (ядро отказало — тост уже показан): не ждать вечно
          if (!app.installs[catalog]) throw new Error('Установка не началась — попробуй ещё раз.');
          const err = await done;
          if (err) throw new Error(err === 'cancelled' ? 'Установку отменили.' : err);
          await app.refreshLibrary();
          slug = this.has(r);
        } else {
          const res = await call('invite_pack_install', { packId: id ?? '', recipe: (r.pack.recipe as Record<string, unknown> | null) ?? null, name: r.pack.identity.name ?? 'Сборка друга', identity: r.pack.identity, slug: null });
          if (res.jobId && res.slug) {
            const b = await waitBuild(res.jobId, (pr, label) => this.#step(v, r, 'pack', pr, `Моды друга: ${label}`));
            if (b.error) throw new Error(b.error);
            if (b.lost.length) toasts.show({ title: `Не нашли ${b.lost.length} мод(ов) ${nick}`, text: `${b.lost.slice(0, 4).join(', ')}${b.lost.length > 4 ? ' и др.' : ''}. Если игра не пустит в мир — попроси ${nick} обновить лаунчер и позвать ещё раз.`, icon: 'alert' });
          } else if (res.jobId) {
            const err = await waitInstall(res.jobId, (pr, stage) => this.#step(v, r, 'pack', pr, stage || 'Ставим сборку'));
            if (err) throw new Error(err);
          }
          await app.refreshLibrary();
          slug = res.slug ?? this.has(r);
        }
      } catch (e) {
        this.phase = { s: 'error', code: null, nick, text: 'Сборка не поставилась', action: 'retry', v };
        toasts.error('Не получилось поставить сборку', (e as Error).message);
        this.code = v.code;
        store.set(KEY, v.code);
        return;
      }
    }
    // 2. Поверх сборки — как у друга: OptiFine, шейдеры и ресурспаки, выбор шейдера
    if (slug && r.pack.extras) await this.#extras(v, r, slug);
    // 3. Мир
    if (!r.world) return void (this.phase = { s: 'open', v, r, slug });
    await this.#toWorld(v, r, slug);
  }

  async #extras(v: InviteLinkView, r: InviteLinkRedeemed, slug: string) {
    const e = r.pack.extras;
    if (!e) return;
    const notes: string[] = [];
    if (e.optifine) {
      this.#step(v, r, 'extras', null, 'Ставим OptiFine');
      const info = await call('optifine_info', { slug }).catch(() => null);
      if (info && !info.enabled) {
        const got = await call('optifine_set', { slug, on: true }).catch((x: Error) => ({ enabled: false, reason: x.message }) as { enabled: boolean; reason: string });
        if (!got.enabled) notes.push(`OptiFine: ${got.reason || 'не встал в эту сборку'}`);
      }
    }
    const refs = extrasRefs(e);
    if (refs.length) {
      this.#step(v, r, 'extras', 0, 'Шейдеры и ресурспаки друга');
      try {
        const { contentApi } = await import('../bridge/content');
        const jobId = await (await contentApi()).build(slug, refs);
        const b = await waitBuild(jobId, (pr, label) => this.#step(v, r, 'extras', pr, `Шейдеры и ресурспаки: ${label}`));
        if (b.lost.length) notes.push(`Не нашли: ${b.lost.slice(0, 3).join(', ')}`);
      } catch (x) {
        notes.push((x as Error).message);
      }
    }
    if (e.shader || e.resourcePacks.length) await call('pack_extras_apply', { slug, shader: e.shader, resourcePacks: e.resourcePacks }).catch(() => null);
    if (notes.length) toasts.show({ title: 'Почти как у друга', text: notes.join(' · '), icon: 'info' });
  }

  async #toWorld(v: InviteLinkView, r: InviteLinkRedeemed, slug: string | null) {
    const host = await hostState(r.inviter.id);
    if (host !== 'open') {
      this.phase = { s: 'waiting', v, r, slug, host, checks: 1 };
      return this.#poll();
    }
    this.#step(v, r, 'join', null, `Заходим в мир ${r.inviter.nickname}`);
    const res = await joinHost({ id: r.inviter.id, nick: r.inviter.nickname }, slug, r.pack.identity, r.pack.recipe);
    if (res === 'ok') {
      this.close();
      return;
    }
    // друг успел закрыть мир или вход не удался — назад к ожиданию (текст ошибки уже показан тостом)
    this.phase = { s: 'waiting', v, r, slug, host: await hostState(r.inviter.id), checks: 1 };
    this.#poll();
  }

  /** Пока карточка открыта — проверка раз в 30 с; открылся мир — сразу вход */
  #poll() {
    this.#stop();
    this.#timer = setInterval(() => void this.recheck(), 30_000);
  }
  #stop() {
    if (this.#timer) clearInterval(this.#timer);
    this.#timer = null;
  }
  /** Проверить сейчас, не дожидаясь 30 с */
  async recheck() {
    const p = this.phase;
    if (p.s !== 'waiting') return this.#stop();
    const host = await hostState(p.r.inviter.id);
    if (this.phase.s !== 'waiting') return;
    if (host === 'open') {
      this.#stop();
      sfx('ready');
      return this.#toWorld(p.v, p.r, p.slug);
    }
    this.phase = { ...p, host, checks: p.checks + 1 };
  }

  /** «Войти в мир …» / «Играть» (без мира) */
  join() {
    const p = this.phase;
    if (p.s !== 'open' && p.s !== 'waiting') return;
    if (p.r.world) return void this.#toWorld(p.v, p.r, p.slug);
    const slug = p.slug ?? this.has(p.r);
    this.close();
    if (slug) void app.launch(slug);
  }
  /** «Играть пока одному» */
  solo() {
    const p = this.phase;
    if (p.s !== 'waiting' && p.s !== 'open') return;
    const slug = p.slug ?? this.has(p.r);
    this.close();
    if (slug) void app.launch(slug);
  }

  /** «Напомнить, когда откроет»: карточка уходит, лаунчер следит сам (и после перезапуска), сайт знает, что ждём */
  remind() {
    const p = this.phase;
    if (p.s !== 'waiting') return;
    const host = { id: p.r.inviter.id, nick: p.r.inviter.nickname };
    this.#saveReminders(addReminder(this.reminders, { code: p.v.code, hostId: host.id, nick: host.nick, slug: p.slug, worldName: p.r.worldName ?? null, identity: p.r.pack.identity, recipe: p.r.pack.recipe }));
    void call('invite_link_wait', { code: p.v.code, on: true }).catch(() => {});
    toasts.ok('Напомним', `Как только ${host.nick} откроет мир — покажем «Зайти». Можно играть одному или закрыть лаунчер в трей.`);
    this.close();
    this.startReminders();
  }
  #saveReminders(l: Reminder[]) {
    this.reminders = l;
    store.set(REMIND_KEY, l.length ? JSON.stringify(l) : null);
  }
  /** Раз в минуту, пока есть кого ждать и игрок вошёл */
  startReminders() {
    if (this.#remindTimer || !liveReminders(this.reminders).length) return;
    this.#remindTimer = setInterval(() => void this.checkReminders(), 60_000);
    void this.checkReminders();
  }
  async checkReminders() {
    const live = liveReminders(this.reminders);
    if (live.length !== this.reminders.length) this.#saveReminders(live);
    if (!live.length) {
      if (this.#remindTimer) clearInterval(this.#remindTimer);
      this.#remindTimer = null;
      return;
    }
    if (!app.account) return;
    for (const r of live) {
      if ((await hostState(r.hostId)) !== 'open') continue;
      this.#saveReminders(dropReminder(this.reminders, r.hostId));
      void call('invite_link_wait', { code: r.code, on: false }).catch(() => {});
      sfx('ready');
      toasts.show({
        title: openedTitle(r),
        text: 'Сборка уже стоит — заходи одной кнопкой.',
        icon: 'worlds',
        kind: 'ok',
        ms: 60_000,
        action: { label: 'Зайти', run: () => void joinHost({ id: r.hostId, nick: r.nick }, r.slug, r.identity, r.recipe) },
      });
    }
  }
  /** Больше не ждать этого друга */
  unremind(hostId: string) {
    const r = this.reminders.find((x) => x.hostId === hostId);
    this.#saveReminders(dropReminder(this.reminders, hostId));
    if (r) void call('invite_link_wait', { code: r.code, on: false }).catch(() => {});
  }

  /** «Попросить новую ссылку» / «Позвать …» — в «Друзья», где чат с ним */
  askFriend() {
    this.close();
    router.go({ name: 'friends' });
  }
  toCatalog() {
    this.close();
    router.go({ name: 'packs' });
  }

  /** Код больше не нужен после перезапуска: принят или ссылка мёртвая */
  forget() {
    store.set(KEY, null);
  }
  close() {
    this.#stop();
    this.forget();
    this.#goAfterLogin = false;
    this.code = null;
    this.cat = null;
    this.phase = { s: 'loading' };
  }
}

export const inviteLink = new InviteLink();
