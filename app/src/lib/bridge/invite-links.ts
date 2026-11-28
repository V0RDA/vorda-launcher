// «Приглашение по ссылке» (docs/features/invite-link.md): playvorda.ru/i/<код> → установщик/лаунчер → мир друга.
// Типы, команды моста и их адаптеры: в Tauri — vorda_api (белый список ядра → site/lib/invite-links.mjs),
// в браузерном моке — localStorage. Интерфейс — lib/invite/*.

export type InviteLinkState = 'live' | 'used' | 'expired' | 'revoked';
/** Ссылка, которую создал я: «Мои ссылки» в окне «Позвать по ссылке» */
export interface InviteLinkMine {
  code: string;
  url: string;
  packName: string;
  world: boolean;
  uses: number;
  maxUses: number;
  expiresAt: string;
  state: InviteLinkState;
}
/** Публичный вид ссылки (GET invite-links/<код>, без входа) */
export interface InviteLinkView {
  code: string;
  state: InviteLinkState;
  from: { nickname: string };
  pack: { name: string; minecraft: string; loader: string; cover: string | null };
  world: boolean;
  expiresAt: string;
  usesLeft: number;
}
/** Гашение: дружба уже взаимная, сборка — паспорт (catalogId у сборок каталога) или рецепт */
export interface InviteLinkRedeemed {
  inviter: { id: string; nickname: string; avatar: string | null };
  pack: { identity: { catalogId?: string | null; name?: string } & Record<string, unknown>; recipe: unknown; cover: string | null };
  world: boolean;
}

export interface InviteLinkCommands {
  invite_link_create: [{ slug: string; maxUses: 1 | 5 | 10; world: boolean; cover?: string | null }, { code: string; url: string; expiresAt: string; maxUses: number }];
  invite_link_list: [void, InviteLinkMine[]];
  invite_link_revoke: [{ code: string }, void];
  invite_link_get: [{ code: string }, InviteLinkView];
  invite_link_redeem: [{ code: string }, InviteLinkRedeemed];
  /** Открыт ли сейчас мир друга (presence/<id>) — для «Ждём, когда Стив откроет мир» */
  invite_link_world_open: [{ friendId: string }, boolean];
}

/** Код ссылки-приглашения: 10 знаков без похожих символов. UUID (36 знаков) — личное приглашение, не ссылка. */
export const INVITE_CODE = /^[2-9A-HJ-NP-Za-km-np-z]{10}$/;

/** Тексты ошибок сайта (§4) по коду; ник подставляется. */
export function inviteError(code: string | null, nick = 'друг'): { text: string; action: 'ask' | 'catalog' | 'retry' } {
  switch (code) {
    case 'invite_not_found':
      return { text: 'Ссылка неполная или её не было', action: 'catalog' };
    case 'invite_expired':
      return { text: `Срок приглашения истёк — попроси у ${nick} новую ссылку`, action: 'ask' };
    case 'invite_used':
      return { text: 'Все места в приглашении заняты', action: 'ask' };
    case 'invite_revoked':
      return { text: `${nick} отозвал приглашение`, action: 'ask' };
    case 'invite_self':
      return { text: 'Это твоя ссылка — отправь её другу', action: 'catalog' };
    case 'invite_blocked':
      return { text: 'Это приглашение тебе недоступно', action: 'catalog' };
    case 'rate_limited':
      return { text: 'Слишком много приглашений подряд — попробуй через час', action: 'retry' };
    default:
      return { text: 'Не получилось открыть приглашение — проверь интернет', action: 'retry' };
  }
}
/** Код ошибки из текста «[invite_expired] …» */
export const errCode = (e: unknown): string | null => /^\[([a-z_]+)\]/.exec(String((e as Error)?.message ?? e))?.[1] ?? null;

/** Ссылки «поделиться» в мессенджерах */
export function shareUrls(url: string, packName: string, nick: string) {
  const text = `${nick} зовёт тебя в ${packName} — Minecraft, установка в пару кликов`;
  return {
    telegram: `https://t.me/share/url?url=${encodeURIComponent(url)}&text=${encodeURIComponent(text)}`,
    vk: `https://vk.com/share.php?url=${encodeURIComponent(url)}`,
  };
}

