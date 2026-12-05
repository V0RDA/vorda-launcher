// «Приглашение по ссылке» (docs/features/invite-link.md): playvorda.ru/i/<код> → установщик/лаунчер → мир друга.
// Типы, команды моста и их адаптеры: в Tauri — vorda_api (белый список ядра → site/lib/invite-links.mjs),
// в браузерном моке — localStorage. Интерфейс — lib/invite/*.
// 05.12 «Играть со мной» (docs/handoff/play-link.md): ссылка везёт сборку «как у друга» — паспорт, точные моды (рецепт),
// шейдеры и ресурспаки с Modrinth по SHA-1, выбор шейдера, OptiFine (extras); срок 2 ч / сутки / 3 дня; «Напомнить,
// когда откроет» (invite_link_wait); подхват после установки (invite_link_handoff).
import type { ItemRef } from './content';

export type InviteLinkState = 'live' | 'used' | 'expired' | 'revoked';
export type InviteTtl = 2 | 24 | 72;
export const INVITE_TTLS: { h: InviteTtl; label: string }[] = [
  { h: 2, label: '2 часа' },
  { h: 24, label: 'Сутки' },
  { h: 72, label: '3 дня' },
];
/** Что поверх модов: шейдеры и ресурспаки (только Modrinth: проект + SHA-1), выбор шейдера, порядок ресурспаков, OptiFine */
export interface InviteExtras {
  items: { kind: 'shader' | 'resourcepack'; projectId: string; sha1: string; name: string; file?: string }[];
  shader: string | null;
  resourcePacks: string[];
  optifine: boolean;
}
/** Ядро play_link.rs → pack_extras: то же + размер сборки и файлы, которых нет на Modrinth (друг их не получит) */
export interface PackExtras {
  items: InviteExtras['items'];
  manual: string[];
  shader: string | null;
  resourcePacks: string[];
  sizeMb: number;
}
/** Что поехало в ссылку — зовущий видит честно, что получит друг */
export interface InviteIncluded {
  mods: number;
  shaders: number;
  resourcepacks: number;
  optifine: boolean;
  sizeMb: number | null;
  /** не поедут: файлы, которых нет на Modrinth / CurseForge */
  manual: string[];
}
/** Ссылка, которую создал я: «Мои ссылки» в окне «Позвать по ссылке» */
export interface InviteLinkMine {
  code: string;
  url: string;
  packName: string;
  world: boolean;
  worldName?: string | null;
  uses: number;
  maxUses: number;
  expiresAt: string;
  ttlHours?: number;
  state: InviteLinkState;
  /** «Напомнить, когда откроет»: сколько принявших ждут мир */
  waiting?: number;
}
/** Публичный вид ссылки (GET invite-links/<код>, без входа) */
export interface InviteLinkView {
  code: string;
  state: InviteLinkState;
  from: { nickname: string };
  pack: { name: string; minecraft: string; loader: string; cover: string | null; sizeMb?: number | null; shaders?: number; resourcepacks?: number; optifine?: boolean };
  world: boolean;
  /** название мира от зовущего (только в лаунчере; сайт чистит ссылки и адреса) */
  worldName?: string | null;
  expiresAt: string;
  ttlHours?: number;
  usesLeft: number;
}
/** Гашение: дружба уже взаимная, сборка — паспорт (catalogId у сборок каталога) или рецепт */
export interface InviteLinkRedeemed {
  inviter: { id: string; nickname: string; avatar: string | null };
  pack: { identity: { catalogId?: string | null; name?: string } & Record<string, unknown>; recipe: unknown; cover: string | null; extras?: InviteExtras | null; sizeMb?: number | null };
  world: boolean;
  worldName?: string | null;
}
export type InviteCreated = { code: string; url: string; expiresAt: string; maxUses: number; ttlHours?: number; included?: InviteIncluded };

export interface InviteLinkCommands {
  invite_link_create: [{ slug: string; maxUses: 1 | 5 | 10; world: boolean; cover?: string | null; ttlHours?: InviteTtl; worldName?: string | null }, InviteCreated];
  invite_link_list: [void, InviteLinkMine[]];
  invite_link_revoke: [{ code: string }, void];
  invite_link_get: [{ code: string }, InviteLinkView];
  invite_link_redeem: [{ code: string }, InviteLinkRedeemed];
  /** Открыт ли сейчас мир друга (presence/<id>) — для «Ждём, когда Стив откроет мир» */
  invite_link_world_open: [{ friendId: string }, boolean];
  /** «Напомнить, когда откроет»: сказать сайту, что ждём мир (зовущий видит «ждут: N»), или больше не ждём */
  invite_link_wait: [{ code: string; on: boolean }, void];
  /** После первого входа: приглашение, которое страница ссылки запомнила для этого IP (или null) */
  invite_link_handoff: [void, string | null];
  /** Ядро play_link.rs: шейдеры, ресурспаки, выбор шейдера и размер сборки */
  pack_extras: [{ slug: string }, PackExtras];
  /** Ядро play_link.rs: у гостя выбрать шейдер друга и включить ресурспаки (только то, что уже стоит) */
  pack_extras_apply: [{ slug: string; shader: string | null; resourcePacks: string[] }, { shader: boolean; resourcePacks: number }];
}

