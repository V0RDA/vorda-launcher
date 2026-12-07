// «Приведи друга» (07.12): код друга, пришедший сам — из ссылки vorda://ref/<код> или от установщика (pending-ref.json).
// Применяем его один раз после входа (via: install) и показываем, что дальше. Ошибки «код уже применён» / «срок
// прошёл» не шумят: человек мог ввести код руками раньше или это давний аккаунт.
import { call } from '../bridge';
import { toasts } from './toasts.svelte';
import { ui } from './ui.svelte';

const QUIET = /уже|прош|истёк|истек|свой|own/i;

class ReferralState {
  #tried = new Set<string>();

  /** fromLink — человек сам нажал «Открыть VORDA» на странице друга: панель откроется в любом случае. */
  async applyRemembered(raw: string, fromLink = false) {
    const code = raw.trim().toUpperCase();
    if (!/^[A-Z0-9]{3,16}$/.test(code) || this.#tried.has(code)) return;
    this.#tried.add(code);
    const r = await call('referral_apply', { code, via: 'install' }).catch(() => null);
    const open = () => {
      ui.giftTab = 'friends';
      if (ui.overlay !== 'referral') ui.open('referral');
    };
    if (!r) return fromLink ? open() : undefined;
    if (r.ok) {
      toasts.show({ title: 'Код друга принят', text: r.message ?? 'Награда придёт, когда немного поиграешь.', icon: 'gift' });
      open();
      return;
    }
    if (!QUIET.test(r.message)) toasts.show({ title: 'Код друга не подошёл', text: r.message, icon: 'gift' });
    if (fromLink) open();
  }
}

export const referral = new ReferralState();