/** Сколько осталось жить ссылке: «ещё 23 ч», «ещё 40 мин», «истекла» */
export function leftText(expiresAt: string, now = Date.now()): string {
  const ms = Date.parse(expiresAt) - now;
  if (!(ms > 0)) return 'истекла';
  const h = Math.floor(ms / 3600e3);
  return h >= 1 ? `ещё ${h} ч` : `ещё ${Math.max(1, Math.round(ms / 60e3))} мин`;
}

type Api = <R>(method: 'GET' | 'POST' | 'PUT' | 'DELETE', route: string, body?: object) => Promise<{ status: number; data: R }>;
type Call = <R>(cmd: string, args?: Record<string, unknown>) => Promise<R>;
type Handlers = { [K in keyof InviteLinkCommands]: (a: InviteLinkCommands[K][0]) => Promise<InviteLinkCommands[K][1]> };
type MockHandlers = { [K in keyof InviteLinkCommands]: (a: InviteLinkCommands[K][0]) => Promise<InviteLinkCommands[K][1]> | InviteLinkCommands[K][1] };

export function inviteLinksTauri(call: Call, api: Api): Handlers {
  const req = async <R>(method: 'GET' | 'POST' | 'DELETE', route: string, body?: object): Promise<R> => {
    const r = await api<R & { error?: string; code?: string }>(method, 'invite-links' + route, method === 'GET' ? undefined : (body ?? {}));
    if (r.status >= 400) {
      const d = (r.data ?? {}) as { error?: string; code?: string };
      throw new Error((d.code ? `[${d.code}] ` : '') + (d.error ?? 'Не получилось — попробуй ещё раз.'));
    }
    return r.data;
  };
  const code = (c: string) => {
    if (!INVITE_CODE.test(c)) throw new Error('[invite_not_found] Ссылка неполная или её не было');
    return c;
  };
  return {
    async invite_link_create({ slug, maxUses, world, cover }) {
      const packIdentity = await call<Record<string, unknown> | null>('pack_identity', { slug }).catch(() => null);
      if (!packIdentity) throw new Error('Сначала поставь сборку — по ссылке друг получит ровно её.');
      return req('POST', '', { packIdentity, maxUses, world, cover: cover ?? undefined });
    },
    invite_link_list: async () => (await req<{ items: InviteLinkMine[] }>('GET', '')).items ?? [],
    invite_link_revoke: async ({ code: c }) => void (await req('DELETE', '/' + code(c))),
    invite_link_get: ({ code: c }) => req('GET', '/' + code(c)),
    invite_link_redeem: ({ code: c }) => req('POST', `/${code(c)}/redeem`),
    async invite_link_world_open({ friendId }) {
      const r = await api<{ server?: string }>('GET', `presence/${encodeURIComponent(friendId)}`).catch(() => null);
      return !!r?.data?.server;
    },
  };
}

