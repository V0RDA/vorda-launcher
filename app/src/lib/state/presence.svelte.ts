// Статус для друзей: лаунчер сам шлёт POST presence (ядро его не отправляет). Занятие — по разделу и игре,
// linkGuests — кого пускает открытый мир (link_state().state.guests). Повтор раз в 2 минуты, чтобы статус не протух.
import { call } from '../bridge';
import { activityFor, shouldSend, type PresenceBody, type PresenceWorld } from '../logic/presence';
import { app } from './app.svelte';
import { router } from './router.svelte';

class PresenceState {
  /** Кого пускает открытый мир; null — мир не открыт или не знаем */
  linkGuests = $state<'any' | 'licensed' | null>(null);
  /** Открытый мир (после «Открыть мир друзьям»); сбрасывается, когда игра закрыта */
  world = $state.raw<PresenceWorld | null>(null);
  #last: { body: PresenceBody; at: number } | null = null;
  #timer: ReturnType<typeof setInterval> | null = null;

  /** Вызывать из $effect: читает раздел, игру и linkGuests, шлёт при изменении */
  sync() {
    if (!app.account) return;
    const playing = app.game.state === 'running';
    const route = router.route as { name: (typeof router.route)['name']; tab?: string };
    if (!playing && this.world) this.world = null;
    // мир шлём при каждой отправке: сайт держит его, пока приходит продление (раз в 2 мин, иначе через 10 мин — «не в мире»)
    const body: PresenceBody = { activity: activityFor(route, playing), linkGuests: playing ? this.linkGuests : null, world: playing ? this.world : null };
    this.#send(body);
    this.#timer ??= setInterval(() => this.#last && this.#send(this.#last.body), 30_000);
  }

  #send(body: PresenceBody) {
    const now = Date.now();
    if (!shouldSend(this.#last, body, now)) return;
    this.#last = { body, at: now };
    void call('presence_set', body).catch(() => {});
  }

  stop() {
    if (this.#timer) clearInterval(this.#timer);
    this.#timer = null;
    this.#last = null;
  }
}

export const presence = new PresenceState();
