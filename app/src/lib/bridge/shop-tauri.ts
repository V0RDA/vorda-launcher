// Адаптер вордов, витрины, оплаты и профиля к ядру: всё через vorda_api (белый список ядра) и сайт playvorda.ru.
// Ответы сайта — lib/hosting.mjs (баланс, платежи, VORDA+), lib/cosmetics-api.mjs (витрина), lib/service.mjs (профиль),
// lib/avatars.mjs (свой аватар). Деньги сайт считает в копейках: здесь всё делится на 100.
import { countTitle } from '../logic/ruCount';
import { provisionalBadges } from '../profile/badgeRules';
import type * as S from './shop';
type ProfileFullOut = S.ProfileFull;
import type { AvatarId, Quest, QuestRun, QuestStage, QuestWorld } from './types';
import { challengeBoard } from './challengeBoard';

type Api = <R>(method: 'GET' | 'POST' | 'PUT' | 'DELETE', route: string, body?: object) => Promise<{ status: number; data: R }>;
type Call = <R>(cmd: string, args?: Record<string, unknown>) => Promise<R>;
type Handlers = { [K in keyof S.ShopCommands]: (a: S.ShopCommands[K][0]) => Promise<S.ShopCommands[K][1]> };

const SITE = 'https://playvorda.ru';
const KOP = 100;
const v = (kop: unknown) => Math.floor(Number(kop || 0) / KOP);
/** Выбор окна подтверждения: целые ворды ≥ 0; без выбора поле не шлём — сайт возьмёт максимум бонусных, как раньше. */
export const withBonus = (bonus: number | undefined) => (typeof bonus === 'number' && Number.isFinite(bonus) ? { bonus: Math.max(0, Math.floor(bonus)) } : {});
const ts = (iso: unknown) => (typeof iso === 'string' ? Date.parse(iso) || null : null);
const err = (d: unknown, fallback: string) => (d && typeof d === 'object' && typeof (d as { error?: unknown }).error === 'string' ? (d as { error: string }).error : fallback);
const AVATARS: AvatarId[] = ['traveler', 'knight', 'mage', 'fox', 'creeper', 'ender'];
const avatarId = (a: unknown): AvatarId => ((AVATARS as string[]).includes(String(a)) ? (a as AvatarId) : 'traveler');
const plusOf = (p: unknown): S.PlusState => {
  const x = (p ?? {}) as Record<string, unknown>;
  return { active: !!x.active, endsAt: typeof x.endsAt === 'string' ? x.endsAt : null, autoRenew: !!x.autoRenew };
};
const KINDS: S.WalletEntry['kind'][] = ['topup', 'cosmetic', 'plus', 'hosting', 'quest', 'grant', 'referral', 'refund'];
const kindOf = (k: unknown): S.WalletEntry['kind'] => {
  const s = String(k ?? '');
  if (s.startsWith('plus')) return 'plus';
  // наборы «образ целиком» (site/lib/bundles.mjs) — та же Мастерская
  if (s === 'bundle') return 'cosmetic';
  if (s.startsWith('quest') || s === 'play') return 'quest';
  if (s.startsWith('ref')) return 'referral';
  if (s.startsWith('hosting') || s === 'hours') return 'hosting';
  return (KINDS as string[]).includes(s) ? (s as S.WalletEntry['kind']) : 'other';
};
/** Ссылка с сайта: относительная → полная; чужие домены не принимаем. */
const siteUrl = (u: unknown): string | null => {
  if (typeof u !== 'string' || !u) return null;
  if (u.startsWith('/')) return SITE + u;
  return u.startsWith(SITE + '/') || u.startsWith('data:image/png') ? u : null;
};

