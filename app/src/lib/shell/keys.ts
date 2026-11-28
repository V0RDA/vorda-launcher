// Клавиатура: Esc — назад, Tab — Центр управления, F11 — окно на весь экран (Ctrl+K убран по решению владельца, поиск — кнопкой в шапке),
// стрелки — пространственная навигация по элементам с кутиками (как в Patina OS).
import { stepUiScale } from '../logic/uiScale';
import { ui } from '../state/ui.svelte';
import { router } from '../state/router.svelte';
import { sfx } from '../sound/audio';
import { win } from '../state/window.svelte';
import { prefs } from '../state/prefs.svelte';
import { toasts } from '../state/toasts.svelte';

const FIELD = 'input, textarea, select, [contenteditable="true"]';
// Эти элементы сами обрабатывают стрелки. Карточки-«опции» в каруселях — нет: их ведёт пространственная навигация
const OWN_ARROWS = '[role="slider"], [role="tab"], [role="menuitem"], [role="menuitemradio"], input, textarea, select';

function isField(el: Element | null) {
  return !!el && el.matches(FIELD);
}

function visible(el: HTMLElement) {
  const r = el.getBoundingClientRect();
  return r.width > 0 && r.height > 0 && r.bottom > 0 && r.top < innerHeight && r.right > 0 && r.left < innerWidth;
}

/** Ближайший элемент в направлении стрелки: по центрам прямоугольников, с упором на основную ось. */
export function spatial(from: HTMLElement, dir: 'up' | 'down' | 'left' | 'right', scope: ParentNode = document): HTMLElement | null {
  const a = from.getBoundingClientRect();
  const ax = a.left + a.width / 2;
  const ay = a.top + a.height / 2;
  let best: HTMLElement | null = null;
  let bestScore = Infinity;
  for (const el of scope.querySelectorAll<HTMLElement>('.fx:not(:disabled), [role="slider"]')) {
    if (el === from || from.contains(el) || el.contains(from) || !visible(el) || el.closest('[inert]')) continue;
    const b = el.getBoundingClientRect();
    const bx = b.left + b.width / 2;
    const by = b.top + b.height / 2;
    const dx = bx - ax;
    const dy = by - ay;
    let main: number;
    let cross: number;
    switch (dir) {
      case 'up':
        if (b.bottom > a.top + 4) continue;
        main = -dy;
        cross = Math.abs(dx);
        break;
      case 'down':
        if (b.top < a.bottom - 4) continue;
        main = dy;
        cross = Math.abs(dx);
        break;
      case 'left':
        if (b.right > a.left + 4) continue;
        main = -dx;
        cross = Math.abs(dy);
        break;
      default:
        if (b.left < a.right - 4) continue;
        main = dx;
        cross = Math.abs(dy);
    }
    const score = main + cross * 2.2;
    if (score < bestScore) {
      bestScore = score;
      best = el;
    }
  }
  return best;
}

let zoomToast = 0;

export function installKeys() {
  window.addEventListener('keydown', (e) => {
    const active = document.activeElement as HTMLElement | null;

    if (e.key === 'F11') {
      e.preventDefault();
      void win.toggle();
      return;
    }
    // 28.11 «Размер интерфейса»: Ctrl + «+» / «−» / «0» в любом месте (и на цифровом блоке)
    if (e.ctrlKey && !e.altKey && !e.metaKey) {
      const dir = e.key === '+' || e.key === '=' || e.code === 'NumpadAdd' ? 1 : e.key === '-' || e.code === 'NumpadSubtract' ? -1 : e.key === '0' || e.code === 'Numpad0' ? 0 : null;
      if (dir !== null) {
        e.preventDefault();
        const next = stepUiScale(prefs.v.uiScale ?? 100, dir);
        if (next !== (prefs.v.uiScale ?? 100)) {
          prefs.set('uiScale', next);
          // один тост на серию нажатий: прежний закрываем
          if (zoomToast) toasts.close(zoomToast);
          zoomToast = toasts.show({ title: `Размер интерфейса: ${next} %`, text: 'Ctrl и 0 — обычный размер. Точнее — в Настройках.', icon: 'monitor' });
        }
        return;
      }
    }
    if (e.key === 'Escape') {
      if (ui.close()) return e.preventDefault();
      if (isField(active)) return active!.blur();
      if (router.back()) e.preventDefault();
      return;
    }
    if (e.key === 'Tab' && !e.shiftKey && !e.ctrlKey && !e.altKey) {
      if (ui.overlay === 'control' && !isField(active) && !active?.matches('[role="slider"]')) {
        e.preventDefault();
        ui.close();
        return;
      }
      // Внутри полей ввода и открытых панелей Tab работает как обычно
      if (isField(active) || ui.overlay || active?.closest('[role="dialog"], .auth')) return;
      e.preventDefault();
      ui.open('control');
      return;
    }
    const dir = ({ ArrowUp: 'up', ArrowDown: 'down', ArrowLeft: 'left', ArrowRight: 'right' } as const)[e.key as 'ArrowUp'];
    if (dir && !e.ctrlKey && !e.altKey) {
      if (active && active.matches(OWN_ARROWS)) return;
      const scope = (document.querySelector('[role="dialog"]') as ParentNode | null) ?? document;
      if (!active || active === document.body) {
        const first = scope.querySelector<HTMLElement>('main .fx, .fx');
        if (first) {
          e.preventDefault();
          first.focus();
          sfx('move');
        }
        return;
      }
      const next = spatial(active, dir, scope);
      if (next) {
        e.preventDefault();
        next.focus({ preventScroll: false });
        next.scrollIntoView({ block: 'nearest', inline: 'nearest' });
        sfx('move');
      }
    }
  });
}
