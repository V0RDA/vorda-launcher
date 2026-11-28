// Общее состояние: аккаунты, библиотека, загрузки, игра, уведомления, приглашения.
import { call, on, type CrashReport, type Verdict, type AppNotification, type GameAccount, type GameState, type InstallProgress, type Instance, type Invite, type SystemInfo, type VordaAccount } from '../bridge';
import { withLocalCovers } from '../logic/localCovers';
import { boostNews, shouldOfferBoost } from '../logic/boost';
import type { BoostStatus } from '../bridge/types';
import { sleep } from './sleep.svelte';
import { toasts } from './toasts.svelte';
import { prefs } from './prefs.svelte';
import { sfx } from '../sound/audio';
import { router, parseRoute } from './router.svelte';
import { isOwnLaunch } from '../logic/launches';
import { gameOutcome } from '../logic/gameOutcome';

const BOOST_ASKED = 'vorda.boost.asked';
function boostAsked(slug: string): boolean {
  try {
    return (JSON.parse(localStorage.getItem(BOOST_ASKED) || '[]') as string[]).includes(slug);
  } catch {
    return false;
  }
}
function boostAsk(slug: string) {
  try {
    const l = JSON.parse(localStorage.getItem(BOOST_ASKED) || '[]') as string[];
    localStorage.setItem(BOOST_ASKED, JSON.stringify([...new Set([...l, slug])].slice(-200)));
  } catch {
    /* нет хранилища — спросим ещё раз в следующий раз */
  }
}

// L10: какие сборки вылетали в последнем своём запуске — «Может не запуститься» только по реальным данным
const CRASHED = 'vorda.crashed';
function loadCrashed(): Record<string, number> {
  try {
    const v = JSON.parse(localStorage.getItem(CRASHED) || '{}');
    return v && typeof v === 'object' ? v : {};
  } catch {
    return {};
  }
}
function saveCrashed(v: Record<string, number>) {
  try {
    localStorage.setItem(CRASHED, JSON.stringify(v));
  } catch {
    /* нет хранилища — помним до закрытия окна */
  }
}

class AppState {
  booted = $state(false);
  system = $state.raw<SystemInfo | null>(null);
  account = $state.raw<VordaAccount | null>(null);
  lastNick = $state<string | null>(null);
  gameAccounts = $state.raw<GameAccount[]>([]);
  library = $state.raw<Instance[]>([]);
  installs = $state<Record<string, InstallProgress>>({});
  game = $state.raw<GameState>({ state: 'idle' });
  notifications = $state.raw<AppNotification[]>([]);
  invites = $state.raw<Invite[]>([]);
  /** Последний краш — показывается одной карточкой */
  crash = $state.raw<CrashReport | null>(null);
  /** Вердикты совместимости по сборкам (slug → вердикт), обновляются при открытии и после правок */
  verdicts = $state<Record<string, Verdict>>({});
  /** L10: сборка вылетала в последнем своём запуске (slug → время). Только тогда warning показывается как «Может не запуститься» */
  crashed = $state<Record<string, number>>(loadCrashed());
  /** Сборка не запустилась из-за модов (reason 'mods') — отдельный экран, а не общий краш */
  blocked = $state.raw<{ slug: string; summary: string } | null>(null);
  /** Волна 3: свои запуски из этого окна — slug, пока ядро не прислало launchId, затем сам launchId. Ошибки — только им */
  #mine = new Set<string>();
  /** Выбранная на главной сборка (slug) */
  selected = $state<string | null>(null);

  activeGame = $derived(this.gameAccounts.find((g) => g.active) ?? null);
  unread = $derived(this.notifications.filter((n) => !n.read).length);
  activeInstalls = $derived(Object.values(this.installs).filter((p) => !p.done));
  sortedLibrary = $derived(this.library.slice().sort((a, b) => (b.lastPlayed ?? 0) - (a.lastPlayed ?? 0)));
  current = $derived(this.library.find((i) => i.slug === this.selected) ?? this.sortedLibrary[0] ?? null);

