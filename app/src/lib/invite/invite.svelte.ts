// Приглашение по ссылке у приглашённого (docs/features/invite-link.md §7): playvorda.ru/i/<код> → vorda://invite/<код>.
// Код живёт здесь и в localStorage, пока игрок входит или регистрируется: приглашение «висит сверху и не теряется».
// Шаги: view (карточка) → redeem (гашение = дружба) → сборка есть: «Открыть» / нет: «Установить» → мир друга открыт:
// «Войти в мир» / закрыт: «Ждём, когда … откроет мир» (проверка раз в 30 с). Ошибки — текст сайта и одно действие.
import { call, errCode, inviteError, INVITE_CODE, type InviteLinkRedeemed, type InviteLinkView } from '../bridge';
import { app } from '../state/app.svelte';
import { router } from '../state/router.svelte';
import { toasts } from '../state/toasts.svelte';

const KEY = 'vorda.invite.pending';
export type InvitePhase =
  | { s: 'loading' }
  | { s: 'view'; v: InviteLinkView }
  | { s: 'redeeming'; v: InviteLinkView }
  | { s: 'ready'; v: InviteLinkView; r: InviteLinkRedeemed }
  | { s: 'installing'; v: InviteLinkView; r: InviteLinkRedeemed }
  | { s: 'waiting'; v: InviteLinkView; r: InviteLinkRedeemed; checks: number }
  | { s: 'open'; v: InviteLinkView; r: InviteLinkRedeemed }
  | { s: 'error'; code: string | null; nick: string; text: string; action: 'ask' | 'catalog' | 'retry'; v?: InviteLinkView };

class InviteLink {
  code = $state<string | null>(null);
  phase = $state<InvitePhase>({ s: 'loading' });
  /** Что на самом деле поставится — название и обложка из каталога по catalogId после гашения (аудит R2-4):
   *  данные приглашения (pack.name, cover) задаёт автор ссылки, им для установки не верим */
  cat = $state.raw<{ id: string; name: string; cover: string | null } | null>(null);
  /** свёрнута в полоску сверху (игрок ещё входит или смотрит сборку) */
  folded = $state(false);
  #timer: ReturnType<typeof setInterval> | null = null;

  constructor() {
    try {
      const c = localStorage.getItem(KEY);
      if (c && INVITE_CODE.test(c)) this.open(c);
    } catch {
      /* приватный режим */
    }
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
    try {
      localStorage.setItem(KEY, code);
    } catch {
      /* приватный режим */
    }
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

  /** «Принять»: гашение — взаимная дружба и сборка; дальше — открыть, поставить или ждать мир */
  async accept() {
    const p = this.phase;
    if (p.s !== 'view' || !this.code) return;
    if (!app.account) return void (this.folded = true); // сначала вход — карточка ждёт сверху
    this.phase = { s: 'redeeming', v: p.v };
    try {
      const r = await call('invite_link_redeem', { code: this.code });
      const id = r.pack.identity.catalogId;
      const pd = id ? await call('catalog_pack', { id }).catch(() => null) : null;
      this.cat = id ? { id, name: pd?.name ?? r.pack.identity.name ?? id, cover: pd?.cover ?? null } : null;
      this.phase = { s: 'ready', v: p.v, r };
      this.forget();
      await app.refreshLibrary();
      if (this.has(r)) void this.afterInstall();
    } catch (e) {
      this.fail(errCode(e), p.v.from.nickname, p.v);
    }
  }

  /** Сборка из приглашения уже стоит? (паспорт из каталога) */
  has(r: InviteLinkRedeemed): string | null {
    const id = r.pack.identity.catalogId;
    return (id && app.library.find((i) => i.packId === id || i.slug === id)?.slug) || null;
  }
  packId(r: InviteLinkRedeemed): string | null {
    return r.pack.identity.catalogId ?? null;
  }

  install() {
    const p = this.phase;
    if (p.s !== 'ready') return;
    const id = this.packId(p.r);
    if (!id) return toasts.error('Эту сборку пока не получится поставить по ссылке', `Попроси ${p.r.inviter.nickname} позвать тебя из «Друзей».`);
    this.phase = { s: 'installing', v: p.v, r: p.r };
    void app.install(id, this.cat?.name ?? id);
  }

  /** Установка закончилась (или сборка уже была): мир друга открыт — «Войти», закрыт — ждём */
  async afterInstall() {
    const p = this.phase;
    if (p.s !== 'ready' && p.s !== 'installing') return;
    if (!p.r.world) return void (this.phase = { s: 'open', v: p.v, r: p.r });
    const open = await call('invite_link_world_open', { friendId: p.r.inviter.id }).catch(() => false);
    if (open) this.phase = { s: 'open', v: p.v, r: p.r };
    else {
      this.phase = { s: 'waiting', v: p.v, r: p.r, checks: 1 };
      this.#poll();
    }
  }

  #poll() {
    this.#stop();
    this.#timer = setInterval(async () => {
      const p = this.phase;
      if (p.s !== 'waiting') return this.#stop();
      const open = await call('invite_link_world_open', { friendId: p.r.inviter.id }).catch(() => false);
      if (this.phase.s !== 'waiting') return;
      if (open) {
        this.#stop();
        this.phase = { s: 'open', v: p.v, r: p.r };
      } else this.phase = { ...p, checks: p.checks + 1 };
    }, 30_000);
  }
  #stop() {
    if (this.#timer) clearInterval(this.#timer);
    this.#timer = null;
  }
  /** Проверить сейчас, не дожидаясь 30 с */
  async recheck() {
    const p = this.phase;
    if (p.s !== 'waiting') return;
    const open = await call('invite_link_world_open', { friendId: p.r.inviter.id }).catch(() => false);
    if (open && this.phase.s === 'waiting') {
      this.#stop();
      this.phase = { s: 'open', v: p.v, r: p.r };
    }
  }

  /** «Войти в мир …» — обычный вход к другу через VORDA Link */
  join() {
    const p = this.phase;
    if (p.s !== 'open' && p.s !== 'waiting') return;
    const host = { id: p.r.inviter.id, nick: p.r.inviter.nickname };
    const slug = this.has(p.r);
    this.close();
    if (p.r.world) void app.joinFriend(host);
    else if (slug) void app.launch(slug);
  }
  /** «Играть пока одному» */
  solo() {
    const p = this.phase;
    if (p.s !== 'waiting' && p.s !== 'open') return;
    const slug = this.has(p.r);
    this.close();
    if (slug) void app.launch(slug);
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
    try {
      localStorage.removeItem(KEY);
    } catch {
      /* приватный режим */
    }
  }
  close() {
    this.#stop();
    this.forget();
    this.code = null;
    this.cat = null;
    this.phase = { s: 'loading' };
  }
}

export const inviteLink = new InviteLink();
