// Общий механизм закрытия всплывающих элементов (меню «⋯», выпадающие списки, модальные окна).
// Чистая логика без Svelte и DOM-глобалов — проверяется тестом; подключение — lib/actions/layer.ts.
//
// Правила:
// - popup (меню, выпадающий список) закрывается нажатием вне себя (pointerdown). Нажатие по кнопке-открывателю
//   его не трогает — кнопка сама переключит состояние, поэтому повторный клик закрывает, а не открывает заново;
// - одновременно открыт только один popup: открытие нового (или модального окна) закрывает прежний;
// - Esc закрывает верхний слой (popup или модальное окно, если оно разрешает) и возвращает фокус открывателю;
// - смена раздела и сворачивание окна закрывают все popup; модальные окна закрываются сами (по подложке/кнопкам).

export interface Box {
  contains(node: unknown): boolean;
}

export interface Layer {
  /** Сам всплывающий элемент */
  el: Box | null;
  /** Кнопка, которая его открыла: нажатие по ней не считается «вне» */
  opener?: Box | null;
  close: () => void;
  /** Модальное окно: вне себя по pointerdown не закрывается (у него своя подложка) */
  modal?: boolean;
  /** Можно ли закрыть сейчас (нет несохранённого ввода, ничего не применяется) */
  canDismiss?: () => boolean;
}

export class Layers {
  stack: Layer[] = [];

  /** Новый слой: прежние popup закрываются — одновременно открыт только один */
  add(l: Layer) {
    this.closePopups(l);
    if (!this.stack.includes(l)) this.stack.push(l);
  }

  /** Слой ушёл сам (компонент размонтирован). Повторный вызов безопасен */
  remove(l: Layer) {
    const i = this.stack.indexOf(l);
    if (i >= 0) this.stack.splice(i, 1);
  }

  get top(): Layer | null {
    return this.stack[this.stack.length - 1] ?? null;
  }

  /** Закрыть все popup (смена раздела, сворачивание окна, открытие другого меню) */
  closePopups(except?: Layer): number {
    let n = 0;
    for (const l of [...this.stack]) {
      if (l.modal || l === except) continue;
      this.remove(l);
      l.close();
      n++;
    }
    return n;
  }

  /** pointerdown где-то на странице: закрыть popup, если нажали не по нему и не по его открывателю */
  pointerDown(target: unknown): number {
    let n = 0;
    for (const l of [...this.stack]) {
      if (l.modal) continue;
      if (l.el?.contains(target) || l.opener?.contains(target)) continue;
      this.remove(l);
      l.close();
      n++;
    }
    return n;
  }

  /**
   * Esc: закрыть верхний слой. Возвращает закрытый слой (чтобы вернуть фокус открывателю),
   * 'blocked' — если верхний слой сейчас закрывать нельзя (Esc поглощён), null — слоёв нет.
   */
  escape(): Layer | 'blocked' | null {
    const l = this.top;
    if (!l) return null;
    if (l.canDismiss && !l.canDismiss()) return 'blocked';
    this.remove(l);
    l.close();
    return l;
  }
}

export const layers = new Layers();