/** Шейдеры и ресурспаки из приглашения → позиции для catalog_build: ровно файл друга (SHA-1 с Modrinth). */
export function extrasRefs(e: InviteExtras | null | undefined): ItemRef[] {
  const seen = new Set<string>();
  const out: ItemRef[] = [];
  for (const i of e?.items ?? []) {
    if ((i.kind !== 'shader' && i.kind !== 'resourcepack') || !/^[A-Za-z0-9]{6,12}$/.test(i.projectId) || !/^[a-f0-9]{40}$/.test(i.sha1)) continue;
    const key = `mr:${i.projectId}`;
    if (seen.has(key)) continue;
    seen.add(key);
    out.push({ key, kind: i.kind, title: i.name || null, sha1: i.sha1 });
  }
  return out.slice(0, 40);
}

const plural = (n: number, f: [string, string, string]) => f[n % 10 === 1 && n % 100 !== 11 ? 0 : n % 10 >= 2 && n % 10 <= 4 && (n % 100 < 10 || n % 100 >= 20) ? 1 : 2];
/** «1,2 ГБ» / «812 МБ» */
export const sizeText = (mb: number | null | undefined) => (!mb || mb <= 0 ? '' : mb >= 1024 ? `${(mb / 1024).toFixed(1).replace('.', ',')} ГБ` : `${Math.round(mb)} МБ`);
/** «OptiFine и шейдеры», «ресурспаки» — что поставится поверх модов */
export function extrasText(p: { shaders?: number; resourcepacks?: number; optifine?: boolean }): string {
  const rp = p.resourcepacks ?? 0;
  const parts = [p.optifine ? 'OptiFine' : '', p.shaders ? (p.shaders === 1 ? 'шейдер' : 'шейдеры') : '', rp === 1 ? 'ресурспак' : rp > 1 ? `${rp} ${plural(rp, ['ресурспак', 'ресурспака', 'ресурспаков'])}` : ''].filter(Boolean);
  return parts.length > 1 ? `${parts.slice(0, -1).join(', ')} и ${parts.at(-1)}` : (parts[0] ?? '');
}
/** Подпись карточки: «сборка Celestia · 812 МБ · OptiFine и шейдер» */
export function inviteLine(name: string, pack: InviteLinkView['pack']): string {
  return [name ? `сборка ${name}` : '', sizeText(pack.sizeMb), extrasText(pack)].filter(Boolean).join(' · ');
}
/** Что поехало в ссылку: «Сборка, 42 мода, OptiFine и шейдер» */
export function includedText(i: InviteIncluded): string {
  const mods = i.mods ? `${i.mods} ${plural(i.mods, ['мод', 'мода', 'модов'])}` : 'сборка целиком';
  const extra = extrasText(i);
  return [mods, extra, sizeText(i.sizeMb)].filter(Boolean).join(' · ');
}

