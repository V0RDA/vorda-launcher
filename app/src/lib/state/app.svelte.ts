// Общее состояние: аккаунты, библиотека, загрузки, игра, уведомления, приглашения.
import { call, on, type CrashReport, type Verdict, type AppNotification, type GameAccount, type GameState, type InstallProgress, type Instance, type Invite, type SystemInfo, type VordaAccount } from '../bridge';
import { withLocalCovers } from '../logic/localCovers';
import { boostNews, shouldOfferBoost } from '../logic/boost';
import type { BoostStatus } from '../bridge/types';
import { sleep } from './sleep.svelte';
import { toasts } from './toasts.svelte';
import { prefs } from './prefs.svelte';
import { sfx } from '../sound/audio';
import { CLOUD_ON } from '../cloud/flag';
import { router, parseRoute } from './router.svelte';
import { isOwnLaunch } from '../logic/launches';
import { gameOutcome } from '../logic/gameOutcome';
import { friendsHub } from '../friends/hub.svelte';
import { publishMySkin } from '../friends/mySkin';
import { pullGameLook } from '../workshop/gameLook';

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
  /** Скачанное обновление лаунчера (vorda:update) — кнопка «Обновление · Перезапустить» в шапке */
  update = $state.raw<import('$lib/bridge').AppUpdate | null>(null);
  updating = $state(false);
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
    // 08.12: надетое в игре (мод пишет vorda-wardrobe.json) — в Мастерскую: при выходе из игры и при старте лаунчера
    on('game-state', (g) => { if (g.state === 'idle' || g.state === 'crashed') void pullGameLook(); });
    void pullGameLook();
    // Облачные миры VORDA+ (lib/cloud): автосохранение после игры — только в сборке с VITE_VORDA_CLOUD=1
    if (CLOUD_ON) void import('../cloud/cloud.svelte').then((m) => m.cloud.start());
    on('invite', (i) => void this.#onInvite(i));
    // 04.12 (friends-v2): друг просит позвать его в мой мир — во «Входящие» и тостом
    on('invite-ask', (a) => friendsHub.onAsk(a));
    // 06.12: свой надетый скин — на сайт для карточек друзей (только если поменялся), не мешая запуску
    if (acc) setTimeout(() => void publishMySkin(acc.id), 8000);
    on('notification', (n) => {
      this.notifications = [n, ...this.notifications];
      if (!prefs.v.dnd) toasts.show({ title: n.title, text: n.text, icon: 'bell', action: n.action ? { label: n.action.label, run: () => router.go(parseRoute(n.action!.route)) } : undefined });
    });
    on('library-changed', (l) => (this.library = withLocalCovers(l)));
    on('account-changed', (a) => (this.account = a));
    // Автообновление (27.11): скачано и проверено — предложить перезапуск; не нажали — встанет при закрытии лаунчера
    on('update', (u) => {
      this.update = u;
      if (u.ready) toasts.show({ title: `Готово обновление ${u.latest ?? ''}`.trim(), text: 'Перезапусти лаунчер — или оно установится само, когда закроешь VORDA.', icon: 'download', action: { label: 'Перезапустить', run: () => void this.restartForUpdate() } });
    });
    // Итог прошлого автообновления (установщик пишет update-result.json): «обновлено» или понятная причина сбоя.
    void call('app_update_result').then((r) => {
      if (!r) return;
      if (r.ok && r.version === r.current) toasts.show({ kind: 'ok', title: `VORDA обновлена до ${r.version}`, text: 'Всё на месте: сборки, миры и вход.', icon: 'check' });
      else if (!r.ok) toasts.show({ kind: 'error', title: 'Обновление не установилось', text: (r.error || 'Причина неизвестна.') + ' Попробуем ещё раз при следующем перезапуске — или скачай установщик с playvorda.ru.', icon: 'alert', action: { label: 'Открыть сайт', run: () => void call('open_url', { url: 'https://playvorda.ru/download' }).catch(() => {}) } });
    }).catch(() => {});
    // Обновление могло скачаться раньше, чем открылось окно, — спросить состояние сразу.
    void call('app_check_update').then((u) => { if (u.ready) this.update = u; }).catch(() => {});
    on('game-accounts', (g) => (this.gameAccounts = g));
    if (acc) await this.afterLogin();
    this.booted = true;
  }

  /** «Перезапустить»: установщик ждёт выхода лаунчера, ставит новую версию и открывает её. */
  async restartForUpdate() {
    if (this.updating) return;
    this.updating = true;
    try { await call('app_update_restart'); }
    catch (e) { this.updating = false; toasts.error('Не получилось перезапустить', e instanceof Error ? e.message : String(e)); }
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
  /** Принять приглашение (29.11): есть подходящая сборка — заходим; нет — собираем по рецепту друга и заходим сразу после. */
  /**
   * 30.11 (владелец: «нет даже экрана загрузки сборки — не понятно, устанавливается или нет»): сборка друга по приглашению
   * или «Присоединиться» — окно с шагами (собираем → ставим моды → заходим к другу), процентом и текущим модом.
   */
  friendSetup = $state<{ nick: string; pack: string; phase: 'prepare' | 'install' | 'join' | 'error'; progress: number | null; detail: string; jobId: string | null; packId: string; min: boolean } | null>(null);
  #setup(patch: Partial<NonNullable<typeof this.friendSetup>>) {
    if (this.friendSetup) this.friendSetup = { ...this.friendSetup, ...patch };
  }

  /** Последний отказ «нет сборки друга» — с чем его чинить (рецепт хозяина, своя копия для синхронизации) */
  #noPack: { recipe?: unknown; slug?: string | null; identity?: unknown } | null = null;
  async acceptInvite(inv: Invite) {
    this.#noPack = null;
    const r = await this.joinFriend(inv.from, true, inv);
    if (r === 'no_pack') {
      const np = this.#noPack as { recipe?: unknown; slug?: string | null } | null;
      await this.installThenJoin({ ...inv, recipe: inv.recipe ?? ((np?.recipe as Invite['recipe']) ?? null), slug: np?.slug ?? null });
    }
    else if (r === 'error') void call('invite_fail', { id: inv.id }).catch(() => {});
  }

  async joinFriend(f: { id: string; nick: string; linkGuests?: 'any' | 'licensed' | null }, quietNoPack = false, via: Invite | null = null): Promise<'ok' | 'no_pack' | 'error'> {
    if (this.needAccount()) return 'error';
    // В мир хоста без мода VORDA Link пускают только с лицензией: без лицензии (ник VORDA или Ely.by) — понятный отказ заранее
    if (f.linkGuests === 'licensed' && this.activeGame?.kind !== 'microsoft') {
      toasts.error(`В мир ${f.nick} пока можно зайти только с лицензией Minecraft`, 'Для версии Minecraft его сборки пока нет мода VORDA Link — без лицензии туда не войти.');
      return 'error';
    }
    // 01.12 (пати: «Запустить всем снова»): у гостя уже идёт Minecraft — ядро не запустит вторую игру («Сначала закрой
    // Minecraft»). 03.12 (B4): идёт сама игра — сначала вход без перезапуска (та же сборка, игрок не в мире, мод VORDA
    // Link 1.0.4+: ядро пишет .vorda/join.request). Нельзя — friend_join отказывает с кодом game_running: как 1.x,
    // закрываем игру и открываем сборку друга с входом. Идёт подготовка запуска — её не перехватить: закрываем сразу.
    if (this.game.state === 'preparing' && !(await this.#closeGameFor(f.nick))) return 'error';
    sfx('launch');
    const running = this.game.state === 'running';
    this.#joining = !running;
    this.#setup({ phase: 'join', progress: null, detail: running ? `Заходим к ${f.nick}` : `Запускаем игру и заходим к ${f.nick}` });
    try {
      const args = { friendId: f.id, invite: via ? { address: via.address ?? null, identity: via.identity ?? null, recipe: via.recipe ?? null, trust: via.trust ?? null } : null };
      let r: { slug: string | null; live?: boolean };
      try {
        r = await call('friend_join', args);
      } catch (e) {
        if ((e as { code?: string })?.code !== 'game_running') throw e;
        if (!(await this.#closeGameFor(f.nick))) {
          this.#joining = false;
          this.#setup({ phase: 'error', detail: 'Minecraft не закрылся — закрой игру сам и попробуй ещё раз.' });
          return 'error';
        }
        this.#joining = true;
        this.#setup({ detail: `Запускаем игру и заходим к ${f.nick}` });
        r = await call('friend_join', args);
      }
      this.#joinedHosts.set(f.id, { until: Date.now() + JOINED_HOST_MS, slug: r?.slug ?? null });
      if (this.friendSetup) setTimeout(() => this.friendSetup?.phase === 'join' && (this.friendSetup = null), 1200);
      if (r?.live) {
        this.#joining = false;
        toasts.ok('Заходим к другу…', `Minecraft уже открыт — заходим к ${f.nick} без перезапуска.`);
        return 'ok';
      }
      if (r?.slug) this.#mine.add(r.slug);
      toasts.ok(`Подключаемся к ${f.nick}`, 'Запускаем ту же сборку и заходим в мир через VORDA Link.');
      return 'ok';
    } catch (e) {
      this.#joining = false;
      if ((e as { code?: string })?.code === 'no_pack') this.#noPack = ((e as { pack?: { recipe?: unknown; slug?: string | null; identity?: unknown } }).pack ?? null);
      if ((e as { code?: string })?.code === 'no_pack' && quietNoPack) return 'no_pack';
      // 30.11 (владелец: «сборка должна автоматически скачиваться та, в которую тебя пригласили»): нет сборки друга, но
      // есть из чего её собрать (рецепт из присутствия или сборка каталога VORDA) — собираем и заходим сразу после
      const pack = (e as { code?: string; pack?: { identity?: { catalogId?: string; name?: string } | null; recipe?: unknown; name?: string | null; slug?: string | null } })?.pack;
      const catalogId = pack?.identity?.catalogId && !/^(local|cf|mr)-/.test(pack.identity.catalogId) ? pack.identity.catalogId : '';
      if ((e as { code?: string })?.code === 'no_pack' && (pack?.recipe || catalogId)) {
        await this.installThenJoin({ id: `join-${f.id}`, from: f, packId: catalogId, packName: pack?.name ?? pack?.identity?.name ?? 'Сборка друга', recipe: pack?.recipe ?? null, identity: pack?.identity ?? null, address: via?.address ?? null, slug: pack?.slug ?? null } as unknown as Invite);
        return 'ok';
      }
      // Текст ядра/сайта уже готовый («Друг уже закрыл мир», «Зайти можно только в мир друга…», лимит) — показываем как есть
      if (this.friendSetup) this.#setup({ phase: 'error', detail: (e as Error).message || String(e) || `Не получилось зайти к ${f.nick}` });
      toasts.error((e as Error).message || `Не получилось зайти к ${f.nick}`);
      return 'error';
    }
  }
  /** Идёт игра или подготовка — закрыть (с тостом) и дождаться, пока ядро освободит слот игры (до 30 с) */
  async #closeGameFor(nick: string): Promise<boolean> {
    const busy = () => this.game.state === 'running' || this.game.state === 'preparing';
    if (!busy()) return true;
    toasts.show({ title: `Закрываем Minecraft, чтобы зайти к ${nick}`, text: 'Игра откроется заново со сборкой друга и сразу зайдёт в его мир.', icon: 'info' });
    await call('game_stop').catch(() => {});
    for (let k = 0; k < 120 && busy(); k++) await new Promise((r) => setTimeout(r, 250));
    if (!busy()) return true;
    toasts.error('Minecraft не закрылся', `Закрой игру сам и прими приглашение ${nick} ещё раз.`);
    return false;
  }

  /**
   * 01.12 (A5/B4): приглашение хозяина своего пати принимается само — как lobbyHost в 1.x. «Своё пати» — лобби
   * «Поиска пати», где я участник (его хозяин), или хозяин, к которому я недавно зашёл по приглашению (пати из лаунчера
   * у гостя не видно: оно живёт в ядре хозяина) — тогда только если у меня не идёт другая игра.
   */
  #joinedHosts = new Map<string, { until: number; slug: string | null }>();
  #lobbyHost: { id: string | null; at: number } = { id: null, at: 0 };
  async #lobbyHostId(): Promise<string | null> {
    if (Date.now() - this.#lobbyHost.at < 30_000) return this.#lobbyHost.id;
    let id: string | null = null;
    try {
      const mine = await call('party_lobby_mine');
      const room = mine ? await call('party_lobby_get', { id: mine }) : null;
      id = room && !room.mine ? room.ownerId || null : null;
    } catch {
      id = null;
    }
    this.#lobbyHost = { id, at: Date.now() };
    return id;
  }
  async #isPartyHost(i: Invite): Promise<boolean> {
    const joined = this.#joinedHosts.get(i.from.id);
    if (joined && joined.until > Date.now()) {
      const g = this.game;
      if (g.state !== 'running' && g.state !== 'preparing') return true;
      if (joined.slug && g.slug === joined.slug) return true;
    }
    return (await this.#lobbyHostId()) === i.from.id;
  }

  /** Приглашение принято, а сборки нет: ставим и заходим к другу сразу после установки */
  #joinAfterInstall = new Map<string, Invite>();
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

  async installThenJoin(inv: Invite) {
    this.friendSetup = { nick: inv.from.nick, pack: inv.packName || 'Сборка друга', phase: 'prepare', progress: null, detail: 'Смотрим, из чего собрана сборка друга', jobId: null, packId: inv.packId ?? '', min: false };
    try {
      const r = await call('invite_pack_install', { packId: inv.packId, recipe: inv.recipe ?? null, name: inv.packName, identity: inv.identity ?? null, slug: inv.slug ?? null });
      this.#setup({ phase: r.jobId ? 'install' : 'join', jobId: r.jobId, progress: r.jobId ? 0 : null, detail: r.jobId ? 'Скачиваем Minecraft, загрузчик и моды' : 'Сборка без модов — готовить нечего' });
      // сборка без модов создана сразу — собирать нечего, заходим
      if (!r.jobId) {
        await this.refreshLibrary();
        await this.joinFriend(inv.from, false, { ...inv, trust: r.slug });
        return;
      }
      this.#joinAfterInstall.set(r.jobId, inv);
      if (inv.packId) this.#joinAfterInstall.set(inv.packId, inv);
      // 30.11: своя сборка друга собирается по рецепту (catalog_build) — её конец приходит событием сборки, а не установки;
      // раньше гость собирал сборку и… оставался в лаунчере. Дождаться конца сборки и зайти.
      if (r.slug) {
        const jobId = r.jobId;
        void import('../bridge/content').then(async ({ contentApi }) => {
          const capi = await contentApi();
          const off = await capi.onBuild((b) => {
            if (b.jobId !== jobId) return;
            if (!b.finished) {
              this.#setup({ progress: b.total ? b.done / b.total : null, detail: b.current ? `Ставим «${b.current}» · ${b.done} из ${b.total}` : `Моды: ${b.done} из ${b.total}` });
              return;
            }
            off();
            this.#joinAfterInstall.delete(jobId);
            if (b.error) {
              this.#setup({ phase: 'error', detail: b.error });
              toasts.error('Сборка друга встала не целиком', b.error);
              return;
            }
            this.#setup({ progress: 1, detail: `Поставили ${b.results.filter((x) => x.ok).length} из ${b.results.length}` });
            const lost = b.results.filter((x) => !x.ok).map((x) => x.title);
            if (lost.length) toasts.show({ title: `Не нашли ${lost.length} мод(ов) друга`, text: `${lost.slice(0, 4).join(', ')}${lost.length > 4 ? ' и др.' : ''}. Если игра не пустит в мир — попроси друга обновить лаунчер и позвать ещё раз.`, icon: 'alert' });
            // заходим именно в эту копию — она только что собрана/досинхронизирована по сборке друга
            void this.refreshLibrary().then(() => this.joinFriend(inv.from, false, { ...inv, trust: r.slug }));
          });
        });
      }
      await this.refreshLibrary();
    } catch (e) {
      this.#setup({ phase: 'error', detail: (e as Error).message || String(e) });
      toasts.error('Не получилось поставить сборку друга', (e as Error).message);
    }
  }

  /** world — папка существующего мира; null — без входа в мир; newWorld — игра откроет главное меню («Создать мир») */
  /** FPS-бустер: предложение перед первым запуском тяжёлой сборки на слабом ПК (раз на сборку) */
  boostOffer = $state<{ slug: string; name: string; world: string | null; newWorld: boolean } | null>(null);
  #boostPrev = new Map<string, BoostStatus | null>();
  #ranSlug: string | null = null;
  #noticed = '';

  /** «Ставить VORDA Nexus в сборку?» — перед первым запуском сборки, куда подходит мод (BRIDGE 1.14, 22.11) */
  nexusAsk = $state<{ slug: string; name: string; world: string | null; newWorld: boolean } | null>(null);

  /** «Играть с друзьями через VORDA Link?» — перед первым запуском сборки (30.11), ответ — настройка сборки link */
  linkAsk = $state<{ slug: string; name: string; world: string | null; newWorld: boolean } | null>(null);
  /** Растёт при каждой смене VORDA Link сборки — переключатели у «Играть» перечитывают своё значение */
  linkRev = $state(0);

  async launch(slug: string, world: string | null = null, force = false, newWorld = false) {
    if (this.needAccount()) return;
    if (!force) {
      const link = await call('link_pack_get', { slug }).catch(() => null);
      if (link === 'inherit') {
        this.linkAsk = { slug, name: this.library.find((i) => i.slug === slug)?.name ?? slug, world, newWorld };
        return;
      }
      const nx = await call('nexus_choice', { slug }).catch(() => null);
      if (nx?.ask) {
        this.nexusAsk = { slug, name: this.library.find((i) => i.slug === slug)?.name ?? slug, world, newWorld };
        return;
      }
    }
    await this.#boostThenStart(slug, world, force, newWorld);
  }

  /** Ответ про VORDA Link: true/false — запомнить для сборки и играть дальше; null — закрыл окно, не играем */
  async linkAnswer(on: boolean | null) {
    const o = this.linkAsk;
    if (!o) return;
    this.linkAsk = null;
    if (on === null) return;
    const saved = await call('link_pack_set', { slug: o.slug, on }).then(() => true).catch((e) => (toasts.error('Выбор не сохранился', (e as Error).message), false));
    // не сохранилось — не запускаем, иначе вопрос всплыл бы снова по кругу
    if (!saved) return;
    this.linkRev++;
    if (on) toasts.ok('VORDA Link включён', 'Зайди в мир — он откроется друзьям сам. Звать: Alt+V → «Позвать друзей».');
    await this.launch(o.slug, o.world, false, o.newWorld);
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
    const fs = this.friendSetup;
    if (fs && fs.phase === 'install' && ((fs.jobId && p.jobId === fs.jobId) || (fs.packId && p.id === fs.packId))) {
      if (p.done && p.error) this.#setup({ phase: 'error', detail: p.error === 'cancelled' ? 'Установку отменили.' : p.error });
      else this.#setup({ progress: p.progress, detail: p.note ?? p.stage });
    }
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
      const host = this.#joinAfterInstall.get(p.id) ?? (p.jobId ? this.#joinAfterInstall.get(p.jobId) : undefined);
      if (host) {
        this.#joinAfterInstall.delete(p.id);
        if (p.jobId) this.#joinAfterInstall.delete(p.jobId);
        void this.joinFriend(host.from, false, host);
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

  /** Честный замер FPS (бустер, docs/handoff/boost-max.md): два запуска в один мир — без бустера и с ним */
  async boostBench(slug: string, world: string | null = null) {
    if (this.game.state !== 'idle' && this.game.state !== 'crashed') return toasts.error('Сначала закрой игру', 'Замер запускает игру сам.');
    try {
      const b = await call('boost_bench', { slug, world });
      toasts.show({ title: 'Честный замер: запуск 1 из 2', text: `Без бустера, мир «${b.world}». Около 40 секунд в мире камера делает круг — ничего не нажимай, игра закроется сама.`, icon: 'bolt' });
      await this.#benchLaunch(slug, b.world);
    } catch (e) {
      toasts.error('Замер не начался', (e as Error).message);
    }
  }

  /** Запуск для замера — без вопросов про VORDA Link, Nexus и бустер: они уже решены, а окно перед игрой сбило бы замер */
  async #benchLaunch(slug: string, world: string) {
    this.#boostPrev.set(slug, await call('boost_status', { slug }).catch(() => null));
    await this.#start(slug, world, false, false);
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
    // Честный замер: первый запуск готов — второй (с бустером) в тот же мир сразу, без вопросов
    if (news.kind === 'bench' && next.bench) {
      toasts.show({ title: news.title, text: news.text, icon: 'bolt' });
      await this.#benchLaunch(slug, next.bench.world);
      return;
    }
    if (news.kind === 'gain') toasts.ok(news.title, news.text, open);
    else toasts.show({ title: news.title, text: news.text, icon: 'info', action: open });
  }

  async #onInvite(i: Invite) {
    if (await this.#isPartyHost(i).catch(() => false)) {
      toasts.ok(`${i.from.nick} открыл мир — заходим`, 'Приглашение хозяина твоего пати принято само.');
      void call('invite_answer', { id: i.id, accept: true }).catch(() => {});
      void this.acceptInvite(i);
      return;
    }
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

/** Сколько помнить хозяина, к которому зашёл по приглашению: его новое приглашение (перезапуск пати) — без кнопки */
const JOINED_HOST_MS = 2 * 3600_000;

export const app = new AppState();