// ---- браузерный мок: «сервер» — localStorage; ?invite=<код> открывает карточку приглашённого
const KEY = 'vorda.mock.invite-links';
interface MockLink extends InviteLinkMine {
  from: string;
  pack: InviteLinkView['pack'];
  catalogId: string;
  revoked: boolean;
}
const load = (): MockLink[] => {
  try {
    return JSON.parse(localStorage.getItem(KEY) || '[]');
  } catch {
    return [];
  }
};
const save = (l: MockLink[]) => {
  try {
    localStorage.setItem(KEY, JSON.stringify(l));
  } catch {
    /* приватный режим */
  }
};
const ALPHA = '23456789ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnpqrstuvwxyz';
const mkCode = () => Array.from(crypto.getRandomValues(new Uint8Array(10)), (b) => ALPHA[b % ALPHA.length]).join('');
const stateOf = (l: MockLink, now = Date.now()): InviteLinkState => (l.revoked ? 'revoked' : l.uses >= l.maxUses ? 'used' : Date.parse(l.expiresAt) <= now ? 'expired' : 'live');
const fail = (code: string) => {
  throw new Error(`[${code}] ${inviteError(code, 'Mykola_Bud').text}`);
};
/** Демо-приглашения мока: живое (мир открыт), истёкшее, мир закрыт */
const DEMO: Record<string, Omit<MockLink, 'code' | 'url'>> = {
  // сборки нет — «Установить», после установки мир откроется на третьей проверке
  Kx7Pq2mWa9: { from: 'Mykola_Bud', pack: { name: 'All of Aeronautics', minecraft: '1.20.1', loader: 'Forge', cover: '/covers/aeronautics.webp' }, catalogId: 'aeronautics', world: true, uses: 1, maxUses: 5, expiresAt: '2099-01-01T00:00:00Z', packName: 'All of Aeronautics', state: 'live', revoked: false },
  // сборка уже есть — «Открыть»
  Wt3Pq2mWa7: { from: 'Mykola_Bud', pack: { name: 'Immortal', minecraft: '1.20.1', loader: 'Forge', cover: '/covers/immortal.webp' }, catalogId: 'immortal', world: true, uses: 0, maxUses: 5, expiresAt: '2099-01-01T00:00:00Z', packName: 'Immortal', state: 'live', revoked: false },
  // истекла — «Попросить новую ссылку»
  Zz9Pq2mWa8: { from: 'Mykola_Bud', pack: { name: 'Celestia', minecraft: '1.20.1', loader: 'Fabric', cover: '/covers/celestia-2.webp' }, catalogId: 'celestia-2', world: false, uses: 0, maxUses: 1, expiresAt: '2020-01-01T00:00:00Z', packName: 'Celestia', state: 'expired', revoked: false },
};
let worldPolls = 0;

export const inviteLinksMock: MockHandlers = {
  invite_link_create({ slug, maxUses, world }) {
    const all = load();
    if (all.filter((l) => l.from === 'me' && stateOf(l) === 'live').length >= 5) throw new Error('[rate_limited] Живых ссылок может быть до 5 — отзови старую или подожди, пока она истечёт.');
    const code = mkCode();
    const name = slug.replace(/-/g, ' ').replace(/^./, (c) => c.toUpperCase());
    const expiresAt = new Date(Date.now() + 24 * 3600e3).toISOString();
    const l: MockLink = { code, url: `https://playvorda.ru/i/${code}`, packName: name, world, uses: 0, maxUses, expiresAt, state: 'live', from: 'me', pack: { name, minecraft: '1.20.1', loader: 'Forge', cover: null }, catalogId: slug, revoked: false };
    save([l, ...all]);
    return { code, url: l.url, expiresAt, maxUses };
  },
  invite_link_list: () =>
    load()
      .filter((l) => l.from === 'me')
      .map((l) => ({ code: l.code, url: l.url, packName: l.packName, world: l.world, uses: l.uses, maxUses: l.maxUses, expiresAt: l.expiresAt, state: stateOf(l) })),
  invite_link_revoke({ code }) {
    save(load().map((l) => (l.code === code ? { ...l, revoked: true } : l)));
  },
  invite_link_get({ code }) {
    const d = DEMO[code] ?? load().find((l) => l.code === code);
    if (!d || !INVITE_CODE.test(code)) fail('invite_not_found');
    const l = d as MockLink;
    return { code, state: stateOf(l), from: { nickname: l.from === 'me' ? 'Player_UA' : l.from }, pack: l.pack, world: l.world, expiresAt: l.expiresAt, usesLeft: Math.max(0, l.maxUses - l.uses) };
  },
  invite_link_redeem({ code }) {
    const l = (DEMO[code] ?? load().find((x) => x.code === code)) as MockLink | undefined;
    if (!l) return fail('invite_not_found');
    if (l.from === 'me') fail('invite_self');
    const st = stateOf(l);
    if (st !== 'live') fail('invite_' + st);
    worldPolls = 0;
    return { inviter: { id: 'u1', nickname: l.from, avatar: null }, pack: { identity: { catalogId: l.catalogId, name: l.pack.name }, recipe: null, cover: l.pack.cover }, world: l.world };
  },
  // мок: мир друга откроется на третьей проверке — видно «Ждём, когда … откроет мир»
  invite_link_world_open: () => ++worldPolls >= 3,
};