/** Где друг: мир открыт / в игре, но мир закрыт / в лаунчере / не в сети */
export type InviteHostState = 'open' | 'playing' | 'online' | 'offline';
export function hostText(s: InviteHostState, nick: string): { title: string; text: string } {
  switch (s) {
    case 'open':
      return { title: `Мир ${nick} открыт`, text: 'Заходи — он уже ждёт.' };
    case 'playing':
      return { title: `${nick} в игре, но мир закрыт`, text: 'Мир откроется для друзей, когда он нажмёт «Открыть для друзей» (или включит автооткрытие).' };
    case 'online':
      return { title: `${nick} в лаунчере, но не в игре`, text: 'Как только он зайдёт в мир и откроет его друзьям — сможешь войти.' };
    default:
      return { title: `${nick} сейчас не в сети`, text: 'Сборка уже стоит — зайдёшь одной кнопкой, когда он откроет мир.' };
  }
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
  if (h >= 48) {
    const d = Math.floor(h / 24);
    return `ещё ${d} ${d % 10 >= 2 && d % 10 <= 4 && (d % 100 < 10 || d % 100 >= 20) ? "дня" : "дней"}`;
  }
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
    async invite_link_create({ slug, maxUses, world, cover, ttlHours, worldName }) {
      const packIdentity = await call<Record<string, unknown> | null>('pack_identity', { slug }).catch(() => null);
      if (!packIdentity) throw new Error('Сначала поставь сборку — по ссылке друг получит ровно её.');
      // «как у друга»: точные моды (рецепт; у сборки каталога VORDA его нет — её ставят по id), шейдеры и ресурспаки
      // с Modrinth, выбор шейдера, OptiFine. Что не нашлось — честно показываем зовущему (manual).
      const [recipe, extras, optifine] = await Promise.all([
        call<{ files?: unknown[] } & Record<string, unknown>>('pack_invite_recipe', { slug }).catch(() => null),
        call<PackExtras>('pack_extras', { slug }).catch(() => null),
        call<{ enabled: boolean; offInContent: boolean }>('optifine_info', { slug })
          .then((i) => !!i?.enabled && !i.offInContent)
          .catch(() => false),
      ]);
      const ex: InviteExtras | null =
        extras || optifine ? { items: (extras?.items ?? []).map(({ kind, projectId, sha1, name, file }) => ({ kind, projectId, sha1, name, ...(file ? { file } : {}) })), shader: extras?.shader ?? null, resourcePacks: extras?.resourcePacks ?? [], optifine } : null;
      const made = await req<InviteCreated>('POST', '', {
        packIdentity,
        recipe: recipe ?? undefined,
        extras: ex ?? undefined,
        sizeMb: extras?.sizeMb || undefined,
        worldName: world && worldName?.trim() ? worldName.trim().slice(0, 40) : undefined,
        ttlHours: ttlHours ?? 24,
        maxUses,
        world,
        cover: cover ?? undefined,
      });
      const count = (k: 'shader' | 'resourcepack') => (ex?.items ?? []).filter((i) => i.kind === k).length;
      return { ...made, included: { mods: Array.isArray(recipe?.files) ? recipe.files.length : 0, shaders: count('shader'), resourcepacks: count('resourcepack'), optifine, sizeMb: extras?.sizeMb || null, manual: extras?.manual ?? [] } };
    },
    invite_link_wait: async ({ code: c, on }) => void (await req(on ? 'POST' : 'DELETE', `/${code(c)}/wait`)),
    async invite_link_handoff() {
      const r = await req<{ code?: string | null }>('POST', '/handoff');
      return r?.code && INVITE_CODE.test(r.code) ? r.code : null;
    },
    pack_extras: ({ slug }) => call<PackExtras>('pack_extras', { slug }),
    pack_extras_apply: ({ slug, shader, resourcePacks }) => call('pack_extras_apply', { slug, shader, resourcePacks }),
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
const SOON = new Date(Date.now() + 19 * 3600e3).toISOString();
/** Демо-приглашения мока: живое (мир открыт), истёкшее, мир закрыт */
const DEMO: Record<string, Omit<MockLink, 'code' | 'url'>> = {
  // сборки нет — «Установить и зайти»: сборка + OptiFine + шейдер, мир откроется на третьей проверке
  Kx7Pq2mWa9: { from: 'Mykola_Bud', pack: { name: 'All of Aeronautics', minecraft: '1.20.1', loader: 'Forge', cover: '/covers/aeronautics.webp', sizeMb: 812, shaders: 1, resourcepacks: 1, optifine: true }, worldName: 'Остров', catalogId: 'aeronautics', world: true, uses: 1, maxUses: 5, expiresAt: SOON, packName: 'All of Aeronautics', state: 'live', revoked: false },
  // сборка уже есть — «Открыть»
  Wt3Pq2mWa7: { from: 'Mykola_Bud', pack: { name: 'Immortal', minecraft: '1.20.1', loader: 'Forge', cover: '/covers/immortal.webp' }, catalogId: 'immortal', world: true, uses: 0, maxUses: 5, expiresAt: SOON, packName: 'Immortal', state: 'live', revoked: false },
  // истекла — «Попросить новую ссылку»
  Zz9Pq2mWa8: { from: 'Mykola_Bud', pack: { name: 'Celestia', minecraft: '1.20.1', loader: 'Fabric', cover: '/covers/celestia-2.webp' }, catalogId: 'celestia-2', world: false, uses: 0, maxUses: 1, expiresAt: '2020-01-01T00:00:00Z', packName: 'Celestia', state: 'expired', revoked: false },
};
let worldPolls = 0;
const MOCK_EXTRAS: InviteExtras = {
  items: [
    { kind: 'shader', projectId: 'HVnmMxH1', sha1: 'c'.repeat(40), name: 'Complementary Reimagined', file: 'ComplementaryReimagined_r5.2.2.zip' },
    { kind: 'resourcepack', projectId: 'Faithfu1', sha1: 'd'.repeat(40), name: 'Faithful 32x', file: 'Faithful 32x.zip' },
  ],
  shader: 'ComplementaryReimagined_r5.2.2.zip',
  resourcePacks: ['vanilla', 'file/Faithful 32x.zip'],
  optifine: true,
};
// мок «подхвата после установки»: ?handoff=<код> — будто страница ссылки запомнила его для этого IP
const handoffMock = typeof location !== 'undefined' ? new URLSearchParams(location.search).get('handoff') : null;

export const inviteLinksMock: MockHandlers = {
  invite_link_create({ slug, maxUses, world, ttlHours, worldName }) {
    const all = load();
    if (all.filter((l) => l.from === 'me' && stateOf(l) === 'live').length >= 5) throw new Error('[rate_limited] Живых ссылок может быть до 5 — отзови старую или подожди, пока она истечёт.');
    const code = mkCode();
    const name = slug.replace(/-/g, ' ').replace(/^./, (c) => c.toUpperCase());
    const ttl = ttlHours ?? 24;
    const expiresAt = new Date(Date.now() + ttl * 3600e3).toISOString();
    const l: MockLink = { code, url: `https://playvorda.ru/i/${code}`, packName: name, world, worldName: world ? (worldName?.trim() || null) : null, uses: 0, maxUses, expiresAt, ttlHours: ttl, waiting: 0, state: 'live', from: 'me', pack: { name, minecraft: '1.20.1', loader: 'Forge', cover: null, sizeMb: 812, shaders: 1, resourcepacks: 1, optifine: true }, catalogId: slug, revoked: false };
    save([l, ...all]);
    return { code, url: l.url, expiresAt, maxUses, ttlHours: ttl, included: { mods: 0, shaders: 1, resourcepacks: 1, optifine: true, sizeMb: 812, manual: ['мой-ресурспак.zip'] } };
  },
  invite_link_list: () =>
    load()
      .filter((l) => l.from === 'me')
      .map((l) => ({ code: l.code, url: l.url, packName: l.packName, world: l.world, worldName: l.worldName ?? null, uses: l.uses, maxUses: l.maxUses, expiresAt: l.expiresAt, ttlHours: l.ttlHours ?? 24, state: stateOf(l), waiting: l.waiting ?? 0 })),
  invite_link_wait() {},
  invite_link_handoff: () => (handoffMock && INVITE_CODE.test(handoffMock) ? handoffMock : null),
  pack_extras: () => ({ items: MOCK_EXTRAS.items, manual: [], shader: MOCK_EXTRAS.shader, resourcePacks: MOCK_EXTRAS.resourcePacks, sizeMb: 812 }),
  pack_extras_apply: () => new Promise((ok) => setTimeout(() => ok({ shader: true, resourcePacks: 2 }), 400)),
  invite_link_revoke({ code }) {
    save(load().map((l) => (l.code === code ? { ...l, revoked: true } : l)));
  },
  invite_link_get({ code }) {
    const d = DEMO[code] ?? load().find((l) => l.code === code);
    if (!d || !INVITE_CODE.test(code)) fail('invite_not_found');
    const l = d as MockLink;
    return { code, state: stateOf(l), from: { nickname: l.from === 'me' ? 'Player_UA' : l.from }, pack: l.pack, world: l.world, worldName: l.worldName ?? null, expiresAt: l.expiresAt, ttlHours: l.ttlHours ?? 24, usesLeft: Math.max(0, l.maxUses - l.uses) };
  },
  invite_link_redeem({ code }) {
    const l = (DEMO[code] ?? load().find((x) => x.code === code)) as MockLink | undefined;
    if (!l) return fail('invite_not_found');
    if (l.from === 'me') fail('invite_self');
    const st = stateOf(l);
    if (st !== 'live') fail('invite_' + st);
    worldPolls = 0;
    const extras = l.pack.optifine || l.pack.shaders ? MOCK_EXTRAS : null;
    return { inviter: { id: 'u1', nickname: l.from, avatar: null }, pack: { identity: { catalogId: l.catalogId, name: l.pack.name }, recipe: null, cover: l.pack.cover, extras, sizeMb: l.pack.sizeMb ?? null }, world: l.world, worldName: l.worldName ?? null };
  },
  // мок: мир друга откроется на третьей проверке — видно «Ждём, когда … откроет мир»
  invite_link_world_open: () => ++worldPolls >= 3,
};
