// Ворды и VORDA+ для всего лаунчера: шапка, Мастерская, профиль берут баланс отсюда.
// Пополнение: сайт создаёт платёж → ядро открывает страницу оплаты в браузере → лаунчер опрашивает статус.
// Платёжные данные лаунчер не видит и не хранит.
import { call, on, type PaymentStatus, type PayMethod, type Wallet } from '../bridge';
import { payWay, pollDelay } from '../workshop/pay';
import { DEFAULT_PRICES } from '../bridge/shop-tauri';

/** off — оплата на сайте выключена или нет ключей платёжки: честная заглушка, ничего не списано */
export type PayPhase = 'idle' | 'creating' | 'waiting' | 'paid' | 'failed' | 'timeout' | 'off';

class WalletStore {
  data = $state<Wallet | null>(null);
  loading = $state(false);
  error = $state<string | null>(null);
  pay = $state<{ phase: PayPhase; id: string | null; url: string | null; amount: number; bonus: number; message: string | null }>({ phase: 'idle', id: null, url: null, amount: 0, bonus: 0, message: null });
  #timer: ReturnType<typeof setTimeout> | null = null;
  /** Выбранный способ: «Карта или СБП» (Getplatinum, игрок выбирает на их форме) или криптовалюта (Platega, если включена на сайте) */
  method = $state<PayMethod>('card');
  get cryptoOn() {
    return this.data?.prices.methods?.crypto === true;
  }
  /** Способ, который реально уйдёт на сайт: карта/СБП → card, выключенная крипта заменяется картой */
  get way(): PayMethod {
    return payWay(this.method, this.data?.prices.methods);
  }
  /** Был платёж в этой сессии: при возврате в окно перечитать баланс (Platega иногда подтверждает после отмены) */
  #watch = false;
  #lastFocus = 0;

  constructor() {
    if (typeof window === 'undefined') return;
    window.addEventListener('focus', () => {
      if (!this.#watch || Date.now() - this.#lastFocus < 15_000) return;
      this.#lastFocus = Date.now();
      void this.refresh();
    });
  }

  get balance() {
    return this.data?.balance ?? 0;
  }
  get plus() {
    return this.data?.plus.active ?? false;
  }
  get prices() {
    return this.data?.prices ?? DEFAULT_PRICES;
  }

  #listening = false;
  /** Баланс в шапке живой: событие ядра vorda:wallet и перечитывание после выхода из игры (награды за задания) */
  #listen() {
    if (this.#listening) return;
    this.#listening = true;
    // Баланс — только из wallet_get (тот же расчёт, что у окна «Пополнить»): событие ядра лишь сигнал «перечитай».
    // Раньше брали число из события, а ядро присылало копейки: после «Оплатить» шапка показывала ×100 ещё до оплаты,
    // а при повторном открытии «Пополнить» баланс «откатывался» (баг владельца 27.11, п. 8).
    void on('wallet', () => void this.refresh());
    let playing = false;
    void on('game-state', (g) => {
      const now = g.state === 'running';
      if (playing && !now) setTimeout(() => void this.refresh(), 1500); // сайт успевает засчитать задания
      playing = now;
    });
  }

  async refresh() {
    this.#listen();
    this.loading = true;
    try {
      this.data = await call('wallet_get');
      this.error = null;
    } catch (e) {
      this.error = e instanceof Error ? e.message : String(e);
    } finally {
      this.loading = false;
    }
    return this.data;
  }

  /** Локально поправить баланс после покупки (сайт вернул новый). */
  setBalance(v: number | null) {
    if (typeof v !== 'number' || !Number.isFinite(v) || v < 0 || !this.data) return;
    this.data = { ...this.data, balance: v };
  }

  async topup(amount: number, purpose?: { plusMonths: number }) {
    this.stop();
    this.#watch = true;
    this.pay = { phase: 'creating', id: null, url: null, amount, bonus: 0, message: null };
    const method: PayMethod = this.way;
    const r = await call('wallet_topup', { amount, method, ...(purpose ? { purpose: 'plus' as const, months: purpose.plusMonths } : {}) }).catch((e) => ({ ok: false as const, code: 'error' as const, message: String(e instanceof Error ? e.message : e) }));
    if (!r.ok) {
      this.pay = { ...this.pay, phase: r.code === 'disabled' ? 'off' : 'failed', message: r.message };
      return;
    }
    this.pay = { phase: r.status === 'succeeded' ? 'paid' : 'waiting', id: r.paymentId, url: r.url, amount: r.amount, bonus: r.bonus, message: null };
    if (r.status === 'succeeded') void this.refresh();
    else this.#poll(r.paymentId, Date.now());
  }

  /** Открыть страницу оплаты ещё раз (закрыл вкладку браузера). */
  reopen() {
    if (this.pay.url) void call('open_url', { url: this.pay.url });
  }

  #poll(id: string, started: number) {
    const delay = pollDelay(Date.now() - started);
    if (delay === null) {
      this.pay = { ...this.pay, phase: 'timeout' };
      return;
    }
    this.#timer = setTimeout(async () => {
      if (this.pay.id !== id) return;
      const s: PaymentStatus | null = await call('payment_status', { id }).catch(() => null);
      if (this.pay.id !== id) return;
      if (s?.status === 'succeeded') {
        this.pay = { ...this.pay, phase: 'paid' };
        await this.refresh();
      } else if (s && (s.status === 'failed' || s.status === 'canceled' || s.status === 'mismatch' || s.status === 'refunded')) {
        this.pay = { ...this.pay, phase: 'failed', message: s.status === 'canceled' ? 'Платёж отменён — деньги не списаны.' : s.status === 'refunded' ? 'Платёж возвращён на карту — ворды не начислены.' : s.status === 'mismatch' ? 'Сумма платежа не сошлась — ворды не начислены. Напиши в поддержку VORDA, разберёмся.' : (s.failure ?? 'Банк отклонил платёж. Деньги не списаны.') };
      } else this.#poll(id, started);
    }, delay);
  }

  stop() {
    if (this.#timer) clearTimeout(this.#timer);
    this.#timer = null;
  }
  reset() {
    this.stop();
    this.pay = { phase: 'idle', id: null, url: null, amount: 0, bonus: 0, message: null };
  }
}

export const wallet = new WalletStore();