// ---------- «Приведи друга» и программа авторов (site/lib/referrals.mjs, site/lib/creators.mjs) ----------
const num = (x: unknown, d = 0) => (Number.isFinite(Number(x)) ? Number(x) : d);
const str = (x: unknown) => (typeof x === 'string' && x ? x : null);
const rub = (kop: unknown) => Math.floor(num(kop) / KOP);
/** Ответ GET /api/referrals как в проде (site/lib/referrals.mjs view). Чего нет — того не придумываем: null / пусто. */
export function referralsOf(d: Record<string, unknown>): S.Referrals {
  const obj = (x: unknown) => (x && typeof x === 'object' && !Array.isArray(x) ? (x as Record<string, unknown>) : null);
  const list = (x: unknown) => (Array.isArray(x) ? (x as unknown[]).map(obj).filter((v): v is Record<string, unknown> => !!v) : []);
  const has = (o: Record<string, unknown>, k: string) => Number.isFinite(Number(o[k])) && o[k] !== null && o[k] !== '';
  const sh = obj(d.share);
  const ap = obj(d.applied);
  const code = String(d.code ?? '');
  return {
    code,
    link: siteUrl(d.link) ?? `${SITE}/ref/${code}`,
    counted: num(d.counted),
    canApply: !!d.canApply,
    applied: ap && typeof ap.code === 'string' ? { code: ap.code, kind: String(ap.kind ?? 'friend'), status: String(ap.status ?? ''), label: str(ap.label) } : null,
    applyUntil: str(d.applyUntil),
    friends: list(d.friends).map(referralFriend),
    share: sh && ['percent', 'months', 'cap', 'start'].every((k) => has(sh, k)) ? { percent: num(sh.percent), months: num(sh.months), cap: num(sh.cap), start: num(sh.start), earned: num(sh.earned) } : null,
    tiers: list(d.tiers).filter((t) => has(t, 'friends')).map((t) => ({ friends: num(t.friends), kind: String(t.kind ?? ''), amount: num(t.amount), reached: !!t.reached })),
    qualifyMinutes: has(d, 'qualifyMinutes') ? num(d.qualifyMinutes) : null,
  };
}
export const referralFriend = (f: Record<string, unknown>): S.ReferralFriend => ({ nick: String(f.nickname ?? f.nick ?? 'Игрок'), status: String(f.status ?? ''), minutes: num(f.minutes) });
const CREATOR_STATUSES = ['pending', 'approved', 'rejected', 'banned'];
export const creatorOf = (x: unknown): S.Creator => {
  const d = (x ?? {}) as Record<string, unknown>;
  const t = (d.terms ?? {}) as Record<string, unknown>;
  const b = (d.balance ?? {}) as Record<string, unknown>;
  const list = (v: unknown) => (Array.isArray(v) ? (v as Record<string, unknown>[]) : []);
  return {
    status: CREATOR_STATUSES.includes(String(d.status)) ? (d.status as S.CreatorStatus) : null,
    note: str(d.note),
    channels: list(d.channels).map((c) => ({ platform: String(c.platform ?? ''), url: String(c.url ?? '') })).filter((c) => /^https:\/\//.test(c.url)),
    code: str(d.code),
    link: str(d.code) ? `${SITE}/r/${String(d.code)}` : null,
    terms: { rate: num(t.rate, 100), minViews: num(t.minViews, 1000), holdDays: num(t.holdDays, 14), capVideo: num(t.capVideo, 5000), capMonth: num(t.capMonth, 30000), minPayout: num(t.minPayout, 500), vordsBonus: num(t.vordsBonus, 20), videosPerDay: num(t.videosPerDay, 5) },
    balance: { available: rub(b.available), earned: rub(b.earned), month: rub(b.month), paid: rub(b.paid), requested: rub(b.requested), pending: rub(b.pending) },
    videos: list(d.videos).map((v) => ({
      id: String(v.id ?? ''), platform: String(v.platform ?? ''), url: /^https:\/\//.test(String(v.url)) ? String(v.url) : '', title: str(v.title),
      status: (['pending', 'approved', 'rejected', 'banned'].includes(String(v.status)) ? v.status : 'pending') as S.CreatorVideo['status'],
      views: num(v.views), viewsAt: str(v.viewsAt), viewsSource: str(v.viewsSource), linkOk: typeof v.linkOk === 'boolean' ? v.linkOk : null,
      holdUntil: str(v.holdUntil), settled: !!v.settled, earned: rub(v.earned), note: str(v.note), createdAt: String(v.createdAt ?? ''),
    })),
    payouts: list(d.payouts).map((p) => ({
      id: String(p.id ?? ''), amount: rub(p.amount), method: p.method === 'vords' ? 'vords' : 'money', vords: p.vords == null ? null : num(p.vords),
      status: (['requested', 'paid', 'rejected', 'canceled'].includes(String(p.status)) ? p.status : 'requested') as S.CreatorPayout['status'],
      note: str(p.note), requestedAt: String(p.requestedAt ?? ''), doneAt: str(p.doneAt),
    })),
    canReapplyAt: str(d.canReapplyAt),
  };
};
const creatorReply = (r: { status: number; data: unknown }, fallback: string): S.CreatorResult => (r.status < 300 ? { ok: true, creator: creatorOf(r.data) } : { ok: false, message: err(r.data, fallback) });

export const DEFAULT_PRICES: S.Prices = {
  topupMin: 50,
  topupMax: 10000,
  bonuses: [[500, 5], [1000, 10], [3000, 15]],
  plusTerms: [[1, 399], [3, 1079], [6, 1999], [9, 2799], [12, 3499]],
  bonusShare: 50,
  methods: { card: true, sbp: true, crypto: false },
};
let prices: S.Prices | null = null;
/** hosting/config → methods; сайт до 21.11 не знал sbp — тогда СБП идёт вместе с картой (одна форма Getplatinum). */
const methodsOf = (m: { card?: boolean; sbp?: boolean; crypto?: boolean } | undefined) => {
  const card = m?.card !== false;
  return { card, sbp: typeof m?.sbp === 'boolean' ? m.sbp : card, crypto: m?.crypto === true };
};

export function shopTauri(call: Call, api: Api): Handlers {
  async function loadPrices(): Promise<S.Prices> {
    if (prices) return prices;
    const r = await api<Record<string, unknown>>('GET', 'hosting/config').catch(() => null);
    const d = r?.status === 200 ? r.data : null;
    const top = (d?.topup ?? {}) as Record<string, unknown>;
    const plus = (d?.plus ?? {}) as { terms?: { months: number; price: number }[] };
    prices = d
      ? {
          topupMin: Number(top.min ?? DEFAULT_PRICES.topupMin),
          topupMax: Number(top.max ?? DEFAULT_PRICES.topupMax),
          bonuses: Array.isArray(top.bonuses) ? (top.bonuses as [number, number][]) : DEFAULT_PRICES.bonuses,
          plusTerms: Array.isArray(plus.terms) ? plus.terms.map((t) => [t.months, v(t.price)] as [number, number]) : DEFAULT_PRICES.plusTerms,
          bonusShare: Number(d.bonusShare ?? 50),
          methods: methodsOf(d.methods as { card?: boolean; sbp?: boolean; crypto?: boolean } | undefined),
        }
      : DEFAULT_PRICES;
    return prices;
  }

  return {
    async wallet_get() {
      const [r, p] = await Promise.all([api<Record<string, unknown>>('GET', 'hosting/balance'), loadPrices()]);
      if (r.status === 404) return { enabled: false, balance: 0, paid: 0, bonus: 0, spendable: 0, plus: plusOf(null), history: [], prices: p };
      if (r.status >= 300) throw err(r.data, 'Баланс вордов не загрузился.');
      const b = (r.data.balance ?? {}) as Record<string, unknown>;
      const history = (Array.isArray(r.data.history) ? r.data.history : []) as Record<string, unknown>[];
      return {
        enabled: true,
        balance: v(b.total),
        paid: v(b.paid),
        bonus: v(b.bonus),
        spendable: v(b.spendable ?? b.total),
        plus: plusOf(r.data.plus),
        history: history.map((x) => ({ id: String(x.id), amount: v(x.amount), bonus: v(x.bonus), kind: kindOf(x.kind), note: String(x.note ?? ''), at: ts(x.createdAt) ?? Date.now() })),
        prices: p,
      };
    },
    async wallet_topup({ amount, method = 'card', purpose, months }) {
      // card и sbp — Getplatinum, crypto — Platega; после оплаты провайдер вернёт на playvorda.ru/pay#paid/<id>.
      // Выключенный способ → 503/410 → заглушка «ничего не списано»
      const r = await api<{ payment?: Record<string, unknown>; error?: string }>('POST', 'payments/topup', { amount, method, ...(purpose ? { purpose, months: months ?? 1 } : {}) });
      if (r.status === 404 || r.status === 503 || r.status === 410) return { ok: false, code: 'disabled', message: 'Оплата временно недоступна. Ничего не списано.' };
      if (r.status === 429) return { ok: false, code: 'limit', message: err(r.data, 'Слишком много платежей за час.') };
      if (r.status >= 300 || !r.data.payment) return { ok: false, code: r.status === 400 ? 'invalid' : 'error', message: err(r.data, 'Платёж не создался. Попробуй ещё раз.') };
      const p = r.data.payment;
      const url = typeof p.confirmationUrl === 'string' && /^https:\/\//.test(p.confirmationUrl) ? p.confirmationUrl : null;
      // Страницу оплаты открывает ядро в системном браузере: данные карты вводятся только там.
      if (url) await call('open_url', { url }).catch(() => undefined);
      return { ok: true, paymentId: String(p.id), url, amount: v(p.amount), bonus: v(p.bonus), status: (p.status as S.PayStatus) ?? 'pending' };
    },
    async payment_status({ id }) {
      const r = await api<{ payment?: Record<string, unknown>; balance?: Record<string, unknown>; plus?: unknown }>('GET', `payments/${id}`);
      if (r.status >= 300 || !r.data.payment) return { id, status: 'pending', amount: 0, bonus: 0, failure: null, balance: null, plus: null };
      const p = r.data.payment;
      return { id, status: (p.status as S.PayStatus) ?? 'pending', amount: v(p.amount), bonus: v(p.bonus), failure: (p.failure as string) ?? null, balance: r.data.balance ? v(r.data.balance.total) : null, plus: r.data.plus ? plusOf(r.data.plus) : null };
    },
    async plus_buy({ months, requestId, bonus }) {
      const r = await api<{ plus?: unknown; balance?: Record<string, unknown>; error?: string }>('POST', 'payments/plus', { months, requestId, ...withBonus(bonus) });
      if (r.status === 402) return { ok: false, code: 'short', message: err(r.data, 'Не хватает вордов на VORDA+.') };
      if (r.status === 404) return { ok: false, code: 'disabled', message: 'VORDA+ откроется вместе с балансом вордов.' };
      if (r.status >= 300) return { ok: false, code: 'error', message: err(r.data, 'Не получилось оформить VORDA+.') };
      return { ok: true, plus: plusOf(r.data.plus), balance: v(r.data.balance?.total) };
    },
    async plus_auto_renew({ on }) {
      const r = await api<{ plus?: unknown; error?: string }>('PUT', 'payments/plus', { autoRenew: on });
      if (r.status >= 300) throw err(r.data, 'Автопродление не переключилось.');
      return plusOf(r.data.plus);
    },
    async cosmetics_showcase() {
      const r = await api<Record<string, unknown>>('GET', 'cosmetics');
      if (r.status >= 300) return { shop: false, balance: null, items: [], equipped: {} };
      const items = (Array.isArray(r.data.items) ? r.data.items : []) as Record<string, unknown>[];
      const bal = r.data.balance as { vords?: number } | null;
      return {
        shop: !!r.data.shop,
        balance: bal && typeof bal.vords === 'number' ? { vords: bal.vords } : null,
        items: items.map((i) => ({ key: String(i.key), price: typeof i.price === 'number' ? i.price : null, owned: !!i.owned, ...(i.early === 'early' || i.early === 'soon' ? { early: i.early } : {}), ...(typeof i.basePrice === 'number' ? { basePrice: i.basePrice } : {}) })),
        equipped: (r.data.equipped ?? {}) as Record<string, string>,
      };
    },
    async cosmetics_buy({ key, bonus }) {
      const r = await api<{ error?: string; balance?: { vords?: number } | null; duplicate?: boolean }>('POST', 'cosmetics/buy', { item: key, ...withBonus(bonus) });
      if (r.status === 402) {
        const m = /нужно (\d+).*?на балансе (\d+)/.exec(err(r.data, ''));
        return { ok: false, code: 'short', message: err(r.data, 'Не хватает вордов.'), ...(m ? { need: Number(m[1]), have: Number(m[2]) } : {}) };
      }
      if (r.status === 401) return { ok: false, code: 'auth', message: 'Войди в аккаунт VORDA, чтобы покупать.' };
      if (r.status === 404) return { ok: false, code: /витрина/i.test(err(r.data, '')) ? 'closed' : 'unknown', message: err(r.data, 'Такой вещи нет на витрине.') };
      if (r.status === 400) return { ok: false, code: 'not_for_sale', message: err(r.data, 'Эту вещь не купить.') };
      if (r.status >= 300) return { ok: false, code: 'error', message: err(r.data, 'Покупка не прошла. Ворды не списаны.') };
      return { ok: true, duplicate: !!r.data.duplicate, balance: r.data.balance?.vords ?? null };
    },
    async cosmetics_wear({ slot, id }) {
      await api('PUT', 'cosmetics/equipped', { slot, item: id });
    },
    async wardrobe_save({ look, owned, skinPlus = null }) {
      // Команда ядра (BRIDGE 1.6): vorda-wardrobe.json и vorda-owned.json во все сборки с Nexus + образ в профиль;
      // при каждом запуске такой сборки ядро кладёт последний сохранённый. Ошибка формата приходит текстом.
      // skinPlus — отдельный файл config/vorda-skinplus.json (старые моды его не видят; null — удалить)
      return await call<{ written: number }>('wardrobe_sync', { wardrobe: look, owned, skinPlus });
    },
    async wardrobe_from_game() {
      // Команда ядра (08.12): из сборок с Nexus — что игрок надел в игре, если это новее выбора в Мастерской
      return await call<{ wardrobe: object; at: number } | null>('wardrobe_from_game', {});
    },
    async quests_board() {
      const buildOf = (b: unknown): Quest['build'] => {
        if (!b || typeof b !== 'object') return null;
        const x = b as Record<string, unknown>;
        return { name: String(x.name ?? ''), version: String(x.version ?? ''), minecraft: String(x.minecraft ?? ''), loader: String(x.loader ?? ''), size: Number(x.size ?? 0) };
      };
      const stageOf = (s: Record<string, unknown>): QuestStage => ({ title: String(s.title ?? ''), hint: String(s.hint ?? ''), goal: Number(s.goal ?? 1), value: Number(s.value ?? 0), done: !!s.done, current: !!s.current });
      const worldOf = (w: Record<string, unknown>): QuestWorld => ({ status: String(w.status ?? ''), pauseReason: typeof w.pauseReason === 'string' ? w.pauseReason : null, canRestart: !!w.canRestart });
      const r = await api<Record<string, unknown>>('GET', 'quests');
      const list = (Array.isArray(r.data?.quests) ? r.data.quests : Array.isArray(r.data) ? r.data : []) as Record<string, unknown>[];
      // поля каталога заданий (docs/quests/README.md) — передаём как есть, если сайт их отдал
      const tiers = ['common', 'rare', 'epic', 'legendary', 'mythic'];
      const solo = r.data?.solo && typeof r.data.solo === 'object' ? (r.data.solo as Quest['solo']) : null;
      return list.map((q): Quest => ({
        id: String(q.slot ?? q.id),
        // каталог пишет одну форму на все числа — «Победи 1 разорителей» → «Победи 1 разорителя» (logic/ruCount)
        title: countTitle(String(q.title ?? 'Задание')),
        progress: Number(q.progress ?? 0),
        goal: Number(q.goal ?? 1),
        reward: Number(q.reward ?? 0),
        claimed: !!q.claimed,
        tier: tiers.includes(String(q.tier ?? q.rarity)) ? (String(q.tier ?? q.rarity) as Quest['tier']) : undefined,
        text: typeof q.text === 'string' ? q.text : null,
        category: typeof q.category === 'string' ? q.category : null,
        pack: q.pack && typeof q.pack === 'object' ? { id: String((q.pack as Record<string, unknown>).id ?? ''), name: String((q.pack as Record<string, unknown>).name ?? '') } : null,
        rules: q.rules && typeof q.rules === 'object' ? (q.rules as Quest['rules']) : null,
        coop: !!q.coop,
        chain: q.chain && typeof q.chain === 'object' ? (q.chain as Quest['chain']) : null,
        challenge: !!q.challenge || q.slot === 5 || q.slot === 'challenge',
        unit: typeof q.unit === 'string' ? q.unit : null,
        show: typeof q.show === 'number' ? q.show : null,
        tierReward: typeof q.tierReward === 'number' ? q.tierReward : null,
        // недельный потолок вордов общий для всех заданий недели (аудит R2-5) — поле solo у каждого
        solo,
        // мир задания на ПК (docs/QUESTS-PLAN.md): слот для quest_start, режим мира и состояние мира
        kind: q.kind === 'world' || q.kind === 'social' ? q.kind : null,
        slot: typeof q.slot === 'number' ? q.slot : null,
        mode: typeof q.mode === 'string' ? q.mode : null,
        modeName: typeof q.modeName === 'string' ? q.modeName : null,
        modeText: typeof q.modeText === 'string' ? q.modeText : null,
        world: q.world && typeof q.world === 'object' ? worldOf(q.world as Record<string, unknown>) : null,
        build: buildOf(q.build),
        stages: Array.isArray(q.stages) ? (q.stages as Record<string, unknown>[]).slice(0, 8).map(stageOf) : null,
        prep: typeof q.prep === 'string' ? q.prep.slice(0, 300) : null,
        hint: typeof q.hint === 'string' ? q.hint.slice(0, 300) : null,
        starter: Array.isArray(q.starter) ? (q.starter as Record<string, unknown>[]).slice(0, 8).map((x) => ({ item: String(x.item ?? ''), count: Number(x.count ?? 1) })) : null,
      }));
    },
    async quest_claim({ id }) {
      const r = await api<{ reward?: number; capped?: boolean; duplicate?: boolean; error?: string }>('POST', 'quests/claim', { slot: id });
      if (r.status >= 300) return { ok: false, message: err(r.data, 'Награда не получена.') };
      return { ok: true, reward: Number(r.data.reward ?? 0), capped: !!r.data.capped };
    },
    // Испытания VORDA на серверах VORDA: пока у сайта нет ключа сервера испытаний — enabled:false
    async challenges_list() {
      const r = await api<Record<string, unknown>>('GET', 'challenges');
      // формат сайта (rewardThisWeek — запись о выплате, best — число) → формат интерфейса (challengeBoard.ts)
      return challengeBoard(r.status < 300 ? r.data : {});
    },
    async challenge_ticket({ challengeId }) {
      const r = await api<{ ticket: string; attemptId: string; expiresAt: string; server: string; error?: string }>('POST', 'challenges/ticket', { challengeId });
      if (r.status >= 300) throw new Error(err(r.data, 'Испытание сейчас недоступно.'));
      return r.data;
    },
    async challenge_start({ challengeId }) {
      try {
        return await call<S.ChallengeRunState>('challenge_start', { id: challengeId });
      } catch (e) {
        // ядро без challenge_start (до BRIDGE с испытаниями) — понятный отказ, а не «unknown command»
        if (/not found|unknown command/i.test(String(e))) throw new Error('Испытания заработают со следующим обновлением лаунчера.');
        throw e;
      }
    },
    challenge_current: () => call<S.ChallengeRunState | null>('challenge_current').catch(() => null),
    // «Играть задание» (docs/QUESTS-PLAN.md): мир от сайта → сервер заданий на 127.0.0.1 → игра на него; ход — vorda:quest
    async quest_start({ slot, fresh, eula }) {
      try {
        return await call<QuestRun>('quest_start', { slot, fresh: fresh ?? null, eula: eula ?? null });
      } catch (e) {
        if (/not found|unknown command/i.test(String(e))) throw new Error('Миры заданий заработают со следующим обновлением лаунчера.');
        throw e;
      }
    },
    quest_current: () => call<QuestRun | null>('quest_current').catch(() => null),
    async challenge_leaderboard({ id, week }) {
      const q = `challenges/leaderboard?id=${encodeURIComponent(id)}${week ? `&week=${encodeURIComponent(week)}` : ''}`;
      const r = await api<{ top?: []; me?: null }>('GET', q);
      return { top: r.status < 300 ? (r.data.top ?? []) : [], me: r.status < 300 ? (r.data.me ?? null) : null };
    },
    async profile_full({ id }) {
      const route = id ? `profile/${encodeURIComponent(id)}` : 'profile';
      const r = await api<Record<string, unknown>>('GET', route);
      if (r.status >= 300) throw err(r.data, 'Профиль не загрузился.');
      const d = r.data;
      const u = (d.user ?? {}) as Record<string, unknown>;
      const prof = (d.profile ?? {}) as Record<string, unknown>;
      const pass = (d.passport ?? null) as Record<string, unknown> | null;
      const streak = (d.streak ?? {}) as Record<string, unknown>;
      const plus = id ? null : await api<Record<string, unknown>>('GET', 'hosting/plan').catch(() => null);
      const full: ProfileFullOut = {
        self: !!d.self,
        id: String(u.id ?? ''),
        nick: String(u.nickname ?? 'Игрок'),
        avatar: avatarId(u.avatar),
        avatarUrl: siteUrl(d.avatarUrl),
        bannerUrl: siteUrl(d.bannerUrl),
        badges: ((Array.isArray(d.badges) ? d.badges : []) as Record<string, unknown>[])
          .filter((b) => typeof b?.id === 'string' && /^[a-z]{2,20}$/.test(b.id as string))
          .slice(0, 30)
          .map((b) => ({ id: b.id as string, ...(typeof b.tier === 'number' ? { tier: b.tier } : {}), ...(typeof b.rarity === 'string' ? { rarity: b.rarity } : {}), at: typeof b.at === 'string' ? b.at : null })),
        showcase: (Array.isArray(d.showcase) ? d.showcase : []).filter((x): x is string => typeof x === 'string' && /^[a-z0-9]{2,20}$/.test(x)).slice(0, 5),
        ...(Array.isArray(d.progress)
          ? {
              progress: (d.progress as Record<string, unknown>[])
                .filter((x) => typeof x?.id === 'string')
                .slice(0, 40)
                .map((x) => ({ id: x.id as string, rarity: typeof x.rarity === 'string' ? x.rarity : undefined, kind: typeof x.kind === 'string' ? x.kind : undefined, have: typeof x.have === 'number' ? x.have : undefined, need: typeof x.need === 'number' ? x.need : undefined, closed: x.closed === true })),
            }
          : {}),
        joinedAt: ts(u.created_at ?? u.createdAt),
        about: typeof prof.about === 'string' ? prof.about : '',
        nickColor: typeof prof.nickColor === 'string' ? prof.nickColor : null,
        plus: plusOf(plus?.data?.plus),
        streak: { days: Number(streak.days ?? 0), best: Number(streak.best ?? 0) },
        achievements: [],
        playtime: ((Array.isArray(d.playtime) ? d.playtime : []) as Record<string, unknown>[]).map((p) => ({ packId: String(p.pack_id ?? p.packId), packName: String(p.pack_name ?? p.packName ?? 'Сборка'), seconds: Number(p.seconds ?? 0), lastAt: ts(p.updated_at ?? p.updatedAt) })),
        friends: ((Array.isArray(d.friends) ? d.friends : []) as Record<string, unknown>[]).map((f) => ({ id: String(f.id), nick: String(f.nickname ?? 'Игрок'), avatar: avatarId(f.avatar), avatarUrl: siteUrl(f.avatarUrl) })),
        passport: pass ? { hours: Number(pass.hours ?? 0), km: Number(pass.km ?? 0), mined: Number(pass.mined ?? 0), mobKills: Number(pass.mobKills ?? 0), deaths: Number(pass.deaths ?? 0), bosses: Object.entries((pass.bosses ?? {}) as Record<string, unknown>).filter(([, x]) => !!x).map(([k]) => k) } : null,
        banned: d.banned ? String((d.banned as { line?: string }).line ?? 'Заблокирован') : null,
      };
      // сайт без значков (до выкладки profile-badges) — показать видимые из профиля, по тем же правилам (profile/badgeRules)
      if (!Array.isArray(d.badges)) full.badges = provisionalBadges(full);
      return full;
    },
    async profile_update({ about }) {
      // PUT profile заменяет весь профиль — сначала читаем текущий, меняем только «о себе».
      const cur = await api<{ profile?: Record<string, unknown> }>('GET', 'profile');
      const r = await api<{ error?: string }>('PUT', 'profile', { ...(cur.data?.profile ?? {}), about });
      return r.status < 300 ? { ok: true } : { ok: false, message: err(r.data, 'Не сохранилось.') };
    },
    async profile_avatar_upload({ image }) {
      const r = await api<{ avatarUrl?: string; error?: string }>('PUT', 'profile/avatar', { image });
      if (r.status === 404 || r.status === 405) return { ok: false, message: 'Свой аватар появится после обновления сайта VORDA.' };
      if (r.status >= 300) return { ok: false, message: err(r.data, 'Аватар не загрузился. Попробуй ещё раз.') };
      const url = siteUrl(r.data.avatarUrl);
      return url ? { ok: true, url } : { ok: false, message: 'Сайт вернул странный ответ. Попробуй ещё раз.' };
    },
    async profile_avatar_remove() {
      await api('DELETE', 'profile/avatar', {});
    },
    async profile_banner_upload({ image }) {
      const r = await api<{ bannerUrl?: string; error?: string }>('PUT', 'profile/banner', { image });
      // Сайт без маршрута баннера (до выкладки 0080) отвечает 404/405 или сразу 413 и рвёт соединение — ядро видит это как
      // «недоступен» (503). Если сам сайт при этом отвечает — честно: заработает после обновления сайта.
      if ([404, 405, 413, 503].includes(r.status)) {
        const alive = r.status !== 503 || (await api('GET', 'session').then((s) => s.status < 500).catch(() => false));
        if (alive) return { ok: false, message: 'Свой баннер заработает после обновления сайта VORDA.' };
      }
      if (r.status >= 300) return { ok: false, message: err(r.data, 'Баннер не загрузился. Попробуй ещё раз.') };
      const url = siteUrl(r.data.bannerUrl);
      return url ? { ok: true, url } : { ok: false, message: 'Сайт вернул странный ответ. Попробуй ещё раз.' };
    },
    async profile_public_get() {
      const r = await api<{ visible?: boolean }>('GET', 'profile/public').catch(() => null);
      return r && r.status < 300 && typeof r.data?.visible === 'boolean' ? { visible: r.data.visible } : null;
    },
    async profile_public_set({ visible }) {
      const r = await api<{ error?: string }>('PUT', 'profile/public', { visible });
      if (r.status === 404 || r.status === 405) return { ok: false, message: 'Публичный профиль заработает после обновления сайта VORDA.' };
      return r.status < 300 ? { ok: true } : { ok: false, message: err(r.data, 'Не сохранилось.') };
    },
    async profile_badges_showcase({ showcase }) {
      const r = await api<{ error?: string }>('PUT', 'profile/badges', { showcase });
      if (r.status === 404 || r.status === 405) return { ok: false, message: 'Витрина значков появится после обновления сайта VORDA.' };
      return r.status < 300 ? { ok: true } : { ok: false, message: err(r.data, 'Не сохранилось.') };
    },
    async profile_banner_remove() {
      await api('DELETE', 'profile/banner', {});
    },
    async streak_get() {
      const r = await api<Record<string, unknown>>('GET', 'streak');
      const d = r.status < 300 ? r.data : {};
      return { days: Number(d.days ?? 0), best: Number(d.best ?? 0), logs: Number(d.logs ?? 0), lastDay: typeof d.lastDay === 'string' ? d.lastDay : null, today: !!d.today };
    },
    async streak_wood({ userId }) {
      const r = await api<{ error?: string }>('POST', 'streak/wood', { userId });
      return r.status < 300 ? { ok: true, message: 'Полено у друга в костре — пропуск дня ему не страшен.' } : { ok: false, message: err(r.data, 'Не получилось подкинуть дров.') };
    },
    async profile_nick_color({ color }) {
      const r = await api<{ error?: string }>('PUT', 'profile/nick-color', { color });
      return r.status < 300 ? { ok: true } : { ok: false, message: err(r.data, 'Цвет не сохранился.') };
    },
    async referrals_get() {
      const r = await api<Record<string, unknown>>('GET', 'referrals').catch(() => null);
      return r && r.status < 300 && r.data ? referralsOf(r.data) : null;
    },
    async referral_apply({ code, via }) {
      const r = await api<{ error?: string; kind?: string; view?: Record<string, unknown> }>('POST', 'referrals', { code: code.trim(), ...(via && via !== 'code' ? { via } : {}) });
      if (r.status >= 300) return { ok: false, message: err(r.data, 'Код не подошёл.') };
      if (r.data.kind === 'blogger') return { ok: true, message: 'Код автора принят — подарок от него уже в лаунчере.' };
      const start = r.data.view ? referralsOf(r.data.view).share?.start : undefined;
      return { ok: true, message: start ? `Код принят — +${start} бонусных вордов уже на балансе.` : 'Код принят — подарок от друга уже на балансе.' };
    },
    async creators_get() {
      const r = await api<Record<string, unknown>>('GET', 'creators').catch(() => null);
      return r && r.status < 300 ? creatorOf(r.data) : null;
    },
    async creator_apply({ channels, about }) {
      return creatorReply(await api('POST', 'creators', { channels, about }), 'Заявка не ушла.');
    },
    async creator_video_add({ url }) {
      return creatorReply(await api('POST', 'creators/videos', { url: url.trim() }), 'Ролик не добавился.');
    },
    async creator_video_remove({ id }) {
      return creatorReply(await api('DELETE', `creators/videos/${encodeURIComponent(id)}`, {}), 'Ролик не убрался.');
    },
    async creator_payout({ amount, method }) {
      return creatorReply(await api('POST', 'creators/payouts', { amount, method }), 'Заявка на выплату не ушла.');
    },
    async creator_payout_cancel({ id }) {
      return creatorReply(await api('DELETE', `creators/payouts/${encodeURIComponent(id)}`, {}), 'Заявку не отменить.');
    },
  };
}
