// Монетизация: адаптер к сайту через vorda_api (белый список ядра — src-tauri/src/account.rs route_allowed).
import type * as M from './monetize';

type Api = <R>(method: 'GET' | 'POST' | 'PUT' | 'DELETE', route: string, body?: object) => Promise<{ status: number; data: R }>;
type Handlers = { [K in keyof M.MonetizeCommands]: (a: M.MonetizeCommands[K][0]) => Promise<M.MonetizeCommands[K][1]> };

const err = (d: unknown, fallback: string) => (d && typeof d === 'object' && typeof (d as { error?: unknown }).error === 'string' ? (d as { error: string }).error : fallback);
/** Выбор окна подтверждения (lib/pay): сколько бонусных вордов списать; без выбора поле не шлём — сайт берёт максимум. */
const withBonus = (bonus: number | undefined) => (typeof bonus === 'number' && Number.isFinite(bonus) ? { bonus: Math.max(0, Math.floor(bonus)) } : {});
const codeOf = (d: unknown) => (d && typeof d === 'object' && typeof (d as { code?: unknown }).code === 'string' ? (d as { code: string }).code : '');

function passFail(status: number, data: unknown): { ok: false; code: 'auth' | 'plus' | 'level' | 'closed' | 'error'; message: string } {
  const code = status === 401 ? 'auth' : status === 402 ? 'plus' : status === 409 && /уровень/i.test(err(data, '')) ? 'level' : status === 409 || status === 410 ? 'closed' : 'error';
  return { ok: false, code, message: err(data, 'Не получилось забрать награду. Попробуй ещё раз.') };
}

export function monetizeTauri(api: Api): Handlers {
  return {
    async perks_get() {
      const r = await api<M.Perks>('GET', 'perks').catch(() => null);
      return r && r.status === 200 ? r.data : null;
    },
    async plus_monthly_claim() {
      const r = await api<{ name?: string }>('POST', 'perks/monthly', {});
      return r.status === 200 ? { ok: true, name: String(r.data.name ?? '') } : { ok: false, message: err(r.data, 'Не получилось забрать вещь месяца.') };
    },
    async plus_style_get() {
      const r = await api<M.PlusStyle>('GET', 'profile/plus-style').catch(() => null);
      return r && r.status === 200 && Array.isArray(r.data?.frames) ? r.data : null;
    },
    async plus_style_set(a) {
      const r = await api('PUT', 'profile/plus-style', a);
      return r.status === 200 ? { ok: true } : { ok: false, message: err(r.data, 'Не сохранилось.') };
    },
    async pass_get() {
      const r = await api<M.PassView>('GET', 'pass').catch(() => null);
      return r && r.status === 200 && Array.isArray(r.data?.tiers) ? r.data : null;
    },
    async pass_claim({ level, track }) {
      const r = await api<M.PassClaimed>('POST', 'pass/claim', { level, track });
      return r.status === 200 ? { ok: true, data: r.data } : passFail(r.status, r.data);
    },
    async pass_claim_all() {
      const r = await api<{ claimed: M.PassClaimed[] }>('POST', 'pass/claim-all', {});
      return r.status === 200 ? { ok: true, data: { claimed: Array.isArray(r.data?.claimed) ? r.data.claimed : [] } } : passFail(r.status, r.data);
    },
    async bundles_get() {
      const r = await api<M.Bundles>('GET', 'bundles').catch(() => null);
      return r && r.status === 200 && Array.isArray(r.data?.items) ? r.data : { shop: false, discount: 0, items: [] };
    },
    async bundle_buy({ id, bonus }) {
      const r = await api<{ items?: string[] }>('POST', 'bundles/buy', { id, ...withBonus(bonus) });
      if (r.status === 200 || r.status === 201) return { ok: true, items: r.data.items ?? [] };
      const code = r.status === 402 ? 'short' : r.status === 409 ? 'complete' : r.status === 404 ? 'closed' : 'error';
      return { ok: false, code, message: err(r.data, 'Покупка не прошла. Ворды не списаны.') };
    },
    async gifts_get() {
      const r = await api<M.GiftJournal>('GET', 'gifts').catch(() => null);
      return r && r.status === 200 && r.data?.limits ? r.data : null;
    },
    async gift_send(a) {
      const body = { to: a.to, requestId: a.requestId, ...(a.item ? { item: a.item } : a.plusDays ? { plusDays: a.plusDays } : { vords: a.vords }), ...(a.note ? { note: a.note } : {}), ...(a.item ? withBonus(a.bonus) : {}) };
      const r = await api<{ gift?: M.Gift | null; duplicate?: boolean }>('POST', 'gifts', body);
      if (r.status === 200 || r.status === 201) return { ok: true, gift: r.data.gift ?? null, duplicate: !!r.data.duplicate };
      return { ok: false, code: codeOf(r.data) || String(r.status), message: err(r.data, 'Подарок не отправился. Ворды не списаны.') };
    },
    async refund_request({ purchase, reason }) {
      const r = await api<{ number?: string }>('POST', 'support/refund', { purchase, ...(reason ? { reason } : {}) });
      if (r.status === 201 && r.data.number) return { ok: true, number: r.data.number };
      return { ok: false, message: err(r.data, 'Обращение не создалось. Напиши в поддержку сам — номер покупки в истории.') };
    },
  };
}
