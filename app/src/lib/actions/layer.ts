// Svelte-действие для всплывающих элементов: use:layer={{ close, opener?, modal?, canDismiss? }}.
// Регистрирует элемент в общем стеке (lib/logic/layers.ts) и один раз ставит глобальные обработчики:
// pointerdown вне, Esc, сворачивание окна. Смену раздела слушает App.svelte (layers.closePopups()).
import { layers, type Layer } from '../logic/layers';

export interface LayerOpts {
  close: () => void;
  /** Кнопка-открыватель: нажатие по ней не закрывает (она переключает сама), на неё возвращается фокус после Esc */
  opener?: HTMLElement | null;
  modal?: boolean;
  canDismiss?: () => boolean;
}

let installed = false;
function install() {
  if (installed || typeof window === 'undefined') return;
  installed = true;
  // capture: срабатывает раньше обработчиков кнопок — меню закрывается до того, как сработает другая кнопка
  window.addEventListener('pointerdown', (e) => layers.pointerDown(e.target), { capture: true });
  window.addEventListener(
    'keydown',
    (e) => {
      if (e.key !== 'Escape' || !layers.top) return;
      const l = layers.escape();
      e.preventDefault();
      e.stopImmediatePropagation(); // Esc не уходит дальше (не «Назад» и не закрывает панель под окном)
      if (l && l !== 'blocked') (l.opener as HTMLElement | null | undefined)?.focus?.({ preventScroll: true });
    },
    { capture: true },
  );
  // Свернули окно или переключились на другое — меню не должны висеть, когда вернёшься
  document.addEventListener('visibilitychange', () => {
    if (document.hidden) layers.closePopups();
  });
  window.addEventListener('blur', () => layers.closePopups());
}

export function layer(node: HTMLElement, opts: LayerOpts) {
  install();
  let o = opts;
  const l: Layer = {
    el: node,
    get opener() {
      return o.opener ?? null;
    },
    close: () => o.close(),
    modal: o.modal,
    canDismiss: () => (o.canDismiss ? o.canDismiss() : true),
  };
  layers.add(l);
  return {
    update(next: LayerOpts) {
      o = next;
      l.modal = next.modal;
    },
    destroy() {
      layers.remove(l);
    },
  };
}
