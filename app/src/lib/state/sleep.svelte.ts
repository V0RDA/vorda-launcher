// Режим сна (ТЗ §2). Один таймер вместо опроса; ввод только сдвигает отметку времени.
// Подписчики (сцена, частицы, часы, музыка) смотрят на sleep.asleep и сами останавливаются.
import { nextCheckIn, sleepReason, type SleepReason } from '../logic/sleep';
import { audio } from '../sound/audio';
import { call } from '../bridge';

class SleepState {
  reason = $state<SleepReason>(null);
  asleep = $derived(this.reason !== null);
  enabled = true;
  gameRunning = false;
  /** L14: игрок вышел из сна, пока Minecraft открыт: лаунчер работает, игра идёт. Сбрасывается с концом игры. */
  gameAwake = $state(false);
  #last = performance.now();
  #timer: ReturnType<typeof setTimeout> | null = null;
  #started = false;
  #graceUntil = 0;

  start() {
    if (this.#started) return;
    this.#started = true;
    const input = () => this.poke();
    const opts = { passive: true, capture: true } as const;
    for (const ev of ['pointermove', 'pointerdown', 'keydown', 'wheel', 'touchstart'] as const) window.addEventListener(ev, input, opts);
    // Фокус окна (а не элементов внутри — их фокус двигает сам интерфейс)
    window.addEventListener('focus', input);
    document.addEventListener('visibilitychange', () => this.evaluate());
    this.evaluate();
  }

  poke() {
    if (performance.now() < this.#graceUntil) return;
    this.#last = performance.now();
    if (this.reason === 'idle') this.evaluate();
    else if (!this.#timer && !this.reason) this.#schedule();
  }

  /** «Уснуть сейчас» из Центра управления: проснётся от любого ввода. */
  now() {
    if (this.#timer) clearTimeout(this.#timer);
    this.#timer = null;
    // клик по кнопке и закрытие панели не должны сразу разбудить
    this.#graceUntil = performance.now() + 700;
    setTimeout(() => this.#apply('idle'), 250);
  }

  setGame(running: boolean) {
    // новый запуск или конец игры — снова «спим, пока играешь»
    if (running !== this.gameRunning) this.gameAwake = false;
    this.gameRunning = running;
    this.evaluate();
  }
  /** «Вернуться в лаунчер»: выйти из сна, не закрывая игру. */
  wakeFromGame() {
    this.gameAwake = true;
    this.#last = performance.now();
    this.evaluate();
  }
  /** «Экран игры»: снова уснуть, пока идёт игра. */
  backToGame() {
    this.gameAwake = false;
    this.evaluate();
  }
  setEnabled(v: boolean) {
    if (v === this.enabled) return;
    this.enabled = v;
    this.#last = performance.now();
    this.evaluate();
  }

  evaluate() {
    const input = { enabled: this.enabled, hidden: document.hidden, gameRunning: this.gameRunning, gameAwake: this.gameAwake, lastInput: this.#last, now: performance.now() };
    const r = sleepReason(input);
    if (r !== this.reason) this.#apply(r);
    if (this.#timer) clearTimeout(this.#timer);
    this.#timer = null;
    const next = nextCheckIn(input);
    if (next !== null && !r) this.#timer = setTimeout(() => ((this.#timer = null), this.evaluate()), next);
  }

  #schedule() {
    const next = nextCheckIn({ enabled: this.enabled, hidden: document.hidden, gameRunning: this.gameRunning, gameAwake: this.gameAwake, lastInput: this.#last, now: performance.now() });
    if (next !== null) this.#timer = setTimeout(() => ((this.#timer = null), this.evaluate()), next);
  }

  #apply(r: SleepReason) {
    const was = this.reason;
    this.reason = r;
    const root = document.documentElement;
    if (r) {
      root.classList.add('sleeping');
      audio.setAsleep(true);
    } else {
      root.classList.remove('sleeping');
      audio.setAsleep(false);
      if (was === 'idle') audio.play('wake');
    }
    // Rust: при скрытом окне TrySuspend освобождает память WebView
    void call('set_sleep', { sleeping: r !== null }).catch(() => {});
  }
}

export const sleep = new SleepState();