  async boot() {
    const [sys, acc, last] = await Promise.all([call('system_info').catch(() => null), call('auth_session').catch(() => null), call('auth_last_nick').catch(() => null)]);
    this.system = sys;
    this.account = acc;
    this.lastNick = last;
    on('install-progress', (p) => this.#onInstall(p));
    on('game-state', (g) => this.#onGame(g));
    on('invite', (i) => this.#onInvite(i));
    on('notification', (n) => {
      this.notifications = [n, ...this.notifications];
      if (!prefs.v.dnd) toasts.show({ title: n.title, text: n.text, icon: 'bell', action: n.action ? { label: n.action.label, run: () => router.go(parseRoute(n.action!.route)) } : undefined });
    });
    on('library-changed', (l) => (this.library = withLocalCovers(l)));
    on('account-changed', (a) => (this.account = a));
    // Автообновление (27.11): скачано и проверено — предложить перезапуск; не нажали — встанет при закрытии лаунчера
    on('update', (u) => {
      if (u.ready) toasts.show({ title: `Готово обновление ${u.latest ?? ''}`.trim(), text: 'Перезапусти лаунчер — или оно установится само, когда закроешь VORDA.', icon: 'download', action: { label: 'Перезапустить', run: () => void call('app_update_restart') } });
    });
    on('game-accounts', (g) => (this.gameAccounts = g));
    if (acc) await this.afterLogin();
    this.booted = true;
  }

  async afterLogin() {
    const [lib, ga, notes, g] = await Promise.all([call('library_list'), call('game_accounts'), call('notifications_list'), call('game_state')]);
    this.library = withLocalCovers(lib);
    this.gameAccounts = ga;
    this.notifications = notes;
    this.game = g;
    this.selected ??= this.sortedLibrary[0]?.slug ?? null;
  }

  async refreshLibrary() {
    // свои обложки из «Собрать свою» (logic/localCovers) важнее сгенерированных
    this.library = withLocalCovers(await call('library_list'));
  }

  async signOut() {
    await call('auth_sign_out');
    this.account = null;
    this.library = [];
    // Привязки Microsoft/Ely.by живут внутри аккаунта VORDA: ядро стирает их при выходе.
    this.gameAccounts = [];
  }

  async install(id: string, name: string) {
    this.installs[id] = { id, name, progress: 0, speedKbs: null, stage: 'Готовим установку', paused: false, done: false, error: null, note: null };
    try {
      await call('install_pack', { id });
      await this.refreshLibrary();
      toasts.show({ title: `Ставим «${name}»`, text: 'Прогресс — на карточке и в центре управления (Tab).', icon: 'download' });
    } catch (e) {
      delete this.installs[id];
      toasts.error('Не удалось начать установку', (e as Error).message);
    }
  }

  async verify(slug: string): Promise<Verdict | null> {
    try {
      const v = await call('instance_verify', { slug });
      this.verdicts[slug] = v;
      return v;
    } catch {
      return null;
    }
  }

  /** Есть ли игровой аккаунт; если нет — подсказка, как добавить */
  needAccount(): boolean {
    if (this.activeGame) return false;
    toasts.error('Нужен игровой аккаунт', 'Добавь лицензию Microsoft или офлайн-ник — это минута.', { label: 'Добавить', run: () => router.go({ name: 'settings', group: 'account' }) });
    return true;
  }

  /** Запуск, начатый не через app.launch (пати): ждём его launchId в событиях */
  markOwn(slug: string) {
    this.#mine.add(slug);
  }
  /** Вход к другу: сборку называет ядро — своим считаем первый запуск, который придёт */
  #joining = false;

  /** «Присоединиться» к миру друга через VORDA Link (ядро берёт гостевой тикет, BRIDGE 1.6) */
  async joinFriend(f: { id: string; nick: string; linkGuests?: 'any' | 'licensed' | null }) {
    if (this.needAccount()) return;
    // В мир хоста без VORDA Nexus пускают только с лицензией: без лицензии (ник VORDA или Ely.by) — понятный отказ заранее
    if (f.linkGuests === 'licensed' && this.activeGame?.kind !== 'microsoft') {
      toasts.error(`В мир ${f.nick} пока можно зайти только с лицензией Minecraft`, 'Попроси друга добавить VORDA Nexus в сборку — это одна кнопка.');
      return;
    }
    sfx('launch');
    this.#joining = true;
    try {
      const r = await call('friend_join', { friendId: f.id });
      if (r?.slug) this.#mine.add(r.slug);
      toasts.ok(`Подключаемся к ${f.nick}`, 'Запускаем ту же сборку и заходим в мир через VORDA Link.');
    } catch (e) {
      this.#joining = false;
      // Текст ядра/сайта уже готовый («Друг уже закрыл мир», «Зайти можно только в мир друга…», лимит) — показываем как есть
      toasts.error((e as Error).message || `Не получилось зайти к ${f.nick}`);
    }
  }
  /** Приглашение принято, а сборки нет: ставим и заходим к другу сразу после установки */
  #joinAfterInstall = new Map<string, { id: string; nick: string }>();
  /**
   * 29.11: «Друг поделился сборкой» → поставить и сразу играть. jobId — задание ядра (install_pack или catalog_build),
   * slug — папка (у своей сборки известна сразу). Запуск — когда задание закончилось без ошибки и сборка не «не запустится».
   */
  #launchAfter = new Map<string, string | null>();
  #buildOff: (() => void) | null = null;
  launchAfterInstall(jobId: string, slug: string | null, via: 'install' | 'build') {
    this.#launchAfter.set(jobId, slug);
    if (via === 'build' && !this.#buildOff) {
      this.#buildOff = () => {};
      void import('../bridge/content').then(async ({ contentApi }) => {
        const api = await contentApi();
        this.#buildOff = await api.onBuild((p) => {
          if (!p.finished || !this.#launchAfter.has(p.jobId)) return;
          const s = this.#launchAfter.get(p.jobId) ?? p.slug;
          this.#launchAfter.delete(p.jobId);
          void this.refreshLibrary().then(() => {
            const fatal = (p.verify as { verdict?: string } | undefined)?.verdict === 'fatal';
            if (p.error || fatal || !s) {
              toasts.error('Сборка друга встала не целиком', p.error ?? 'Лаунчер нашёл проблему с модами — открой сборку, там подсказка.', s ? { label: 'Открыть', run: () => router.go({ name: 'instance', slug: s, tab: 'content' }) } : undefined);
              return;
            }
            const ok = p.results.filter((r) => r.ok).length;
            toasts.ok('Сборка друга готова', `Поставили ${ok} из ${p.results.length}. Запускаем игру…`);
            this.selected = s;
            void this.launch(s);
          });
        });
      });
    }
  }

  installThenJoin(packId: string, packName: string, host: { id: string; nick: string }) {
    this.#joinAfterInstall.set(packId, host);
    void this.install(packId, packName);
  }

  /** world — папка существующего мира; null — без входа в мир; newWorld — игра откроет главное меню («Создать мир») */
  /** FPS-бустер: предложение перед первым запуском тяжёлой сборки на слабом ПК (раз на сборку) */
  boostOffer = $state<{ slug: string; name: string; world: string | null; newWorld: boolean } | null>(null);
  #boostPrev = new Map<string, BoostStatus | null>();
  #ranSlug: string | null = null;
  #noticed = '';

  /** «Ставить VORDA Nexus в сборку?» — перед первым запуском сборки, куда подходит мод (BRIDGE 1.14, 22.11) */
  nexusAsk = $state<{ slug: string; name: string; world: string | null; newWorld: boolean } | null>(null);

  async launch(slug: string, world: string | null = null, force = false, newWorld = false) {
    if (this.needAccount()) return;
    if (!force) {
      const nx = await call('nexus_choice', { slug }).catch(() => null);
      if (nx?.ask) {
        this.nexusAsk = { slug, name: this.library.find((i) => i.slug === slug)?.name ?? slug, world, newWorld };
        return;
      }
    }
    await this.#boostThenStart(slug, world, force, newWorld);
  }

  /** Ответ про VORDA Nexus: true — ставить, false — не ставить (запоминается для сборки), null — закрыл окно, не играем */
  async nexusAnswer(use: boolean | null) {
    const o = this.nexusAsk;
    if (!o) return;
    this.nexusAsk = null;
    if (use === null) return;
    await call('nexus_choice', { slug: o.slug, mode: use ? 'on' : 'off' }).catch((e) => toasts.error('Выбор не сохранился', (e as Error).message));
    await this.#boostThenStart(o.slug, o.world, false, o.newWorld);
  }

  async #boostThenStart(slug: string, world: string | null, force: boolean, newWorld: boolean) {
    // состояние бустера до игры — после игры сравним: появился ли замер, не откатился ли он сам
    const st = await call('boost_status', { slug }).catch(() => null);
    this.#boostPrev.set(slug, st);
    const inst = this.library.find((i) => i.slug === slug);
    if (!force && inst && shouldOfferBoost(this.system, inst, st, boostAsked(slug))) {
      this.boostOffer = { slug, name: inst.name, world, newWorld };
      return;
    }
    await this.#start(slug, world, force, newWorld);
  }

  /** Ответ на предложение бустера: включить у этой сборки или играть как есть — больше не спрашиваем */
  async boostAnswer(on: boolean) {
    const o = this.boostOffer;
    if (!o) return;
    this.boostOffer = null;
    boostAsk(o.slug);
    if (on) {
      const st = await call('boost_set', { slug: o.slug, on: true }).catch((e) => (toasts.error('Бустер не включился', (e as Error).message), null));
      if (st) toasts.ok('FPS-бустер включён', 'Сборка останется как у автора: моды бустера лежат отдельно.');
    }
    await this.#start(o.slug, o.world, false, o.newWorld);
  }

  async #start(slug: string, world: string | null, force: boolean, newWorld: boolean) {
    sfx('launch');
    this.#mine.add(slug);
    try {
      await call('launch', { slug, world, force, newWorld });
    } catch (e) {
      this.#mine.delete(slug);
      toasts.error('Игра не запустилась', (e as Error).message, { label: 'Спросить VORDA AI', run: () => window.dispatchEvent(new CustomEvent('vorda:ai', { detail: 'Игра не запускается' })) });
    }
  }

