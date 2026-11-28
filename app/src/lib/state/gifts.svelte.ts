// «Подарки другу»: что подставить при открытии окна (друга со страницы друзей, вещь из Мастерской).
import { ui } from './ui.svelte';

class GiftState {
  friendId = $state<string | null>(null);
  item = $state<string | null>(null);
  /** открыть окно подарка; friendId/item — подставить заранее */
  open(opts: { friendId?: string | null; item?: string | null } = {}) {
    this.friendId = opts.friendId ?? null;
    this.item = opts.item ?? null;
    ui.open('gifts');
  }
}
export const gift = new GiftState();
