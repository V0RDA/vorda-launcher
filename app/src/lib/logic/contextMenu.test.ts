import { describe, expect, it } from 'vitest';
import { guardNativeMenus, nativeMenuAllowed } from './contextMenu';

/** Заглушка элемента: что вернёт closest() и какой у поля тип. */
const el = (field: { tagName: string; type?: string } | null, media = false) => ({
  closest: (sel: string) => (sel.startsWith('img') ? (media ? {} : null) : field),
});

describe('системное меню WebView2', () => {
  it('только в текстовых полях', () => {
    expect(nativeMenuAllowed(el(null) as never)).toBe(false); // картинка, кнопка, текст страницы
    expect(nativeMenuAllowed(el({ tagName: 'INPUT', type: 'text' }) as never)).toBe(true);
    expect(nativeMenuAllowed(el({ tagName: 'INPUT', type: 'search' }) as never)).toBe(true);
    expect(nativeMenuAllowed(el({ tagName: 'INPUT', type: 'range' }) as never)).toBe(false);
    expect(nativeMenuAllowed(el({ tagName: 'INPUT', type: 'checkbox' }) as never)).toBe(false);
    expect(nativeMenuAllowed(el({ tagName: 'TEXTAREA' }) as never)).toBe(true);
    expect(nativeMenuAllowed(el({ tagName: 'DIV' }) as never)).toBe(true); // contenteditable
    expect(nativeMenuAllowed(null)).toBe(false);
    expect(nativeMenuAllowed({} as never)).toBe(false);
  });

  it('отменяет меню и перетаскивание картинок, меню в поле оставляет', () => {
    const handlers: Record<string, (e: unknown) => void> = {};
    guardNativeMenus({ addEventListener: (t: string, h: (e: unknown) => void) => (handlers[t] = h) } as never);
    const fire = (type: string, target: unknown) => {
      let prevented = false;
      handlers[type]({ target, preventDefault: () => (prevented = true) });
      return prevented;
    };
    expect(fire('contextmenu', el(null, true))).toBe(true);
    expect(fire('dragstart', el(null, true))).toBe(true);
    expect(fire('contextmenu', el({ tagName: 'INPUT', type: 'text' }))).toBe(false);
    expect(fire('dragstart', el(null, false))).toBe(false);
  });
});