  #onInstall(p: InstallProgress) {
    if (p.error === 'cancelled') {
      delete this.installs[p.id];
      return;
    }
    this.installs[p.id] = p;
    if (p.done && p.error) {
      // Ядро уже повторяло и пробовало зеркало. Уже скачанное сохранено — «Продолжить» докачает остаток
      delete this.installs[p.id];
      const name = p.name || this.library.find((i) => i.slug === p.id || i.packId === p.id)?.name || 'сборки';
      toasts.error(`Загрузка «${name}» прервалась`, 'Уже скачанное сохранено. Продолжим с того же места.', { label: 'Продолжить загрузку', run: () => void this.install(p.id, name) });
      void this.refreshLibrary();
      return;
    }
    if (p.done && p.verdict) {
      const slug = this.library.find((i) => i.slug === p.id || i.packId === p.id)?.slug ?? p.id;
      this.verdicts[slug] = p.verdict;
      if (p.verdict.level === 'fatal')
        toasts.error(`Установлено, но не запустится`, p.verdict.issues[0]?.title ?? 'Ядро нашло проблемы с модами', { label: 'Разобраться', run: () => router.go({ name: 'instance', slug, tab: 'content' }) });
    }
    if (p.done && !p.error && p.jobId && this.#launchAfter.has(p.jobId)) {
      const known = this.#launchAfter.get(p.jobId);
      this.#launchAfter.delete(p.jobId);
      void this.refreshLibrary().then(() => {
        const s = known ?? p.slug ?? this.library.find((i) => i.packId === p.id)?.slug ?? null;
        if (!s || p.verdict?.level === 'fatal') return;
        this.selected = s;
        void this.launch(s);
      });
    }
    if (p.done && !p.error) {
      const host = this.#joinAfterInstall.get(p.id);
      if (host) {
        this.#joinAfterInstall.delete(p.id);
        void this.joinFriend(host);
      }
    }
    if (p.done) {
      sfx('ready');
      setTimeout(() => delete this.installs[p.id], 1500);
      void this.refreshLibrary();
    }
  }

  #onGame(g: GameState) {
    // Первое событие своего запуска несёт launchId (BRIDGE 1.5) — дальше узнаём свой запуск только по нему
    if (g.state !== 'idle' && this.#joining) {
      this.#joining = false;
      this.#mine.add(g.slug);
    }
    if (g.state !== 'idle' && g.launchId && this.#mine.has(g.slug) && !this.#mine.has(g.launchId)) {
      this.#mine.add(g.launchId);
      if (g.state !== 'crashed') this.#mine.delete(g.slug);
    }
    this.game = g;
    sleep.setGame(g.state === 'running');
    if (g.state === 'crashed') {
      // Волна 3: вылет чужого запуска (другая копия лаунчера, игра, запущенная до открытия окна) — не наша ошибка
      const own = isOwnLaunch(this.#mine, g.slug, g.launchId);
      this.#mine.delete(g.slug);
      if (g.launchId) this.#mine.delete(g.launchId);
      if (!own) {
        this.game = { state: 'idle' };
        void this.refreshLibrary();
        return;
      }
    }
    if (g.state === 'running' && prefs.v.closeOnLaunch) void call('window_action', { action: 'minimize' }).catch(() => {});
    if (g.state === 'running') this.#ranSlug = g.slug;
    if (g.state === 'running' && g.notice && this.#noticed !== `${g.slug}:${g.startedAt}`) {
      this.#noticed = `${g.slug}:${g.startedAt}`;
      toasts.show({ title: 'FPS-бустер', text: g.notice, icon: 'bolt' });
    }
    // L19: «Может не запуститься» — только после настоящего вылета игры (у него нет reason). Обрыв скачивания,
    // отказ до запуска (Java, OpenGL, аккаунт) сборку не порочат.
    const outcome = gameOutcome(g);
    if (g.state === 'crashed' && outcome === 'crash') this.#markCrashed(g.slug, true);
    else if (g.state === 'idle' && this.#ranSlug) this.#markCrashed(this.#ranSlug, false);
    if ((g.state === 'idle' || g.state === 'crashed') && this.#ranSlug) void this.#boostAfter(this.#ranSlug);
    if (g.state === 'crashed' && g.reason === 'mods') {
      sfx('error');
      this.blocked = { slug: g.slug, summary: g.summary };
      // ядро присылает проблемы прямо в событии; если нет — проверяем отдельно
      if (g.verdict) this.verdicts[g.slug] = g.verdict;
      else void this.verify(g.slug);
      return;
    }
    if (g.state === 'crashed' && g.reason === 'java') {
      sfx('error');
      toasts.error('Не та версия Java', g.summary, { label: 'Настройки сборки', run: () => router.go({ name: 'instance', slug: g.slug, tab: 'settings' }) });
      return;
    }
    if (g.state === 'crashed' && outcome === 'download') {
      sfx('error');
      // L19: ядро уже повторяло и пробовало зеркала; скачанное сохранено — «Продолжить» докачает остальное
      toasts.error('Скачивание прервалось', g.summary, { label: 'Продолжить', run: () => void this.launch(g.slug) });
      return;
    }
    if (g.state === 'crashed' && outcome === 'failed') {
      // L19: игра не стартовала (до запуска) — это не вылет, и старый разбор краша этой сборки сюда не подходит
      sfx('error');
      toasts.error('Игра не запустилась', g.summary, { label: 'Спросить VORDA AI', run: () => window.dispatchEvent(new CustomEvent('vorda:ai', { detail: 'Игра не запускается' })) });
      return;
    }
    if (g.state === 'crashed') {
      sfx('error');
      // Одна карточка «причина + действие» вместо стены текста; если разбора нет — короткий тост
      void call('crash_last', { slug: g.slug })
        .then((c) => (c ? (this.crash = c) : toasts.error('Игра вылетела', g.summary, { label: 'Разобрать с VORDA AI', run: () => window.dispatchEvent(new CustomEvent('vorda:ai', { detail: '#crash' })) })))
        .catch(() => toasts.error('Игра вылетела', g.summary));
    }
    if (g.state === 'idle') void this.refreshLibrary();
  }

  /** L10: запомнить исход последнего своего запуска сборки */
  #markCrashed(slug: string, crashed: boolean) {
    if (!!this.crashed[slug] === crashed) return;
    if (crashed) this.crashed[slug] = Date.now();
    else delete this.crashed[slug];
    saveCrashed({ ...this.crashed });
  }

  /** После игры: бустер замерил FPS («было → стало») или выключился сам (стало медленнее, вылет) */
  async #boostAfter(slug: string) {
    this.#ranSlug = null;
    const next = await call('boost_status', { slug }).catch(() => null);
    if (!next) return;
    const news = boostNews(this.#boostPrev.get(slug) ?? null, next);
    this.#boostPrev.set(slug, next);
    if (!news) return;
    const open = { label: 'Настройки сборки', run: () => router.go({ name: 'instance', slug, tab: 'settings' }) };
    if (news.kind === 'gain') toasts.ok(news.title, news.text, open);
    else toasts.show({ title: news.title, text: news.text, icon: 'info', action: open });
  }

  #onInvite(i: Invite) {
    if (prefs.v.dnd) {
      this.notifications = [{ id: i.id, kind: 'friend', title: `${i.from.nick} зовёт в ${i.packName}`, text: 'Пришло в режиме «Не беспокоить».', at: Date.now(), read: false, action: { label: 'Друзья', route: 'friends' } }, ...this.notifications];
      return;
    }
    this.invites = [...this.invites, i];
    sfx('notify', true);
  }
  dropInvite(id: string) {
    this.invites = this.invites.filter((x) => x.id !== id);
  }
}

export const app = new AppState();
