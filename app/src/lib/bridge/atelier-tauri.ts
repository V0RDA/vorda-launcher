// Адаптер «Ателье игроков» к сайту через vorda_api (белый список ядра: account.rs, маршруты atelier/*).
// Ответы — site/lib/atelier.mjs. Отказы сайта (лимит, название, копия) приходят текстом и показываются как есть.
import { withBonus } from './shop-tauri';
import { ATELIER_DEFAULTS, type AtelierCommands, type AtelierMine, type AtelierRules } from './atelier';

type Api = <R>(method: 'GET' | 'POST' | 'PUT' | 'DELETE', route: string, body?: object) => Promise<{ status: number; data: R }>;
type Handlers = { [K in keyof AtelierCommands]: (a: AtelierCommands[K][0]) => Promise<AtelierCommands[K][1]> };

const err = (d: unknown, fallback: string) => (d && typeof d === 'object' && typeof (d as { error?: unknown }).error === 'string' ? (d as { error: string }).error : fallback);
/** Ответ сайта или ошибка с его текстом. */
async function must<R>(p: Promise<{ status: number; data: R }>, fallback: string): Promise<R> {
  const r = await p;
  if (r.status === 401) throw new Error('Войди в аккаунт VORDA, чтобы открыть Ателье.');
  if (r.status >= 300) throw new Error(err(r.data, fallback));
  return r.data;
}
const mineOf = (d: Partial<AtelierMine>): AtelierMine => ({ items: Array.isArray(d.items) ? d.items : [], earnedWeek: Number(d.earnedWeek) || 0, left: d.left ?? { pending: 0, today: 0 } });

export function atelierTauri(api: Api): Handlers {
  return {
    async atelier_rules() {
      const r = await api<AtelierRules>('GET', 'atelier/rules').catch(() => null);
      // сайт старше 06.12 не знает price (тогда цены были списком) — границы берём свои, сайт всё равно проверит
      return r && r.status < 300 && Array.isArray(r.data?.prices) ? { ...ATELIER_DEFAULTS, ...r.data, price: r.data.price ?? ATELIER_DEFAULTS.price } : ATELIER_DEFAULTS;
    },
    async atelier_feed({ sort, kind = '', offset = 0 }) {
      const qs = `?sort=${sort}${kind ? '&kind=' + kind : ''}${offset ? '&offset=' + Math.max(0, Math.floor(offset)) : ''}`;
      const d = await must(api<{ items?: AtelierCommands['atelier_feed'][1]['items']; next?: number | null }>('GET', 'atelier' + qs), 'Лента Ателье не загрузилась.');
      return { items: Array.isArray(d.items) ? d.items : [], next: typeof d.next === 'number' ? d.next : null };
    },
    async atelier_mine() {
      return mineOf(await must(api<Partial<AtelierMine>>('GET', 'atelier/mine'), 'Не удалось загрузить твои работы.'));
    },
    async atelier_owned() {
      const r = await api<{ items?: AtelierCommands['atelier_owned'][1] }>('GET', 'atelier/owned').catch(() => null);
      return r && r.status < 300 && Array.isArray(r.data?.items) ? r.data.items : [];
    },
    async atelier_submit({ kind, name, price, pixels }) {
      return mineOf(await must(api<Partial<AtelierMine>>('POST', 'atelier', { kind, name, price, pixels }), 'Работа не отправилась. Попробуй ещё раз.'));
    },
    async atelier_buy({ id, bonus }) {
      const r = await api<{ error?: string; balance?: { vords?: number } | null; duplicate?: boolean }>('POST', `atelier/${id}/buy`, withBonus(bonus));
      if (r.status === 401) return { ok: false, code: 'auth', message: 'Войди в аккаунт VORDA, чтобы покупать.' };
      if (r.status === 402) return { ok: false, code: 'short', message: err(r.data, 'Не хватает вордов.') };
      if (r.status === 409) return { ok: false, code: 'own', message: err(r.data, 'Это твоя работа.') };
      if (r.status === 404) return { ok: false, code: /баланс/i.test(err(r.data, '')) ? 'closed' : 'unknown', message: err(r.data, 'Эта работа больше не продаётся.') };
      if (r.status >= 300) return { ok: false, code: 'error', message: err(r.data, 'Покупка не прошла. Ворды не списаны.') };
      return { ok: true, duplicate: !!r.data.duplicate, balance: r.data.balance?.vords ?? null };
    },
    async atelier_like({ id, on }) {
      return must(api<{ liked: boolean; likes: number }>('POST', `atelier/${id}/like`, { on }), 'Лайк не поставился.');
    },
    async atelier_withdraw({ id }) {
      return mineOf(await must(api<Partial<AtelierMine>>('POST', `atelier/${id}/withdraw`, {}), 'Не получилось.'));
    },
  };
}
